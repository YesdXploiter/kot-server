//! The solver: an exact route to the chest and the window of each tap.

use std::rc::Rc;

use crate::physics::{BUFFER, TOTEM_RADIUS, touches};
use crate::plan::{LATE, Plan, Planner, RETRY, TAP_PRICE, TICK_PRICE, Wish, tightness};
use crate::replay::{pauses, presses};
use crate::room::{Leap, Map, NEVER};
use crate::traps::LIMIT;
use crate::world::{CHEST, Moment, Stop, World};
use crate::{Dungeon, End};

/// Price of a way that was found only by exact search.
const HARD: f64 = 60.0;
/// How to build an exact route if the first time it came out harder than the sketch: where in the window to aim (0 - start, 1 - end),
/// whether to start with that (or with the step from the sketch) and how many times more expensive to count time.
const WAYS_TO_TRY: [(f64, bool, f64); 5] = [(0.5, true, 1.0), (0.5, false, 1.0), (0.25, true, 1.0), (0.75, true, 1.0), (0.5, true, 6.0)];
/// After this many runs looked through we no longer search for a better route.
const ENOUGH: i32 = 1500;
/// With more items we don't enumerate the visiting order.
const MANY: usize = 5;
/// We don't measure a window farther than half a second in each direction.
const SIDE: i32 = 30;
/// How many moves to look through to learn whether the thief can get there from here, and how many when the sketch did not help and at least
/// some way is needed.
const LOOK: i32 = 1200;
const SEARCH: i32 = 6000;

/// A tap and its window in steps. Tap from low to high and the chest can still be reached, from clean_low to clean_high also without
/// a second pass.
#[derive(Clone, Copy, Debug)]
pub struct Tap {
    pub on: i32,
    /// At which step the thief jumps: a tap may wait a little.
    pub jump: i32,
    pub low: i32,
    pub high: i32,
    pub clean_low: i32,
    pub clean_high: i32,
}

impl Tap {
    pub fn width(&self) -> i32 {
        self.high - self.low + 1
    }

    /// Tightness of a tap: the deadly window at full strength, the window without a second pass four times weaker.
    pub fn strain(&self) -> f64 {
        tightness(self.width()).max(tightness(self.clean_high - self.clean_low + 1) / RETRY)
    }
}

/// An exact route to the chest, verified on the model.
#[derive(Clone, Debug)]
pub struct Route {
    pub way: Vec<i32>,
    pub ticks: i32,
    pub taps: Vec<Tap>,
}

impl Route {
    /// Price in the same units as the sketch's.
    pub fn price(&self) -> f64 {
        self.taps.iter().map(|tap| tap.strain() + TAP_PRICE).sum::<f64>() + self.ticks as f64 * TICK_PRICE
    }
}

/// How a move ended if the thief stayed alive.
#[derive(Clone)]
pub enum Landing {
    On(Moment),
    /// The goal is taken at this step. If it was an item, the thief runs on from here; None - he is already at the chest.
    Done(i32, Option<Moment>),
}

/// A found tap: what comes after it and what would happen if one tapped exactly as planned.
#[derive(Clone)]
pub struct Step {
    pub tap: Tap,
    pub next: Landing,
    planned: (i32, Landing),
}

/// Pathfinding in one dungeon. The memory of places is shared by all queries, so the second query is cheaper.
pub struct Solver {
    pub world: World,
    pub planner: Planner,
    /// Routes through items that have already been searched for.
    errands: Map<Vec<usize>, Option<Rc<Route>>>,
}

impl Solver {
    pub fn new(dungeon: &Dungeon) -> Solver {
        let world = World::new(dungeon);
        let planner = Planner::new(&world, &dungeon.room);
        Solver { world, planner, errands: Map::default() }
    }

    // --- exact run ----

    fn land(&mut self, leap: &Leap, from: &Moment, goal: usize) -> Option<Landing> {
        let (stop, hunters) = self.world.travel(leap, from.state, from.tick, &from.hunters, Some(goal));
        match stop {
            Stop::Dead(_) => None,
            Stop::Landed => Some(Landing::On(Moment { tick: from.tick + leap.len, state: leap.end, hunters })),
            Stop::Reached(steps) => {
                if self.world.trapped(leap, from.tick, &hunters, steps, goal) {
                    return None;
                }
                let on = goal != CHEST && steps == leap.len && !touches(self.world.room.state(leap.end).at, self.world.spots.totem, TOTEM_RADIUS);
                let after = on.then(|| Moment { tick: from.tick + leap.len, state: leap.end, hunters });
                Some(Landing::Done(from.tick + steps, after))
            }
        }
    }

    /// A run without taps up to step until: the places one can jump from, and how it ended. Some(None) - died,
    /// None - still running.
    pub fn line(&mut self, from: &Moment, goal: usize, until: i32) -> (Vec<Moment>, Option<Option<Landing>>) {
        let (mut places, mut here) = (Vec::new(), from.clone());
        while here.tick <= until {
            let leap = self.world.room.leap(here.state, false);
            let next = self.land(&leap, &here, goal);
            places.push(here);
            match next {
                Some(Landing::On(moment)) => here = moment,
                end => return (places, Some(end)),
            }
        }
        (places, None)
    }

    pub fn jump(&mut self, from: &Moment, goal: usize) -> Option<Landing> {
        let leap = self.world.room.leap(from.state, true);
        self.land(&leap, from, goal)
    }

    /// When the thief reaches the goal at the earliest after this landing.
    pub fn arrival(&mut self, landing: &Landing, goal: usize) -> Option<i32> {
        match landing {
            Landing::On(moment) => self.world.arrive(moment, goal, LIMIT, LOOK).map(|way| way.tick),
            Landing::Done(tick, _) => Some(*tick),
        }
    }

    /// The window of a tap planned for step planned. entered - the earliest step at which one can tap at all (right after the previous jump),
    /// aim - which part of the window to aim at. None - the jump kills the thief however it is shifted.
    pub fn window(&mut self, from: &Moment, planned: i32, goal: usize, entered: i32, aim: f64) -> Option<Step> {
        let (places, _) = self.line(from, goal, planned + 2 * SIDE + 4);
        let middle = (0..places.len()).min_by_key(|k| (places[*k].tick - planned).abs())?;
        let mut order: Vec<usize> = (middle.saturating_sub(5)..places.len().min(middle + 6)).collect();
        order.sort_by_key(|k| k.abs_diff(middle));
        let known = vec![None; places.len()];
        let mut window = Window { solver: self, places, known, goal, entered, start: middle };
        window.start = order.into_iter().find(|k| window.look(*k).is_some())?;
        window.spread(aim)
    }

    // --- routes -----

    /// The easiest exact route through the goals goals to the chest. quick - the first one found will do.
    pub fn route(&mut self, goals: &[usize], quick: bool) -> Option<Route> {
        let begin = self.world.begin()?;
        let start = self.planner.work;
        let hoped = self.plan(&begin, *goals.first().unwrap_or(&CHEST))?.price;
        let mut best: Option<Route> = None;
        for (aim, middle, hurry) in WAYS_TO_TRY {
            self.planner.hurry = hurry;
            if let Some(found) = self.follow(&begin, goals, aim, middle)
                && best.as_ref().is_none_or(|best| found.price() < best.price())
            {
                best = Some(found);
            }
            // came out roughly as intended or already searched for long
            let enough = |best: &Route| quick || best.price() < hoped + 2.0 || self.planner.work > start + ENOUGH;
            if !goals.is_empty() || best.as_ref().is_some_and(enough) {
                break;
            }
        }
        self.planner.hurry = 1.0;
        best
    }

    /// A route to the chest through these items, in order.
    pub fn errand(&mut self, items: &[usize]) -> Option<Rc<Route>> {
        if let Some(known) = self.errands.get(items) {
            return known.clone();
        }
        let goals: Vec<usize> = items.iter().map(|n| n + 1).collect();
        let possible = !self.world.orders(items, MANY).is_empty();
        let found = possible.then(|| self.route(&goals, true)).flatten().map(Rc::new);
        self.errands.insert(items.to_vec(), found.clone());
        found
    }

    /// Follows the sketch to the goal. middle - put taps in the desired part of the window if it does not get harder further on than
    /// intended; otherwise first try exactly the steps in the sketch.
    fn follow(&mut self, begin: &Moment, goals: &[usize], aim: f64, middle: bool) -> Option<Route> {
        let mut goals = goals.iter().copied().chain([CHEST]);
        let (mut goal, mut here, mut entered) = (goals.next()?, begin.clone(), 0);
        let (mut taps, mut plan): (Vec<Tap>, Option<Plan>) = (Vec::new(), None);
        while taps.len() <= 40 {
            let now = match plan.take() {
                Some(plan) => plan,
                None => self.plan(&here, goal)?,
            };
            let landing = if let Some((planned, _, _)) = now.taps.first() {
                let step = self.window(&here, *planned, goal, entered, aim).or_else(|| {
                    // the sketch misled: an exact way, though not the easiest
                    let quick = self.world.arrive(&here, goal, LIMIT, SEARCH)?;
                    self.window(&here, *quick.taps.first()?, goal, entered, aim)
                })?;
                let (step, following) = self.better(step, &now, &here, goal, middle)?;
                (plan, entered) = (following, step.tap.jump + 1);
                taps.push(step.tap);
                step.next
            } else {
                match self.line(&here, goal, LIMIT).1 {
                    Some(Some(landing)) => landing, // will get there by itself
                    _ => return None,
                }
            };
            here = match landing {
                Landing::On(moment) => moment,
                Landing::Done(tick, after) => match (goals.next(), after) {
                    (Some(next), Some(after)) => {
                        (goal, plan) = (next, None);
                        after
                    }
                    _ => return self.finish(taps, tick), // the chest, sometimes in the same jump as the item
                },
            };
        }
        None
    }

    /// A sketch of the way ahead. If there is none but the goal is reachable, the price is high.
    fn plan(&mut self, from: &Moment, goal: usize) -> Option<Plan> {
        self.planner.plans(&self.world, from, &Wish::to(goal)).into_iter().next().or_else(|| {
            let quick = self.world.arrive(from, goal, LIMIT, SEARCH)?;
            let taps = quick.taps.iter().map(|tap| (*tap, *tap, *tap)).collect();
            Some(Plan { price: HARD, taps, trail: Rc::from([]) })
        })
    }

    /// Where to tap within the window: in the middle or exactly where planned. Returns the tap and the next sketch.
    fn better(&mut self, step: Step, plan: &Plan, from: &Moment, goal: usize, middle: bool) -> Option<(Step, Option<Plan>)> {
        let (tick, landing) = step.planned.clone();
        let planned = Step { tap: Tap { on: tick, jump: tick, ..step.tap }, next: landing, planned: step.planned.clone() };
        let tight = tightness(step.tap.width());
        let mut best: Option<(Step, Plan)> = None;
        for step in if middle { [step, planned] } else { [planned, step] } {
            let Landing::On(moment) = &step.next else { return Some((step, None)) };
            let Some(following) = self.plan(moment, goal) else { continue };
            let (cost, spent) = (following.price, tight + (moment.tick - from.tick) as f64 * TICK_PRICE);
            if best.as_ref().is_none_or(|best| cost < best.1.price) {
                best = Some((step, following));
            }
            if cost <= plan.price - spent + 1.0 {
                break; // no harder from here on than was intended
            }
        }
        best.map(|(step, following)| (step, Some(following)))
    }

    fn finish(&self, taps: Vec<Tap>, ticks: i32) -> Option<Route> {
        let way = pauses(&taps.iter().map(|tap| tap.on).collect::<Vec<_>>());
        self.checked(way, taps, ticks)
    }

    fn checked(&self, way: Vec<i32>, taps: Vec<Tap>, ticks: i32) -> Option<Route> {
        (self.world.replay(&presses(&way)).end == End::Won).then_some(Route { way, ticks, taps })
    }

    /// Windows of a finished recording: the same that route gives, but the taps stay where they are.
    pub fn measure(&mut self, way: &[i32]) -> Option<Route> {
        let (mut here, mut entered, mut now, mut taps) = (self.world.begin()?, 0, 0, Vec::new());
        for pause in way {
            now += pause;
            if now < here.tick - BUFFER {
                continue; // a wasted tap
            }
            let (places, end) = self.line(&here, CHEST, now.max(here.tick));
            let mut jump = places.last().map(|place| place.tick).filter(|tick| *tick >= now && end.is_none());
            if jump.is_none() {
                let (places, _) = self.line(&here, CHEST, now + BUFFER + 1);
                jump = places.iter().map(|place| place.tick).find(|tick| (now..=now + BUFFER).contains(tick));
            }
            let Some(jump) = jump else { continue };
            let step = self.window(&here, jump, CHEST, entered, 0.5)?;
            let (jump, landing) = step.planned;
            taps.push(Tap { on: now, jump, ..step.tap });
            match landing {
                Landing::Done(tick, _) => return self.checked(way.to_vec(), taps, tick),
                Landing::On(moment) => (here, entered) = (moment, jump + 1),
            }
        }
        match self.line(&here, CHEST, LIMIT).1 {
            Some(Some(Landing::Done(tick, _))) => self.checked(way.to_vec(), taps, tick),
            _ => None,
        }
    }

}

/// Search for the edges of the window around a successful tap start.
struct Window<'a> {
    solver: &'a mut Solver,
    places: Vec<Moment>,
    /// What a jump from each place gives: the landing and when the goal can be reached from there.
    known: Vec<Option<Option<(Landing, i32)>>>,
    goal: usize,
    entered: i32,
    start: usize,
}

impl Window<'_> {
    fn look(&mut self, k: usize) -> Option<i32> {
        if self.known[k].is_none() {
            let landing = self.solver.jump(&self.places[k], self.goal);
            let found = landing.and_then(|landing| self.solver.arrival(&landing, self.goal).map(|arrival| (landing, arrival)));
            self.known[k] = Some(found);
        }
        self.known[k].as_ref()?.as_ref().map(|found| found.1)
    }

    fn off(&self, a: usize, b: usize) -> i32 {
        (self.places[a].tick - self.places[b].tick).abs()
    }

    /// way places further, if that place is still within the window and the gap between places is not too large.
    fn beside(&self, k: usize, way: isize) -> Option<usize> {
        let next = k.checked_add_signed(way).filter(|next| *next < self.places.len())?;
        (self.off(next, k) - 1 <= BUFFER && self.off(next, self.start) <= SIDE).then_some(next)
    }

    /// The farthest place up to which everything in a row works: leads to the goal no later than step latest. Next to the tap we check
    /// every step, beyond 8 steps every third one: the window is already wide there, and the search takes a third of the time.
    fn edge(&mut self, way: isize, latest: i32) -> usize {
        let mut k = self.start;
        while let Some(next) = self.beside(k, way) {
            let leap = if self.off(k, self.start) > 8 {
                self.beside(next, way).and_then(|next| self.beside(next, way))
            } else {
                None
            };
            if let Some(leap) = leap.filter(|leap| self.good(*leap, latest)) {
                k = leap;
            } else if self.good(next, latest) {
                k = next;
            } else {
                break;
            }
        }
        k
    }

    fn good(&mut self, k: usize, latest: i32) -> bool {
        self.look(k).is_some_and(|arrival| arrival <= latest)
    }

    /// One can also tap slightly before the thief touches a foothold, if he could not jump otherwise before that.
    fn early(&self, k: usize) -> i32 {
        let free = if k > 0 { self.places[k - 1].tick + 1 } else { self.entered };
        free.max(self.places[k].tick - BUFFER)
    }

    fn spread(mut self, aim: f64) -> Option<Step> {
        let latest = self.look(self.start)? + LATE;
        let (first, last) = (self.edge(-1, NEVER), self.edge(1, NEVER));
        let (clean_first, clean_last) = (self.edge(-1, latest), self.edge(1, latest));
        let (low, high) = (self.early(clean_first), self.places[clean_last].tick);
        let middle = low as f64 + (high - low) as f64 * aim;
        // A wide window was checked every third step: the step for the tap itself must be checked too
        let mut order: Vec<usize> = (clean_first..=clean_last).collect();
        order.sort_by(|a, b| (self.places[*a].tick as f64 - middle).abs().total_cmp(&(self.places[*b].tick as f64 - middle).abs()));
        let chosen = order.into_iter().find(|k| self.good(*k, latest))?;
        let jump = self.places[chosen].tick;
        // the middle of the window is still in the air
        let on = if chosen == clean_first && middle < jump as f64 { self.early(chosen).max(middle as i32) } else { jump };
        let tap = Tap { on, jump, low: self.early(first), high: self.places[last].tick, clean_low: low, clean_high: high };
        let landing = |k: usize| self.known[k].clone().flatten().map(|found| found.0);
        Some(Step { tap, next: landing(chosen)?, planned: (self.places[self.start].tick, landing(self.start)?) })
    }
}
