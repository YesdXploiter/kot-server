//! Difficulty of a finished dungeon: a number from 0 to 10.
//!
//! It is made of three parts: how narrow the tap windows are, how many taps there are in total, and how much window width there is per tap.
//! The easiest route decides, others almost as easy help a little.

use serde::{Deserialize, Serialize};

use crate::{Dungeon, End};
use crate::plan::{EASY, Plan, Wish, tightness};
use crate::solver::{Solver, Tap};
use crate::traps::LIMIT;
use crate::world::{CHEST, World};

/// Weight of a tap itself, even the simplest one.
const TAP_COST: f64 = 0.5;
/// This much easier if there is a second route like it.
const OTHER_ROUTES: f64 = 1.5;
/// Routes harder than the best by more than this do not matter.
const SPREAD: f64 = 10.0;
/// Pauses between taps of someone who taps indiscriminately, in steps: from rapid fire to five times a second.
const SPAM: [i32; 3] = [6, 9, 12];
/// Nobody waits at the door longer than this many steps. We don't try the start of the rapid fire at every step.
const PATIENT: i32 = 360;
const SPAM_STEP: i32 = 3;
/// If the rapid fire can be started at any of this many first steps, one cannot go wrong.
const SURE: i32 = 12;
/// Conversion of weight into a number from 0 to 10.
const SCALE: f64 = 1.75;
const FREE: f64 = 1.7;

/// Dungeon rating.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rating {
    /// 0 - gets there by himself, 10 - as hard as it gets.
    pub difficulty: f64,
    /// The easiest route: pauses between taps.
    pub way: Vec<i32>,
    /// How many steps it lasts.
    pub ticks: i32,
    /// Tap windows of this route, in steps.
    pub windows: Vec<i32>,
    /// How many routes of comparable difficulty there are in total.
    pub routes: usize,
}

/// Rates a dungeon. None if it could not be beaten. The way recorded in the dungeon is counted too.
pub fn rate(dungeon: &Dungeon) -> Option<Rating> {
    rate_known(&mut Solver::new(dungeon), &dungeon.way)
}

pub fn rate_known(solver: &mut Solver, way: &[i32]) -> Option<Rating> {
    let found = solver.route(&[], false);
    let known = if way.is_empty() { None } else { solver.measure(way) };
    let best = match (found, known) {
        (Some(found), Some(known)) => if known.price() < found.price() { known } else { found },
        (found, known) => found.or(known)?,
    };
    let whole = burden(&best.taps);
    let exact = whole.min(spammed(&solver.world, &best.taps));
    let budget = if solver.world.hunting { None } else { Some(900) };
    let wish = Wish { count: 4, spread: SPREAD, budget, ..Wish::to(CHEST) };
    let plans = solver.planner.plans(&solver.world, &solver.world.begin()?, &wish);
    // the sketch is a bit optimistic: we shift it by the difference from the exact route
    let shift = whole - plans.first().map_or(0.0, rough);
    let others = plans.iter().skip(1).map(|plan| exact.max(rough(plan) + shift)).filter(|one| *one < exact + SPREAD);
    let burdens: Vec<f64> = [exact].into_iter().chain(others).collect();
    let windows = best.taps.iter().map(|tap| tap.width()).collect();
    let weight = -OTHER_ROUTES * burdens.iter().map(|one| 2f64.powf(-one / OTHER_ROUTES)).sum::<f64>().log2();
    Some(Rating { difficulty: (scale(weight) * 100.0).round() / 100.0, way: best.way, ticks: best.ticks, windows, routes: burdens.len() })
}

/// Ratio of the average window width to the number of taps, turned into weight: few steps per tap is heavy.
fn crowd(widths: &[i32]) -> f64 {
    let count = widths.len() as f64;
    let share = widths.iter().map(|width| EASY.min(*width)).sum::<i32>() as f64 / count / count;
    (1.0 + EASY as f64 / share).log2()
}

/// Weight of these taps.
fn burden(taps: &[Tap]) -> f64 {
    let widths: Vec<i32> = taps.iter().map(|tap| tap.width()).collect();
    if widths.is_empty() {
        return 0.0;
    }
    taps.iter().map(|tap| tap.strain()).sum::<f64>() + TAP_COST * widths.len() as f64 + crowd(&widths)
}

/// Weight for someone who from some point taps rapidly and watches nothing: only what has to be done on time counts.
/// The rapid fire can be started in place of any tap of the route, or simply after waiting for the right moment.
fn spammed(world: &World, taps: &[Tap]) -> f64 {
    let wins = |before: &[Tap], start: i32| SPAM.iter().all(|pause| {
        let presses: Vec<i32> = before.iter().map(|tap| tap.on).chain((start..LIMIT).step_by(*pause as usize)).collect();
        world.replay(&presses).end == End::Won
    });
    let along = (0..taps.len()).find(|n| {
        let Tap { low, high, .. } = taps[*n];
        [low, (low + high) / 2, high].into_iter().all(|start| wins(&taps[..*n], start))
    });
    let along = along.map_or(f64::INFINITY, |n| burden(&taps[..=n]));
    // The widest interval during which the rapid fire can be started at the door
    let (mut widest, mut from) = (0, None);
    for start in (0..PATIENT).step_by(SPAM_STEP as usize) {
        if !wins(&[], start) {
            from = None;
        } else {
            widest = widest.max(start - *from.get_or_insert(start) + SPAM_STEP);
        }
        if from == Some(0) && widest >= SURE {
            return 0.0; // tap from the very start and you will get there
        }
    }
    let waited = Tap { on: 0, jump: 0, low: 1, high: widest, clean_low: 1, clean_high: widest };
    along.min(if widest > 0 { burden(&[waited]) } else { f64::INFINITY })
}

/// The same from the sketch: windows are approximate, the second pass is not counted.
fn rough(plan: &Plan) -> f64 {
    let widths: Vec<i32> = plan.taps.iter().map(|(_, low, high)| high - low + 1).collect();
    if widths.is_empty() {
        return 0.0;
    }
    widths.iter().map(|width| tightness(*width)).sum::<f64>() + TAP_COST * widths.len() as f64 + crowd(&widths)
}

/// A number from 0 to 10 by the weight of the taps.
fn scale(weight: f64) -> f64 {
    (SCALE * (weight.max(FREE) / FREE).log2()).clamp(0.0, 10.0)
}
