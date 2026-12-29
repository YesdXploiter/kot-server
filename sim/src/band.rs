//! The thieves of one attempt, step by step. Usually there is one thief. The "Gang of Thieves" potion adds five more: they come out of the
//! door one after another, jump on the same press and pass through each other.
//!
//! The attempt succeeds as soon as any of them reaches the chest, and fails when the last one dies: only then does the game take away
//! health. Instead of the dead main thief the player controls the one who came out of the door last.

use crate::physics::{CRYSTAL_REACH, Point, State, TOTEM_RADIUS, near, touches};
use crate::replay::{End, Replay, Spots};
use crate::traps::{Hunters, SHOT_RADIUS, Traps};
use crate::walls::Walls;

/// This many thieves come to help, each this many steps later than the previous one.
const GANG: i32 = 5;
const GANG_EVERY: i32 = 5;
/// A thief who almost coincides with others jumps later: by this many steps for each of them. Otherwise the gang would merge into one.
const CLOSE: f64 = 3.0;
const CLOSE_WAITS: i32 = 10;

/// Where it all happens.
#[derive(Clone, Copy)]
pub struct Ground<'a> {
    pub walls: &'a Walls,
    pub traps: &'a Traps,
    pub spots: &'a Spots,
}

struct Fellow {
    state: State,
    /// Where it was one step back.
    was: Point,
    /// On which steps it jumps.
    taps: Vec<i32>,
}

impl Fellow {
    fn new(ground: Ground) -> Fellow {
        Fellow { state: State::start(ground.spots.door), was: ground.spots.door, taps: Vec::new() }
    }
}

pub struct Band {
    /// The main one: the player controls him, the hunters follow him.
    leader: Fellow,
    /// The rest, in the order they came out of the door.
    others: Vec<Fellow>,
    /// How many more thieves will come.
    coming: i32,
    tick: i32,
    pub hunters: Hunters,
    /// Numbers of the collected crystals.
    pub crystals: Vec<usize>,
}

impl Band {
    pub fn new(ground: Ground, gang: bool) -> Band {
        let (coming, leader) = (if gang { GANG } else { 0 }, Fellow::new(ground));
        Band { leader, others: Vec::new(), coming, tick: 0, hunters: ground.traps.hunters(), crystals: Vec::new() }
    }

    pub fn leader(&self) -> &State {
        &self.leader.state
    }

    /// Runs up to step until inclusive. None: the attempt is not over yet.
    pub fn run(&mut self, ground: Ground, presses: &[i32], until: i32) -> Option<Replay> {
        while self.tick <= until {
            let end = self.step(ground, presses.binary_search(&self.tick).is_ok());
            if end.is_some() {
                return end;
            }
        }
        None
    }

    fn step(&mut self, ground: Ground, tap: bool) -> Option<Replay> {
        let Ground { walls, traps, spots } = ground;
        let (tick, before) = (self.tick, self.leader.state.at);
        self.tick += 1;
        if tap {
            self.tap(tick);
        }
        for thief in self.others.iter_mut().chain([&mut self.leader]) {
            thief.was = thief.state.at;
            thief.state = thief.state.step(walls, thief.taps.contains(&tick));
        }
        for (n, item) in spots.items.iter().enumerate() {
            if self.all().any(|thief| near(thief.state.at, *item, CRYSTAL_REACH)) && !self.crystals.contains(&n) {
                self.crystals.push(n);
            }
        }
        let hunters = &mut self.hunters;
        let State { at, touch, .. } = self.leader.state;
        let caught = traps.follow(walls, hunters, before, at, touch.contains(&true), tick);
        if traps.shot_ticks.binary_search(&tick).is_ok() {
            traps.shoot(walls, at, tick, &mut hunters.shots);
        }
        let killed = |thief: &Fellow| {
            let (was, at) = (thief.was, thief.state.at);
            traps.still.iter().any(|still| still.hits(was, at))
                || traps.tracks.iter().any(|track| track.hits(was, at, tick))
                || traps.bitten(hunters, was, at)
                || hunters.shots.iter().any(|shot| shot.way.get((tick - shot.start) as usize).is_some_and(|shot| touches(at, *shot, SHOT_RADIUS)))
        };
        self.others.retain(|thief| !killed(thief));
        if caught || killed(&self.leader) {
            let Some(heir) = self.others.pop() else {
                let at = self.leader.state.at;
                return Some(self.over(End::Died(traps.killer(at, tick, &self.hunters)), tick + 1, at));
            };
            self.leader = Fellow { taps: Vec::new(), ..heir };
            self.hunters.forget();
        }
        let winner = self.all().map(|thief| thief.state.at).find(|at| touches(*at, spots.totem, TOTEM_RADIUS));
        if let Some(at) = winner {
            return Some(self.over(End::Won, tick, at));
        }
        if self.coming > 0 && self.tick % GANG_EVERY == 0 {
            self.others.push(Fellow::new(ground));
            self.coming -= 1;
        }
        None
    }

    fn all(&self) -> impl Iterator<Item = &Fellow> {
        [&self.leader].into_iter().chain(&self.others)
    }

    /// Everyone jumps, but those running close together do so in turn.
    fn tap(&mut self, tick: i32) {
        self.leader.taps.push(tick);
        for n in 0..self.others.len() {
            let at = self.others[n].state.at;
            let close = self.all().take(n + 1).filter(|other| near(other.state.at, at, CLOSE)).count();
            self.others[n].taps.push(tick + CLOSE_WAITS * close as i32);
        }
    }

    fn over(&mut self, end: End, tick: i32, at: Point) -> Replay {
        Replay { end, tick, at, crystals: std::mem::take(&mut self.crystals) }
    }
}
