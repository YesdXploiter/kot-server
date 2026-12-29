//! Ways that still have to be figured out. At first the thief sees only the planner's sketch, but sometimes the owner's way is easier, or a
//! way around that even the owner did not think of.

use std::rc::Rc;

use crate::Dungeon;
use crate::crowd::{Crowd, Way};
use crate::danger::LEARNERS;
use crate::replay::pauses;
use crate::solver::{Route, Solver};

/// How much easier a way must be to leave the planned one for it: that is three extra taps or one tight one.
pub const EASIER: f64 = 1.5;
/// How often a newcomer and a master notice a way in one attempt: crystals lie on the owner's way, while a way around is not marked at all.
const MARKED: [f64; 2] = [0.4, 0.9];
const HIDDEN: [f64; 2] = [0.05, 0.4];

/// A noticed way.
#[derive(Clone)]
pub struct Idea {
    /// The steps at which the thief jumps.
    pub jumps: Rc<[i32]>,
    /// This is the owner's way.
    pub own: bool,
}

impl Idea {
    fn new(route: &Route, own: bool) -> Idea {
        Idea { jumps: route.taps.iter().map(|tap| tap.jump).collect(), own }
    }

    pub fn chance(&self, skill: f64) -> f64 {
        let [novice, master] = if self.own { MARKED } else { HIDDEN };
        novice + (master - novice) * skill.clamp(0.0, 1.0)
    }
}

/// The easiest of these ways: pauses between taps.
pub fn easiest_way(dungeon: &Dungeon, ways: &[Way]) -> Option<Vec<i32>> {
    easiest(&mut Solver::new(dungeon), ways).map(|route| route.way)
}

fn easiest(solver: &mut Solver, ways: &[Way]) -> Option<Route> {
    ways.iter().filter_map(|way| solver.measure(&pauses(way))).min_by(|one, two| one.price().total_cmp(&two.price()))
}

/// Ways noticeably easier than the planned one, if any: the owner's and the best of `ways`.
pub fn ideas(solver: &mut Solver, dungeon: &Dungeon, ways: &[Way]) -> Vec<Idea> {
    let mut least = solver.route(&[], true).map_or(f64::INFINITY, |route| route.price());
    let mut out = Vec::new();
    for (route, own) in [(solver.measure(&dungeon.way), true), (easiest(solver, ways), false)] {
        if let Some(route) = route.filter(|route| route.price() < least - EASIER) {
            least = route.price();
            out.push(Idea::new(&route, own));
        }
    }
    out
}

/// Ways that a small crowd of thieves will find.
pub fn search(dungeon: &Dungeon) -> Vec<Way> {
    Crowd::of(dungeon, LEARNERS).and_then(|crowd| crowd.found(dungeon)).map_or(Vec::new(), |routes| routes.ways)
}
