//! A dungeon without a server or a phone: thief physics, pathfinding, play with mistakes, usefulness of traps, trap placement.
//!
//! What to call:
//! - [`play`] - a thief of a given skill plays a raid: attempts, deaths, how much health is left. If there are several thieves,
//!   create a [`Game`] once and call [`Game::play`]: scouting the dungeon costs more than the play itself. A thief who has drunk
//!   potions plays through [`Game::play_with`];
//! - [`danger`] - how useful each trap is, [`retrace`] - find the way again;
//! - [`rate`] - difficulty from 0 to 10 and the easiest way;
//! - [`Crowd`] - place traps so that each one is needed, [`furnish`] - put them into a home at random;
//! - [`Home`] - a home from `content/homes.json`;
//! - [`replay`] - how a finished recording of taps ends, [`replay_gang`] - the same for a gang of thieves;
//! - [`on_way`] - whether the crystals lie on the recorded way.
//!
//! Time is counted in game steps (about 60 per second), distances in map units (a cell is 128). Everything depends only on the input:
//! the same `seed` gives the same answer. It runs in a single thread, a `Game` cannot be passed between threads.
//!
//! - [`open`] - the big event maps: where the thief can get to and whether he can get out of there.
//!
//! Inside: `physics` - thief movement, `traps` - trap movement (`hop` - hopblob, `hound` - hound), `band` - the thieves of one attempt,
//! `room` - all jumps in a room, `world` - whether the thief can get there from here, `plan` - rough plan, `solver` - exact way and tap
//! windows, `player` - play with mistakes, `potion` - potions, `maker` - trap placement.
//! Traps in homes are placed by the program `src/bin/homes.rs`.

mod band;
mod body;
mod crowd;
mod crystals;
mod danger;
mod design;
mod home;
mod hop;
mod hound;
mod ideas;
mod maker;
pub mod open;
mod physics;
mod plan;
mod player;
mod potion;
mod rating;
mod replay;
mod ricochet;
mod room;
mod solver;
mod traps;
mod walls;
mod world;

pub use crystals::{CRYSTALS, on_way, scatter};
pub use crowd::Crowd;
pub use danger::{Danger, USEFUL, danger};
pub use design::{Brief, Designer, POSSIBLE, SHARES, SKILLS, allowed, chance, goes_with, odds, useless};
pub use home::Home;
pub use ideas::easiest_way;
pub use maker::{Graded, TRAPS_IN_HOUSE, furnish, furnish_near, furnish_well, retrace, tricky};
pub use player::{Game, Run, Thief, play};
pub use potion::{Potion, SLOWER};
pub use rating::{Rating, rate};
pub use replay::{End, Replay, replay, replay_gang};
use serde::{Deserialize, Serialize};

/// Kinds of objects in a dungeon.
pub const DOOR: i32 = 1;
pub const TOTEM: i32 = 2;
pub const GUN: i32 = 4;
pub const AIMING_GUN: i32 = 6;
/// Gravity switch.
pub const SWITCH: i32 = 7;
pub const SAW: i32 = 8;
pub const RED_GUARD: i32 = 9;
pub const BLUE_GUARD: i32 = 10;
/// Platform and trampoline: from below and from the side the thief flies right through, and on top he stands.
pub const PLATFORM: i32 = 11;
pub const TRAMPOLINE: i32 = 12;
/// Not traps but parts of the room: they kill nobody, the owner can move them but not remove them.
pub const PARTS: [i32; 3] = [SWITCH, PLATFORM, TRAMPOLINE];
pub const BIRD: i32 = 14;
pub const CRYSTAL: i32 = 18;
pub const RICOCHET: i32 = 21;
pub const FLAME: i32 = 39;
pub const ROASTER: i32 = 40;
pub const WARDER: i32 = 42;
pub const HOUND: i32 = 44;
pub const ELECTRO: i32 = 46;
pub const SPIDER: i32 = 47;
pub const HOPBLOB: i32 = 48;

/// Traps from simple to tricky. The first `READY` appear in ready-made sets, the rest come up only in a random one.
pub const TRAPS: [i32; 14] = [SAW, RED_GUARD, BLUE_GUARD, GUN, BIRD, AIMING_GUN, RICOCHET, FLAME, HOPBLOB, SPIDER, WARDER, ELECTRO, ROASTER, HOUND];
pub const READY: usize = 10;

/// How far the game's editor lets one drag the end of a red guard's path and the center of a blue guard's circle. Traps there are placed on
/// a half-cell grid.
pub const RED_WALK: std::ops::RangeInclusive<i32> = 192..=448;
pub const BLUE_RADIUS: std::ops::RangeInclusive<i32> = 64..=128;
/// The warder travels through walls too.
pub const WARDER_WALK: std::ops::RangeInclusive<i32> = 64..=896;
const HALF: i32 = 64;

/// A room of 7x4 cells (`#` - wall) and the objects in it: `[kind, x, y, more...]`, as in `content/homes.json`.
/// More: everything that shoots one way, and the ricochet, has a rotation in degrees (0 left, 90 up, 180 right, 270 down), and for the hound
/// what it is attached to is written the same way. The red guard and the warder have (after the rotation) the offset to the other end of the
/// path, the blue guard to the center of the circle, the hopblob the side of the first hop: 1 right, -1 left.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Dungeon {
    pub room: Vec<String>,
    pub objects: Vec<Vec<i32>>,
    /// A verified way: pauses between taps in steps.
    #[serde(default)]
    pub way: Vec<i32>,
}

/// Where a right-angle rotation points.
pub(crate) fn ahead(turn: i32) -> Option<[i32; 2]> {
    Some(match turn {
        0 => [-1, 0],
        90 => [0, -1],
        180 => [1, 0],
        270 => [0, 1],
        _ => return None,
    })
}

/// Column and row of the half-cell, as the game's editor counts them.
fn spot(thing: &[i32]) -> [i32; 2] {
    [1, 2].map(|n| (thing[n] + 1).div_euclid(HALF))
}

impl Dungeon {
    /// Indices of the traps among the objects.
    pub fn traps(&self) -> impl Iterator<Item = usize> {
        self.objects.iter().enumerate().filter(|(_, thing)| TRAPS.contains(&thing[0])).map(|(n, _)| n)
    }

    /// The switch flips the hopblob too, and how it hops on platforms has not been worked out: we don't put it into such homes.
    pub fn suits_hopblob(&self) -> bool {
        !self.objects.iter().any(|thing| PARTS.contains(&thing[0]))
    }

    /// An object that cannot be placed like this in the game's editor: off the grid, in a wall, on top of another, wrongly rotated, too close to
    /// the door or chest, or a guard path of the wrong length.
    pub fn impossible(&self) -> Option<&[i32]> {
        let still = self.objects.iter().find(|thing| !self.holds(thing) || thing[0] == SWITCH && self.crowded(thing));
        let traps: Vec<&[i32]> = self.traps().map(|n| self.objects[n].as_slice()).collect();
        let trap = || traps.iter().enumerate().find(|(n, trap)| !self.allows(trap) || traps[..*n].iter().any(|other| other[1..3] == trap[1..3]));
        still.map(Vec::as_slice).or_else(|| trap().map(|(_, trap)| *trap))
    }

    fn free(&self, x: i32, y: i32) -> bool {
        let cell = |value: i32| usize::try_from(value.div_euclid(2 * HALF)).ok();
        cell(y).and_then(|y| self.room.get(y)?.as_bytes().get(cell(x)?)).is_some_and(|cell| *cell != b'#')
    }

    /// The door, chest and switch take up four half-cells, and under a platform there are two: there must be no walls there.
    fn holds(&self, thing: &[i32]) -> bool {
        let (below, rows) = match thing[0] {
            DOOR => (50, -1..=0),
            TOTEM => (35, -1..=0),
            SWITCH => (0, -1..=0),
            PLATFORM | TRAMPOLINE => (0, 0..=0),
            _ => return true,
        };
        let ([column, row], half) = (spot(thing), HALF / 2);
        thing[1] % HALF == 0 && thing[2] % HALF == below && rows.into_iter().all(|up| [-1, 0].iter().all(|left| self.free((column + left) * HALF + half, (row + up) * HALF + half)))
    }

    /// The game does not allow closer: a door has a four by four half-cell area free, a chest two by two. The switch itself is twice as big as
    /// a trap. The ricochet and the blue guard have a few more restrictions.
    pub(crate) fn crowded(&self, thing: &[i32]) -> bool {
        let ([x, y], more) = (spot(thing), i32::from(thing[0] == SWITCH));
        let close = |kind: i32, reach: i32| {
            self.objects.iter().filter(move |end| end[0] == kind).map(|end| spot(end)).any(|[column, row]| {
                let (dx, dy, inside) = (x - column, y - row, -reach..reach + more);
                inside.contains(&dx) && inside.contains(&dy)
                    || kind == DOOR && (thing[0] == RICOCHET && (dx, dy) == (2, -1) || thing[0] == BLUE_GUARD && (-1..1).contains(&dx) && dy == 2)
            })
        };
        close(DOOR, 2) || close(TOTEM, 1)
    }

    fn allows(&self, trap: &[i32]) -> bool {
        if self.crowded(trap) {
            return false;
        }
        let (x, y, more) = (trap[1], trap[2], &trap[3..]);
        let free = |x: i32, y: i32| self.free(x, y);
        // Offset of a guard's handle: in a straight line and by a whole number of grid steps
        let shift = |[dx, dy]: [i32; 2], range: &std::ops::RangeInclusive<i32>| {
            let length = dx.abs() + dy.abs();
            ((dx == 0 || dy == 0) && length % HALF == 0 && range.contains(&length)).then(|| (length / HALF, dx.signum() * HALF, dy.signum() * HALF))
        };
        let on_grid = [x, y].iter().all(|value| value.rem_euclid(HALF) == HALF / 2);
        if trap[0] == WARDER {
            let inside = |x: i32, y: i32| (0..14 * HALF).contains(&x) && (0..8 * HALF).contains(&y);
            let (dx, dy) = (more[1], more[2]);
            return on_grid && inside(x, y) && inside(x + dx, y + dy) && more[0] % 45 == 0 && (0..360).contains(&more[0]) && shift([dx, dy], &WARDER_WALK).is_some();
        }
        on_grid && free(x, y) && match trap[0] {
            GUN => more[0] % 45 == 0 && (0..360).contains(&more[0]),
            FLAME | ELECTRO => ahead(more[0]).is_some(),
            HOUND => ahead(more[0]).is_some_and(|[dx, dy]| !free(x + dx * HALF, y + dy * HALF)),
            HOPBLOB => more[0].abs() == 1,
            RICOCHET => [45, 135, 225, 315].contains(&more[0]),
            RED_GUARD => shift([more[0], more[1]], &RED_WALK).is_some_and(|(steps, dx, dy)| (1..=steps).all(|n| free(x + n * dx, y + n * dy))),
            BLUE_GUARD => shift([more[0], more[1]], &BLUE_RADIUS).is_some_and(|(steps, dx, dy)| free(x + steps * dx, y + steps * dy)),
            _ => true,
        }
    }

    fn places(&self, kind: i32) -> impl Iterator<Item = [f64; 2]> {
        self.objects.iter().filter(move |thing| thing[0] == kind).map(|thing| [thing[1] as f64, thing[2] as f64])
    }
}
