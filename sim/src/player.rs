//! Plays like a human: the hand is off by a random number of steps, so narrow windows are missed more often than wide ones. Not everyone
//! collects the crystals along the way: it is a matter of character, and no run is thrown away for them. Where the thief would survive only
//! by a rare coincidence with the trap timing, the player misjudges by eye just as often. A hard jump gets spam-tapped out of tension: the
//! extra taps usually fall during flight and change nothing, but now and then they spoil the next jump.

mod attempt;
mod hand;

use std::cmp::Reverse;
use std::hash::{Hash, Hasher};

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::Dungeon;
use crate::band::Band;
use crate::crowd::Way;
use crate::ideas::{Idea, ideas, search};
use crate::physics::BUFFER;
use crate::plan::Wish;
use crate::potion::Potion;
use crate::replay::{End, Replay, pauses, presses};
use crate::room::{Map, Quick};
use crate::solver::{Landing, Solver};
use crate::traps::LIMIT;
use crate::world::Moment;
use attempt::*;
use hand::*;

pub(crate) use hand::gauss;

/// Skill limits. Below them the hand taps at random anyway, above them it is off by less than a step.
const SKILL: [f64; 2] = [-1.5, 2.5];

/// He weighs this many orders of going around the crystals.
const ORDERS: usize = 3;

/// After this many deaths the game itself disables the traps the thief died from most often: this share of all of them, rounded to a whole.
const DISARM_AFTER: usize = 7;
const DISARM_SHARE: f64 = 0.25;

/// We remember this many aim points.
const REMEMBER: usize = 100_000;

/// Who is playing.
#[derive(Clone, Copy, Debug)]
pub struct Thief {
    /// 0 - newcomer, 1 - master. There is also worse than a newcomer and better than a master: the number is only clipped at `SKILL`.
    pub skill: f64,
    pub health: i32,
    /// Same seed - same play.
    pub seed: u64,
}

/// A whole raid: attempts until victory, until health runs out or until he gets fed up.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub won: bool,
    /// How much health is left.
    pub health: i32,
    /// How many crystals were taken over all attempts.
    pub crystals: usize,
    /// Each attempt: pauses between taps. A thief who died also has at the end the pause before death and -1.
    pub ways: Vec<Vec<i32>>,
    /// How many steps each attempt lasted.
    pub ticks: Vec<i32>,
    /// Where he died and from what: `[x, y, trap kind]`.
    pub deaths: Vec<[i32; 3]>,
    /// Indices of the objects the game has disabled: they are gone starting from the attempt after the 7th death.
    #[serde(default)]
    pub disarmed: Vec<usize>,
    /// Index of the object a potion switched off: it is gone from the first attempt.
    #[serde(default)]
    pub dispelled: Option<usize>,
}

/// A scouted dungeon: the first raid takes longer to compute than the next ones. Found ways are remembered, so after other raids the same thief
/// may play slightly differently than on a new `Game`.
pub struct Game {
    pub(crate) solver: Solver,
    dungeon: Dungeon,
    /// The same dungeon without the disabled traps, whose indices are in the key.
    calmer: Map<Vec<usize>, Game>,
    aims: Map<Look, Option<Aim>>,
    /// Ways easier than the planned one: the thief takes them if he notices.
    ideas: Vec<Idea>,
    /// Dungeon fingerprint: a thief's attitude to crystals differs between dungeons.
    print: u64,
    /// How many traps the dungeon has, disabled ones included.
    traps: usize,
}

impl Game {
    pub fn new(dungeon: &Dungeon) -> Game {
        let mut print = Quick::default();
        (&dungeon.room, &dungeon.objects).hash(&mut print);
        Game {
            solver: Solver::new(dungeon),
            dungeon: dungeon.clone(),
            calmer: Map::default(),
            aims: Map::default(),
            ideas: Vec::new(),
            print: print.finish(),
            traps: dungeon.traps().count(),
        }
    }

    /// The same, but thieves may notice the owner's way and a way around if they are easier than the planned one. The way around takes about
    /// a second to search.
    pub fn scouted(dungeon: &Dungeon) -> Game {
        Game::knowing(dungeon, &search(dungeon))
    }

    /// The same, when the ways have already been found.
    pub fn knowing(dungeon: &Dungeon, ways: &[Way]) -> Game {
        let mut game = Game::new(dungeon);
        game.ideas = ideas(&mut game.solver, dungeon, ways);
        game
    }

    /// The same dungeon with traps disabled. Indices of the other objects do not change.
    fn without(&self, objects: &[usize]) -> Game {
        let mut dungeon = self.dungeon.clone();
        for object in objects {
            dungeon.objects[*object] = vec![NOTHING];
        }
        Game { print: self.print, traps: self.traps, ideas: self.ideas.clone(), ..Game::new(&dungeon) }
    }

    /// Plays a raid. harm - how much health a trap of this kind takes.
    pub fn play(&mut self, thief: &Thief, harm: impl Fn(i32) -> i32) -> Run {
        self.play_with(thief, &[], harm)
    }

    /// The same, but the thief drank these potions before the raid. Gang recordings are checked by `replay_gang`, the others by plain `replay`.
    pub fn play_with(&mut self, thief: &Thief, potions: &[Potion], harm: impl Fn(i32) -> i32) -> Run {
        let Some(object) = self.dungeon.traps().next().filter(|_| potions.contains(&Potion::Disarm)) else {
            return self.raid(thief, potions, harm);
        };
        let mut calmer = self.calmer.remove(&vec![object]).unwrap_or_else(|| self.without(&[object]));
        let run = calmer.raid(thief, potions, harm);
        self.calmer.insert(vec![object], calmer);
        Run { dispelled: Some(object), ..run }
    }

    fn raid(&mut self, thief: &Thief, potions: &[Potion], harm: impl Fn(i32) -> i32) -> Run {
        let worst = self.dungeon.traps().map(|object| harm(self.dungeon.objects[object][0])).max().unwrap_or(0);
        let careful = worst.max((CAREFUL * thief.health as f64) as i32);
        let mut calmer = std::mem::take(&mut self.calmer);
        let mut armed = Some(&mut calmer); // traps are disabled once per raid
        let mut player = Player::new(self, thief, potions);
        let mut run = Run { health: thief.health, ..Run::default() };
        let mut places: Map<usize, i32> = Map::default();
        let mut killers = Vec::new();
        loop {
            let Attempt { won, taps, tick, killer, spot, .. } = player.attempt();
            let mut way = pauses(&taps);
            let mut gave_up = killer.is_none(); // neither died nor got there: stuck where there is no way to the chest
            if let Some((object, at)) = killer {
                let kind = player.game.dungeon.objects[object][0];
                killers.push(object);
                way.extend([tick - taps.last().unwrap_or(&0), -1]);
                run.deaths.push([at[0].round_ties_even() as i32, at[1].round_ties_even() as i32, kind]);
                run.health = (run.health - harm(kind)).max(0);
                player.hand.deaths += 1;
                let stuck = places.entry(spot).or_insert(0);
                gave_up = player.hand.gives_up(*stuck);
                *stuck += 1;
                if run.health <= careful {
                    player.items.clear(); // the next death may be the last
                } else if let Some(item) = player.chasing {
                    player.items.retain(|n| *n != item); // this crystal is not worth it
                }
            }
            run.ways.push(way);
            run.ticks.push(tick);
            run.won = won;
            if won || gave_up || run.health <= 0 {
                break;
            }
            if let Some(calmer) = armed.take_if(|_| killers.len() == DISARM_AFTER) {
                run.disarmed = deadliest(&killers, (player.game.traps as f64 * DISARM_SHARE).round() as usize);
                player.game = calmer.entry(run.disarmed.clone()).or_insert_with(|| player.game.without(&run.disarmed));
            }
        }
        run.crystals = player.taken.len();
        self.calmer = calmer;
        run
    }

    /// An attempt of a thief who halfway through started jumping at random and died. `run` - his raid with the same potions. None if nothing can
    /// harm him.
    pub fn stumble(&self, run: &Run, potions: &[Potion], seed: u64) -> Option<Run> {
        let game = self.without(run.dispelled.as_slice());
        let (ground, taps) = (game.solver.world.ground(), presses(run.ways.last()?));
        let mut luck = StdRng::seed_from_u64(seed);
        let gang = potions.contains(&Potion::Gang);
        (0..STUMBLES).find_map(|_| {
            let mut taps = taps[..luck.random_range(0..=taps.len())].to_vec();
            let mut last = taps.last().copied().unwrap_or(0);
            for _ in 0..if gang { 4 * PANIC } else { PANIC } {
                last += luck.random_range(8..=45);
                taps.push(last);
            }
            let Replay { end: End::Died(object), tick, at, .. } = Band::new(ground, gang).run(ground, &taps, last)? else { return None };
            taps.retain(|tap| *tap < tick);
            let mut way = pauses(&taps);
            way.extend([tick - taps.last().unwrap_or(&0), -1]);
            let death = [at[0].round_ties_even() as i32, at[1].round_ties_even() as i32, game.dungeon.objects[object][0]];
            Some(Run { ways: vec![way], ticks: vec![tick], deaths: vec![death], dispelled: run.dispelled, ..Run::default() })
        })
    }

    /// Taps of the first successful attempt, given unlimited health and no more than tries attempts.
    pub(crate) fn pass(&mut self, thief: &Thief, tries: usize) -> Option<Vec<i32>> {
        let mut player = Player::calm(self, thief);
        for _ in 0..tries {
            let attempt = player.attempt();
            if attempt.won {
                return Some(attempt.taps);
            }
            player.hand.deaths += 1;
        }
        None
    }

    /// Where to aim on this run. None - there is no way.
    fn aim(&mut self, from: &Moment, goal: usize, entered: i32, mind: Mind) -> Option<Aim> {
        let key = (from.state, from.tick, goal, entered.max(from.tick - BUFFER), mind, from.hunters.print());
        if let Some(known) = self.aims.get(&key) {
            return *known;
        }
        let aim = self.look(from, goal, entered, mind);
        if self.aims.len() > REMEMBER {
            self.aims.clear();
        }
        self.aims.insert(key, aim);
        aim
    }

    fn look(&mut self, from: &Moment, goal: usize, entered: i32, mind: Mind) -> Option<Aim> {
        let solver = &mut self.solver;
        if let Mind::Knows(jump) = mind {
            let tap = solver.window(from, jump, goal, entered, 0.5)?.tap;
            return Some(Aim { on: tap.on, window: Some((tap.low, tap.high)) });
        }
        let plan = solver.planner.plans(&solver.world, from, &Wish::to(goal)).into_iter().next()?;
        let Some((jump, low, high)) = plan.taps.first().copied() else {
            return match solver.line(from, goal, LIMIT).1 {
                Some(Some(Landing::Done(tick, _))) => Some(Aim { on: tick, window: None }),
                _ => None,
            };
        };
        if high - low < SURE || mind == Mind::Experienced || !self.safe(from, jump, goal) {
            // the player judges a narrow or dangerous window precisely, and any window if he has already died
            let tap = self.solver.window(from, jump, goal, entered, 0.5)?.tap;
            return Some(Aim { on: tap.on, window: Some((tap.low, tap.high)) });
        }
        let middle = (low + high).div_euclid(2);
        let on = if low <= middle && middle < jump && jump <= low + BUFFER { middle } else { jump };
        Some(Aim { on, window: Some((low, high)) })
    }

    /// Whether it is true that after a jump at this step the goal can be reached.
    fn safe(&mut self, from: &Moment, jump: i32, goal: usize) -> bool {
        let (places, _) = self.solver.line(from, goal, jump);
        let landing = places.last().filter(|place| place.tick == jump).and_then(|place| self.solver.jump(place, goal));
        landing.is_some_and(|landing| self.solver.arrival(&landing, goal).is_some())
    }
}

/// Objects that killed more often than others: no more than count, in index order.
fn deadliest(killers: &[usize], count: usize) -> Vec<usize> {
    let mut objects = killers.to_vec();
    objects.sort_unstable();
    objects.dedup();
    objects.sort_by_key(|object| Reverse(killers.iter().filter(|killer| *killer == object).count()));
    objects.truncate(count);
    objects.sort_unstable();
    objects
}

/// One thief plays a dungeon. With several thieves it is faster to create a `Game` and call `Game::play`.
pub fn play(dungeon: &Dungeon, thief: &Thief, harm: impl Fn(i32) -> i32) -> Run {
    Game::new(dungeon).play(thief, harm)
}
