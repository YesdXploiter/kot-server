//! One attempt: the thief runs, jumps and makes mistakes.

use std::collections::VecDeque;
use std::hash::Hash;
use std::rc::Rc;

use rand::rngs::StdRng;
use rand::seq::index::sample;
use rand::{Rng, SeedableRng};

use crate::band::Band;
use crate::physics::{BUFFER, CRYSTAL_REACH, Point, near};
use crate::potion::{GHOST_LESSONS, Potion, SLOWER};
use crate::replay::{End, Replay};
use crate::room::Set;
use crate::solver::Landing;
use crate::traps::LIMIT;
use crate::world::{CHEST, Moment, Stop, Trail};
use super::*;

/// A window this narrow or narrower the player judges precisely, a wider one roughly.
pub(super) const SURE: i32 = 24;

/// He makes this many random jumps once there is no way left, and a whole company four times as many: all must die.
pub(super) const PANIC: i32 = 14;

/// How many times to try to die on purpose.
pub(super) const STUMBLES: usize = 400;

/// How often the player wants all the crystals and how often only some. Otherwise he takes what is on the way.
const WANT_ALL: f64 = 0.1;
const WANT_SOME: f64 = 0.5;

/// A detour is within reach if the chance of getting there without dying drops no lower than this fraction.
const ABLE: f64 = 0.85;

/// The player ignores a difference in risk this small.
const SMALL: f64 = 0.02;

/// Less than this fraction of health left - no time for crystals.
pub(super) const CAREFUL: f64 = 0.5;

/// Kind of an object that is no longer there.
pub(super) const NOTHING: i32 = 0;

/// The player needs this many steps to recover when the lead thief of the gang dies and he is already steering another.
const REACTION: f64 = 15.0;

/// What the player knows about the dungeon: nothing, has already died in it, or remembers to jump at about this step.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Mind {
    Fresh,
    Experienced,
    Knows(i32),
}

/// When the aim point is the same: position, step, goal, from which step one can tap, what the player knows, hunters' fingerprint.
pub(super) type Look = (u32, i32, usize, i32, Mind, u64);

/// How the attempt ended.
pub(super) struct Attempt {
    pub(super) won: bool,
    /// Tap steps and how many of them are extra.
    pub(super) taps: Vec<i32>,
    idle: usize,
    pub(super) tick: i32,
    /// Index of the object that killed and the thief's place.
    pub(super) killer: Option<(usize, Point)>,
    /// At which tap, by count, he made the mistake; 0 - before the first one.
    pub(super) spot: usize,
}

impl Attempt {
    /// Records extra taps from step entered that fell during the flight up to step end. Returns the step from which one can tap.
    fn idle(&mut self, idle: &mut VecDeque<i32>, end: i32, mut entered: i32) -> i32 {
        while let Some(tap) = idle.pop_front_if(|tap| *tap < end.max(entered)) {
            if tap >= entered {
                self.taps.push(tap);
                self.idle += 1;
                entered = tap + 1;
            }
        }
        entered
    }
}

/// The way the thief noticed and is now following.
struct Guide {
    jumps: Rc<[i32]>,
    done: usize,
    /// How many steps later than intended he is running.
    pub(super) late: i32,
}

pub(super) struct Player<'a> {
    pub(super) game: &'a mut Game,
    pub(super) hand: Hand,
    /// Which of `Game::ideas` he has already noticed. It has its own randomness.
    noticed: Vec<bool>,
    eyes: StdRng,
    guide: Option<Guide>,
    /// Which crystals he is still running for, in order, and how many will satisfy him.
    pub(super) items: Vec<usize>,
    enough: usize,
    /// What he took over all attempts.
    pub(super) taken: Set<usize>,
    /// Which crystal he is running for now.
    pub(super) chasing: Option<usize>,
    /// A gang runs with him.
    pub(super) gang: bool,
}

impl Player<'_> {
    pub(super) fn new<'a>(game: &'a mut Game, thief: &Thief, potions: &[Potion]) -> Player<'a> {
        let wanted = wish(game, thief.seed);
        let drunk = |potion| potions.contains(&potion);
        let hand = Hand {
            skill: thief.skill.clamp(SKILL[0], SKILL[1]),
            luck: StdRng::seed_from_u64(thief.seed),
            deaths: 0,
            lessons: if drunk(Potion::Ghost) { GHOST_LESSONS } else { 0 },
            slower: if drunk(Potion::Slow) { SLOWER } else { 1.0 },
            nerves: Some(StdRng::seed_from_u64(!thief.seed)),
        };
        let (enough, gang) = (wanted.len(), drunk(Potion::Gang));
        let (noticed, eyes) = (vec![false; game.ideas.len()], StdRng::seed_from_u64(thief.seed.rotate_left(32)));
        let mut player = Player { game, hand, noticed, eyes, guide: None, items: Vec::new(), enough, taken: Set::default(), chasing: None, gang };
        player.items = player.choose(wanted);
        player
    }

    /// The same one, but without extra taps.
    pub(super) fn calm<'a>(game: &'a mut Game, thief: &Thief) -> Player<'a> {
        let mut player = Player::new(game, thief, &[]);
        player.hand.nerves = None;
        player
    }

    /// Keeps those of the wanted crystals that are within reach and puts them in visiting order.
    fn choose(&mut self, wanted: Vec<usize>) -> Vec<usize> {
        if wanted.is_empty() {
            return wanted;
        }
        let least = ABLE * self.fit(&[]);
        let mut left: Vec<(usize, f64)> = wanted.into_iter().map(|n| (n, self.fit(&[n]))).filter(|(_, fit)| *fit >= least).collect();
        while let Some(worst) = (0..left.len()).min_by(|a, b| left[*a].1.total_cmp(&left[*b].1)) {
            let items: Vec<usize> = left.iter().map(|(n, _)| *n).collect();
            let orders = self.game.solver.world.orders(&items, ORDERS + 2);
            if let Some(order) = orders.into_iter().take(ORDERS).find(|order| self.fit(order) >= least) {
                return order;
            }
            left.remove(worst); // within reach one by one, but not together
        }
        Vec::new()
    }

    /// Chance of completing the route through these crystals without missing a single window.
    fn fit(&mut self, items: &[usize]) -> f64 {
        let Some(trip) = self.game.solver.errand(items) else { return 0.0 };
        trip.taps.iter().map(|tap| self.hand.chance(tap.on, (tap.low, tap.high))).product()
    }

    pub(super) fn aim(&mut self, from: &Moment, goal: usize, entered: i32) -> Option<Aim> {
        self.game.aim(from, goal, entered, if self.hand.deaths > 0 { Mind::Experienced } else { Mind::Fresh })
    }

    /// Looks around before an attempt: maybe there is an easier way. For crystals he takes the owner's way, they lie on it.
    fn notice(&mut self) -> Option<Guide> {
        for (idea, noticed) in self.game.ideas.iter().zip(&mut self.noticed) {
            *noticed |= self.eyes.random::<f64>() < idea.chance(self.hand.skill);
        }
        let mut known = self.game.ideas.iter().zip(&self.noticed).filter(|(_, noticed)| **noticed).map(|(idea, _)| idea);
        let own = known.clone().find(|idea| idea.own && !self.items.is_empty());
        let best = own.or_else(|| known.next_back())?; // the last is the easiest
        Some(Guide { jumps: best.jumps.clone(), done: 0, late: 0 })
    }

    /// Where to aim if the way is already known. Once off it, he goes on like everyone else.
    fn recall(&mut self, from: &Moment, entered: i32) -> Option<Aim> {
        let guide = self.guide.as_ref()?;
        let aim = guide.jumps.get(guide.done).and_then(|jump| self.game.aim(from, CHEST, entered, Mind::Knows(jump + guide.late)));
        if aim.is_none() {
            self.guide = None;
        }
        aim
    }

    /// Whether jumping for the crystal is much more dangerous than running from here straight to the chest.
    fn deadly(&mut self, aim: &Aim, from: &Moment, entered: i32) -> bool {
        if aim.risk(&self.hand) < SMALL {
            return false;
        }
        let step = self.game.solver.window(from, aim.on, CHEST, entered, 0.5);
        let Some(plain) = self.aim(from, CHEST, entered) else { return false };
        let risk = step.map_or(1.0, |step| Aim { on: aim.on, window: Some((step.tap.low, step.tap.high)) }.risk(&self.hand));
        risk > plain.risk(&self.hand) + SMALL
    }

    pub(super) fn attempt(&mut self) -> Attempt {
        let out = Attempt { won: false, taps: Vec::new(), idle: 0, tick: 0, killer: None, spot: 0 };
        let Some(here) = self.game.solver.world.begin() else { return out };
        self.guide = self.notice();
        if self.gang { self.lead(here, out) } else { self.go(here, 0, out) }
    }

    /// An attempt with a gang. The player steers the lead thief, and when he dies, another one, while anyone is alive.
    fn lead(&mut self, mut here: Moment, mut out: Attempt) -> Attempt {
        let (mut taken, mut entered) = (self.taken.clone(), 0);
        let mut band = Band::new(self.game.solver.world.ground(), true);
        let out = loop {
            out = self.go(here, entered, out);
            // the last step the lead thief ran
            let last = out.tick - 1;
            match band.run(self.game.solver.world.ground(), &out.taps, last) {
                Some(Replay { end, tick, at, crystals }) => {
                    taken.extend(crystals);
                    let ran = if end == End::Won { tick } else { tick - 1 };
                    out.taps.retain(|tap| *tap <= ran);
                    break match end {
                        End::Died(object) => Attempt { tick, killer: Some((object, at)), ..out },
                        _ => Attempt { won: true, tick: tick + 1, killer: None, ..out },
                    };
                }
                None if out.killer.is_none() => break out,
                None => {
                    let state = self.game.solver.world.room.id(*band.leader());
                    here = Moment { tick: last + 1, state, hunters: band.hunters.clone() };
                    self.guide = None;
                    entered = here.tick + (REACTION / self.hand.slower) as i32;
                    out.killer = None;
                }
            }
        };
        taken.extend(band.crystals);
        self.taken = taken;
        out
    }

    /// The jump at step press and what comes before it: where the thief will be until landing. None if he will not survive or will not jump.
    fn path(&mut self, from: &Moment, press: i32, trail: &Trail) -> Option<Trail> {
        let (places, _) = self.game.solver.line(from, CHEST, press);
        let place = places.last().filter(|place| place.tick >= press)?;
        let end = match self.game.solver.jump(place, CHEST)? {
            Landing::On(moment) => moment.tick,
            Landing::Done(tick, _) => tick,
        };
        let (room, mut trail) = (&mut self.game.solver.world.room, trail.clone());
        for place in &places {
            let leap = room.leap(place.state, place.tick >= press);
            trail.points.extend(room.points(&leap));
        }
        trail.points.truncate((end - trail.since) as usize);
        Some(trail)
    }

    /// The less often such a jump ends well, the more often the player misjudges the timing and taps when the trap will get him.
    /// Returns the tap step and the tension.
    fn judge(&mut self, aim: &Aim, from: &Moment, press: i32, entered: i32, trail: &Trail) -> (i32, f64) {
        let hit = 1.0 - aim.risk(&self.hand);
        let Some(path) = self.path(from, press, trail).filter(|_| self.hand.nerves.is_some()) else { return (press, 1.0 - hit) };
        let seen = self.hand.sees(self.game.solver.world.slack(&path, from.tick, SURE));
        let Some(luck) = self.hand.nerves.as_mut().filter(|_| seen < hit) else { return (press, 1.0 - hit) };
        if luck.random::<f64>() < seen / hit {
            return (press, 1.0 - seen);
        }
        let guess = press as f64 + self.hand.blur() * gauss(self.hand.nerves.as_mut().unwrap());
        let (places, _) = self.game.solver.line(from, CHEST, press + SURE);
        let near = places.iter().filter(|place| place.tick >= entered.max(press - SURE));
        let fatal: Vec<i32> = near.filter(|place| self.game.solver.jump(place, CHEST).is_none()).map(|place| place.tick).collect();
        let worst = fatal.into_iter().min_by(|a, b| (*a as f64 - guess).abs().total_cmp(&(*b as f64 - guess).abs()));
        (worst.unwrap_or(press), 1.0 - seen)
    }

    /// One thief runs from here to the chest or to death. entered - from which step one can tap.
    fn go(&mut self, mut here: Moment, mut entered: i32, mut out: Attempt) -> Attempt {
        let (mut lost, mut missed, mut idle) = (0, Vec::new(), VecDeque::new());
        let mut trail = Trail { since: here.tick, points: Vec::new() };
        self.chasing = None;
        while here.tick < LIMIT {
            entered = out.idle(&mut idle, here.tick - BUFFER, entered);
            let want = |n: &usize| !self.taken.contains(n) && !missed.contains(n);
            self.chasing = self.items.iter().copied().find(want).filter(|_| self.guide.is_none() && self.taken.len() < self.enough);
            let goal = self.chasing.map_or(CHEST, |n| n + 1);
            let state = self.game.solver.world.room.state(here.state);
            let flying = self.gang && (state.can_jump() == 0 || state.waiting > 0.0); // a thief taken over in the middle of a jump
            let aim = if flying {
                Some(Aim { on: here.tick, window: None })
            } else if self.guide.is_some() {
                match self.recall(&here, entered) {
                    None => continue, // now we can go for crystals too
                    aim => aim,
                }
            } else {
                self.aim(&here, goal, entered)
            };
            if let Some(item) = self.chasing {
                match &aim {
                    None => {
                        missed.push(item); // the crystal can no longer be reached, we run on
                        continue;
                    }
                    Some(aim) if self.deadly(aim, &here, entered) => {
                        self.items.retain(|n| *n != item);
                        continue;
                    }
                    _ => {}
                }
            }
            let (before, mut until) = (out.spot, LIMIT);
            let mut press = match aim {
                Some(Aim { on, window: Some(_) }) => {
                    out.spot = out.taps.len() - out.idle + 1;
                    ((on as f64 + self.hand.error()).round_ties_even() as i32).max(entered)
                }
                Some(Aim { on, window: None }) => {
                    until = on;
                    LIMIT
                }
                None => {
                    lost += 1; // no way: jumps at random until he dies or quits
                    if lost > PANIC {
                        break;
                    }
                    here.tick + self.hand.luck.random_range(8..=45)
                }
            };
            if let Some(tap) = idle.pop_front().filter(|tap| !flying && *tap < press) {
                (press, out.spot) = (tap, before); // was spam-tapping and did not stop in time
                self.guide = None;
                out.idle += 1;
            } else if let Some(aim) = aim.filter(|aim| aim.window.is_some()) {
                let tension;
                (press, tension) = self.judge(&aim, &here, press, entered, &trail);
                let [early, late] = self.hand.fidget(press, tension);
                // people tap early only while the thief is in flight: from a foothold he would jump at once
                entered = out.idle(&mut early.into(), here.tick - BUFFER, entered);
                idle = late.into();
            }
            if press < here.tick - BUFFER {
                out.taps.push(press); // tapped too early, in the air: the game forgot such a tap
                entered = press + 1;
                continue;
            }
            // we run up to the tap, the goal or death
            while here.tick < LIMIT {
                let world = &mut self.game.solver.world;
                let jump = press <= here.tick;
                let leap = world.room.leap(here.state, jump);
                let (stop, hunters) = world.travel(&leap, here.state, here.tick, &here.hunters, Some(CHEST));
                let steps = match stop {
                    Stop::Landed => leap.len,
                    Stop::Reached(steps) => steps,
                    Stop::Dead(step) => step + 1,
                };
                let (last, points) = (here.tick + steps - 1, &world.room.points(&leap)[..steps as usize]);
                for (n, item) in world.spots.items.iter().enumerate() {
                    if points.iter().any(|point| near(*point, *item, CRYSTAL_REACH)) {
                        self.taken.insert(n);
                    }
                }
                let pressed = jump || press <= last;
                if pressed {
                    out.taps.push(press);
                }
                match stop {
                    Stop::Reached(_) => {
                        out.idle(&mut idle, last, press + 1);
                        return Attempt { won: true, tick: last + 1, ..out };
                    }
                    Stop::Dead(step) => {
                        out.idle(&mut idle, last, press + 1);
                        let at = points[step as usize];
                        out.killer = Some((world.traps.killer(at, last, &hunters), at));
                        if !pressed && aim.is_none_or(|aim| aim.window.is_none()) {
                            out.spot = before; // died without tapping: the mistake was made the previous time
                        }
                        return Attempt { tick: last + 1, ..out };
                    }
                    Stop::Landed => {
                        trail.points.extend(points);
                        here = Moment { tick: here.tick + leap.len, state: leap.end, hunters };
                    }
                }
                if jump {
                    entered = here.tick - leap.len + 1;
                    if let Some(guide) = &mut self.guide {
                        guide.late = here.tick - leap.len - guide.jumps[guide.done];
                        guide.done += 1;
                    }
                    break;
                }
                if pressed {
                    out.taps.pop(); // tapped in the air: will jump if he touches a foothold soon
                    if here.tick - press > BUFFER {
                        out.taps.push(press);
                        entered = press + 1;
                        break;
                    }
                } else if here.tick >= until {
                    entered = entered.max(here.tick); // ran where he wanted; one can no longer tap before this step
                    break;
                }
            }
        }
        Attempt { tick: here.tick, ..out }
    }
}

/// Which crystals the player wants. Does not depend on skill.
fn wish(game: &Game, seed: u64) -> Vec<usize> {
    let count = game.solver.world.spots.items.len();
    let mut luck = StdRng::seed_from_u64(seed ^ game.print);
    let roll: f64 = luck.random();
    if count == 0 || roll >= WANT_ALL + WANT_SOME {
        return Vec::new();
    }
    let size = if roll < WANT_ALL { count } else { luck.random_range(1..=(count - 1).max(1)) };
    let mut items = sample(&mut luck, count, size).into_vec();
    items.sort_unstable();
    items
}
