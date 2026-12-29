//! Big maps without a chest: Mystic Realm and the Catacombs roads. Traps there go out after the first hit and do not hold the thief, so we look
//! only at the walls: where he can get to, whether he can get out of there and where along the way something can be put.

use std::collections::VecDeque;

use crate::physics::{CELL, Point, State};
use crate::room::{Map, Set};
use crate::walls::Walls;

/// Positions that differ by less count as the same.
const PLACE: f64 = 6.0;
const FALL: f64 = 60.0;
/// We don't follow a flight longer than this: the thief is stuck.
const LONGEST: i32 = 600;
/// Side of the patch we measure the road with.
pub const PATCH: f64 = 32.0;

/// A patch of the map: column and row.
pub type Patch = (i32, i32);

struct Leap {
    ticks: i32,
    end: u32,
    seen: Vec<Patch>,
}

/// Everywhere the thief can get to from the start.
pub struct Open {
    places: Vec<State>,
    /// Two moves from each place: run on and jump.
    leaps: Vec<[Leap; 2]>,
}

fn patch(at: Point) -> Patch {
    ((at[0] / PATCH).floor() as i32, (at[1] / PATCH).floor() as i32)
}

impl Open {
    pub fn new(room: &[String], door: Point) -> Open {
        let walls = Walls::new(room);
        let mut start = State::start(door);
        while start.can_jump() == 0 {
            start = start.step(&walls, false);
        }
        let mut open = Open { places: vec![start], leaps: vec![] };
        let mut known: Map<u64, u32> = Map::default();
        known.insert(key(&start), 0);
        while open.leaps.len() < open.places.len() {
            let from = open.places[open.leaps.len()];
            let leaps = [false, true].map(|tap| {
                let (mut state, mut ticks, mut seen) = (from.step(&walls, tap), 1, vec![patch(from.at)]);
                while state.can_jump() == 0 && ticks < LONGEST {
                    if seen.last() != Some(&patch(state.at)) {
                        seen.push(patch(state.at));
                    }
                    (state, ticks) = (state.step(&walls, false), ticks + 1);
                }
                let next = open.places.len() as u32;
                let end = *known.entry(key(&state)).or_insert(next);
                if end == next {
                    open.places.push(state);
                }
                Leap { ticks, end, seen }
            });
            open.leaps.push(leaps);
        }
        open
    }

    /// Where one of these places can be reached from.
    fn back(&self, goal: impl Fn(&State) -> bool) -> Vec<bool> {
        let mut from: Vec<Vec<u32>> = vec![vec![]; self.places.len()];
        for (n, leaps) in self.leaps.iter().enumerate() {
            leaps.iter().for_each(|leap| from[leap.end as usize].push(n as u32));
        }
        let mut good: Vec<bool> = self.places.iter().map(goal).collect();
        let mut queue: VecDeque<u32> = (0..good.len() as u32).filter(|n| good[*n as usize]).collect();
        while let Some(n) = queue.pop_front() {
            for one in &from[n as usize] {
                if !std::mem::replace(&mut good[*one as usize], true) {
                    queue.push_back(*one);
                }
            }
        }
        good
    }

    /// Patches the thief can roam for as long as he likes, and how many there are from which he can no longer get back to the start.
    pub fn round(&self) -> (Set<Patch>, usize) {
        let home = self.places[0].at;
        let good = self.back(|state| (state.at[0] - home[0]).abs() < CELL && (state.at[1] - home[1]).abs() < CELL / 2.0);
        self.split(&good)
    }

    /// The road to the right edge: which patches lead there, how many there are with no way out, and in how many steps the fastest one gets there.
    pub fn through(&self, right: f64) -> Option<(Set<Patch>, usize, i32)> {
        let good = self.back(|state| state.at[0] >= right);
        let ticks = self.fastest(right)?;
        let (safe, stuck) = self.split(&good);
        Some((safe, stuck, ticks))
    }

    fn split(&self, good: &[bool]) -> (Set<Patch>, usize) {
        let (mut safe, mut bad): (Set<Patch>, Set<Patch>) = Default::default();
        for (n, leaps) in self.leaps.iter().enumerate() {
            for leap in leaps {
                let set = if good[n] && good[leap.end as usize] { &mut safe } else { &mut bad };
                set.extend(&leap.seen);
            }
        }
        let stuck = bad.difference(&safe).count();
        (safe, stuck)
    }

    fn fastest(&self, right: f64) -> Option<i32> {
        let mut times = vec![i32::MAX; self.places.len()];
        let mut queue = std::collections::BinaryHeap::from([(std::cmp::Reverse(0), 0u32)]);
        times[0] = 0;
        while let Some((std::cmp::Reverse(time), n)) = queue.pop() {
            if self.places[n as usize].at[0] >= right {
                return Some(time);
            }
            if time > times[n as usize] {
                continue;
            }
            for leap in &self.leaps[n as usize] {
                let then = time + leap.ticks;
                if then < times[leap.end as usize] {
                    times[leap.end as usize] = then;
                    queue.push((std::cmp::Reverse(then), leap.end));
                }
            }
        }
        None
    }
}

fn key(state: &State) -> u64 {
    let part = |value: f64, size: f64| ((value / size).round() as i64 + 8192) as u64 & 0x3fff;
    let rest = state.touch.iter().fold(state.jump as u64 * 2 + u64::from(state.side > 0.0), |sum, touch| sum * 2 + u64::from(*touch));
    part(state.at[0], PLACE) << 48 | part(state.at[1], PLACE) << 32 | part(state.speed[1], FALL) << 16 | rest
}
