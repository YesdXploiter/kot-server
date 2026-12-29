//! Plays back a run recording step by step, without search and without remembered flights.

use crate::band::{Band, Ground};
use crate::physics::{Point, State, TOTEM_RADIUS, touches};
use crate::traps::{LIMIT, Traps};
use crate::world::World;
use crate::{CRYSTAL, DOOR, Dungeon, TOTEM};
use crate::walls::Walls;

/// How the recording ended.
#[derive(Clone, Debug, PartialEq)]
pub enum End {
    Won,
    /// Died; holds the index in `Dungeon::objects` of the object that killed.
    Died(usize),
    /// Neither chest nor death within half a minute.
    Lost,
}

#[derive(Clone, Debug)]
pub struct Replay {
    pub end: End,
    /// The last step and the thief's place at it. The game learns of a death one step later and writes down that step.
    pub tick: i32,
    pub at: Point,
    /// Indices of the crystals taken, from zero.
    pub crystals: Vec<usize>,
}

/// Where the thief runs from and what can be taken in the dungeon.
pub struct Spots {
    pub door: Point,
    pub totem: Point,
    /// Crystals. Item n is goal number n + 1.
    pub items: Vec<Point>,
}

impl Spots {
    pub fn new(dungeon: &Dungeon) -> Spots {
        let place = |kind, other| dungeon.places(kind).next().unwrap_or(other);
        Spots { door: place(DOOR, [64.0, 114.0]), totem: place(TOTEM, [-9999.0; 2]), items: dungeon.places(CRYSTAL).collect() }
    }
}

/// Tap steps from the pauses between them, and back.
pub fn presses(way: &[i32]) -> Vec<i32> {
    let mut tick = 0;
    way.iter()
        .map(|pause| {
            tick += pause;
            tick
        })
        .collect()
}

pub fn pauses(presses: &[i32]) -> Vec<i32> {
    let mut before = 0;
    presses.iter().map(|press| press - std::mem::replace(&mut before, *press)).collect()
}

/// Where the thief was at each step if there are no traps.
pub fn trace(walls: &Walls, door: Point, presses: &[i32], ticks: i32) -> Vec<Point> {
    let mut state = State::start(door);
    let step = |tick| {
        state = state.step(walls, presses.binary_search(&tick).is_ok());
        state.at
    };
    (0..ticks).map(step).collect()
}

/// A dungeon in which recordings are only played back.
pub struct Stage {
    walls: Walls,
    traps: Traps,
    spots: Spots,
}

impl Stage {
    pub fn new(dungeon: &Dungeon) -> Stage {
        let walls = Walls::of(dungeon);
        Stage { traps: Traps::new(&walls, dungeon), walls, spots: Spots::new(dungeon) }
    }

    fn ground(&self) -> Ground<'_> {
        Ground { walls: &self.walls, traps: &self.traps, spots: &self.spots }
    }

    pub fn replay(&self, presses: &[i32]) -> Replay {
        run(self.ground(), presses, false)
    }

    /// Whether the thief reaches the chest by step until.
    pub fn wins(&self, presses: &[i32], until: i32) -> bool {
        Band::new(self.ground(), false).run(self.ground(), presses, until).is_some_and(|run| run.end == End::Won)
    }

    /// When the thief died or got there and how many steps he had left to the chest if there were no traps. None if he would not have got there
    /// by step until anyway.
    pub fn left(&self, presses: &[i32], until: i32) -> Option<(i32, i32)> {
        let mut band = Band::new(self.ground(), false);
        let run = band.run(self.ground(), presses, until)?;
        if run.end == End::Won {
            return Some((run.tick, 0));
        }
        let mut state = *band.leader();
        let mut arrives = |tick: &i32| {
            state = state.step(&self.walls, presses.binary_search(tick).is_ok());
            touches(state.at, self.spots.totem, TOTEM_RADIUS)
        };
        (run.tick..=until).find(&mut arrives).map(|tick| (run.tick, tick + 1 - run.tick))
    }

    /// Where the thief was at each step. None if he did not reach the chest.
    pub fn walk(&self, presses: &[i32]) -> Option<Vec<Point>> {
        let run = self.replay(presses);
        (run.end == End::Won).then(|| trace(&self.walls, self.spots.door, presses, run.tick + 1))
    }
}

/// Plays back the pauses between taps. For the recording of a thief who died, first cut off the last two numbers: the wait and -1.
pub fn replay(dungeon: &Dungeon, way: &[i32]) -> Replay {
    Stage::new(dungeon).replay(&presses(way))
}

/// The same, but the thief drank the "Gang of Thieves" potion.
pub fn replay_gang(dungeon: &Dungeon, way: &[i32]) -> Replay {
    run(Stage::new(dungeon).ground(), &presses(way), true)
}

impl World {
    pub fn ground(&self) -> Ground<'_> {
        Ground { walls: &self.room.walls, traps: &self.traps, spots: &self.spots }
    }

    pub fn replay(&self, presses: &[i32]) -> Replay {
        run(self.ground(), presses, false)
    }
}

fn run(ground: Ground, presses: &[i32], gang: bool) -> Replay {
    let mut band = Band::new(ground, gang);
    let end = band.run(ground, presses, LIMIT - 1);
    end.unwrap_or_else(|| Replay { end: End::Lost, tick: LIMIT - 1, at: band.leader().at, crystals: band.crystals })
}
