//! Placing traps in a home.
//!
//! First a crowd of thieves of different skill goes through the empty home. We put each trap next to someone's way so that a noticeable share
//! of the thieves die on it and at least someone gets through: his way becomes the owner's way.

use std::time::{Duration, Instant};

use rand::rngs::StdRng;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::crowd::{ARRIVES, Crowd, Routes, last, pass};
use crate::crystals::{on_way, scatter};
use crate::danger::LEARNERS;
use crate::physics::{CELL, Point, gap};
use crate::rating::rate;
use crate::replay::{End, Stage, pauses, presses};
use crate::{
    AIMING_GUN, BIRD, BLUE_GUARD, CRYSTAL, DOOR, Dungeon, ELECTRO, FLAME, GUN, HOPBLOB, HOUND, PARTS, RED_GUARD, RED_WALK, RICOCHET, ROASTER, SPIDER, SWITCH, TOTEM, WARDER, ahead,
};

/// The room in cells. Traps stand on the editor's grid, in half cells.
const WIDE: i32 = 7;
const HIGH: i32 = 4;
const SIZE: i32 = CELL as i32;
const HALF: i32 = SIZE / 2;
/// This many traps in every home, for players and bots.
pub const TRAPS_IN_HOUSE: usize = 3;
/// We try this many spots for each trap.
const SPOTS: usize = 30;
/// How much more difficulty than asked a trap may add: otherwise even a master cannot get through them together.
const EXTRA: f64 = 1.2;
/// This many times we move the trap that turned out superfluous.
const ROUNDS: usize = 12;
/// Other traps in a ready home: how many times we place them anew and how many spots we try for each so that the owner's way survives.
const AGAIN: usize = 5;
const CORNERS: usize = 100;
/// The same when the way changes, and how many thieves look for a new one.
const DETOURS: usize = 3;
const FEW: u64 = 25;
/// We pick the best of this many layouts, but take no longer than this.
const TRIES: usize = 12;
const LONG: Duration = Duration::from_millis(700);

type Trap = Vec<i32>;

/// A dungeon with its difficulty: 0 - anyone gets through, 10 - as hard as it gets.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Graded {
    #[serde(flatten)]
    pub dungeon: Dungeon,
    pub difficulty: f64,
}

impl Crowd {
    /// The layout where the most harmless trap blocks the most known ways.
    pub fn best(&self, all: impl Iterator<Item = Dungeon>) -> Option<Dungeon> {
        all.max_by_key(|dungeon| self.blocks(dungeon).first().map_or(0, |(ways, _)| *ways))
    }

    /// Places these traps so that each one is needed at least this much. None if it did not work out: try another seed.
    /// Thieves who find a way around are remembered for next time.
    pub fn arrange(&mut self, kinds: &[i32], worth: f64, seed: u64) -> Option<Dungeon> {
        let (place, mut luck) = (Place::of(&self.bare)?, StdRng::seed_from_u64(seed));
        let mut kinds = kinds.to_vec();
        kinds.shuffle(&mut luck);
        kinds.sort_by_key(|kind| tricky(*kind)); // we take from the end: few get past the tricky ones, those need all the thieves
        let mut traps: Vec<Trap> = Vec::new();
        for _ in 0..ROUNDS {
            let mut routes = self.routes(&place.with(&traps), &[])?;
            while let Some(kind) = kinds.pop() {
                let Some((trap, now)) = self.spot(&place, &traps, &routes, kind, worth, &mut luck) else {
                    kinds.push(kind);
                    break;
                };
                traps.push(trap);
                routes = now;
            }
            let dungeon = place.with(&traps);
            let idle = |crowd: &Crowd, routes: &Routes| crowd.compare(&dungeon, routes, &[]).iter().position(|trap| trap.worth < worth);
            let mut moved = if kinds.is_empty() { idle(self, &routes) } else { Some(luck.random_range(0..traps.len().max(1))) };
            if moved.is_none() {
                self.learn(pass(&dungeon, LEARNERS));
                routes = self.routes(&dungeon, &routes.ways)?;
                moved = idle(self, &routes);
            }
            let Some(moved) = moved else { return Some(Dungeon { way: pauses(&routes.ways[0]), ..dungeon }) };
            // we look for another spot for the superfluous one or the one that keeps the next one from being placed
            kinds.insert(0, traps.get(moved)?[0]);
            traps.remove(moved);
        }
        None
    }

    /// Closes a way that is too easy: puts a trap of this kind on it instead of the given one. None if the chest is out of reach after that.
    pub fn block(&self, dungeon: &Dungeon, way: &[i32], (moved, kind): (usize, i32), seed: u64) -> Option<Dungeon> {
        let (place, mut luck, way) = (Place::of(dungeon)?, StdRng::seed_from_u64(seed), presses(way));
        let path = Stage::new(dungeon).walk(&way)?;
        let traps: Vec<Trap> = dungeon.traps().filter(|n| *n != moved).map(|n| dungeon.objects[n].clone()).collect();
        (0..SPOTS).find_map(|_| {
            let mut traps = traps.clone();
            let trap = place.trap(kind, &path, &mut luck).filter(|trap| place.fits(&traps, trap))?;
            traps.push(trap);
            let dungeon = place.with(&traps);
            if Stage::new(&dungeon).wins(&way, last(&way) + ARRIVES) {
                return None;
            }
            let routes = self.routes(&dungeon, &[])?;
            Some(Dungeon { way: pauses(&routes.ways[0]), ..dungeon })
        })
    }

    /// A spot for one more trap: it blocks the easiest route, and the way around is harder by as much as asked, but not too much.
    fn spot(&self, place: &Place, traps: &[Trap], routes: &Routes, kind: i32, worth: f64, luck: &mut StdRng) -> Option<(Trap, Routes)> {
        let easiest = &routes.ways[0];
        let path = Stage::new(&place.with(traps)).walk(easiest)?;
        let mut tried: Vec<Trap> = Vec::new();
        for _ in 0..SPOTS {
            let Some(trap) = place.trap(kind, &path, luck).filter(|trap| place.fits(traps, trap) && !tried.contains(trap)) else { continue };
            let dungeon = place.with(traps.iter().chain([&trap]));
            tried.push(trap.clone());
            if Stage::new(&dungeon).replay(easiest).end != End::Won
                && let Some(now) = self.routes(&dungeon, &routes.ways)
                && (worth..=worth + EXTRA).contains(&(now.hardship - routes.hardship))
            {
                return Some((trap, now));
            }
        }
        None
    }
}

/// Puts other traps into a home: at random, but so that its recorded way stays intact, or, if that is impossible, so that another one is found.
/// None if it did not work out. This happens in the middle of the game, so we don't search for long.
pub fn furnish(home: &Dungeon, kinds: &[i32], seed: u64) -> Option<Dungeon> {
    furnish_near(home, kinds, seed).or_else(|| {
        let crowd = Crowd::of(home, FEW)?;
        put(home, kinds, seed, DETOURS, Some(&crowd))
    })
}

/// The same, but only if the owner's way survives: that is much faster.
pub fn furnish_near(home: &Dungeon, kinds: &[i32], seed: u64) -> Option<Dungeon> {
    put(home, kinds, seed, AGAIN, None)
}

/// Several tries to place the traps. The `crowd` thieves look for a new way when a trap is in the way everywhere.
fn put(home: &Dungeon, kinds: &[i32], seed: u64, tries: usize, crowd: Option<&Crowd>) -> Option<Dungeon> {
    let (place, mut luck, own) = (Place::of(home)?, StdRng::seed_from_u64(seed), presses(&home.way));
    let attempt = |_| {
        let (mut way, mut kinds, mut traps) = (own.clone(), kinds.to_vec(), Vec::<Trap>::new());
        kinds.shuffle(&mut luck);
        for kind in kinds {
            let mut anywhere = || (0..SPOTS).find_map(|_| place.trap(kind, &[], &mut luck).filter(|trap| place.fits(&traps, trap)));
            let with = |trap: &Trap| place.with(traps.iter().chain([trap]));
            let spared = (0..CORNERS).filter_map(|_| anywhere()).find(|trap| Stage::new(&with(trap)).wins(&way, last(&way) + ARRIVES));
            let detour = || {
                let trap = anywhere()?;
                let route = crowd?.routes(&with(&trap), std::slice::from_ref(&way))?.ways.swap_remove(0);
                Some((trap, route))
            };
            let trap = match spared {
                Some(trap) => trap,
                None => {
                    let (trap, route) = std::iter::repeat_with(detour).take(DETOURS).flatten().next()?;
                    way = route;
                    trap
                }
            };
            traps.push(trap);
        }
        Some(Dungeon { way: pauses(&way), ..place.with(&traps) })
    };
    (0..tries).find_map(attempt)
}

/// The same, but out of several layouts takes the one where every trap hinders the thieves. This takes about a second.
pub fn furnish_well(home: &Dungeon, kinds: &[i32], seed: u64) -> Option<Dungeon> {
    let (begin, crowd) = (Instant::now(), Crowd::of(home, FEW)?);
    let again = |tries: &usize| *tries == 0 || begin.elapsed() < LONG;
    crowd.best((0..TRIES).take_while(again).filter_map(|n| furnish(home, kinds, seed.wrapping_add(n as u64))))
}

/// Finds the way again and moves the crystals onto it, leaving the traps alone. None if it did not work out.
pub fn retrace(dungeon: &Dungeon) -> Option<Dungeon> {
    let mut dungeon = Dungeon { way: rate(dungeon)?.way, ..dungeon.clone() };
    let crystals = dungeon.places(CRYSTAL).count();
    dungeon.objects.retain(|thing| thing[0] != CRYSTAL);
    dungeon.objects.extend(scatter(&dungeon, crystals)?);
    on_way(&dungeon).then_some(dungeon)
}

// --- room ------

/// A room with a door and a chest, without traps yet.
struct Place {
    bare: Dungeon,
    door: Point,
    /// Grid spots where something can be placed.
    free: Vec<(i32, i32)>,
}

/// They reach the thief anywhere in the room.
const ROAMING: [i32; 4] = [BIRD, AIMING_GUN, RICOCHET, HOPBLOB];

/// Follows the thief or reaches him everywhere: two of those in one home are almost impossible to get past.
pub fn tricky(kind: i32) -> bool {
    ROAMING.contains(&kind) || [SPIDER, ROASTER, HOUND].contains(&kind)
}

fn empty(room: &[String], x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < WIDE * SIZE && y < HIGH * SIZE && room[(y / SIZE) as usize].as_bytes()[(x / SIZE) as usize] != b'#'
}

impl Place {
    /// The same home without traps and crystals.
    fn of(home: &Dungeon) -> Option<Place> {
        let mut bare = Dungeon { way: Vec::new(), ..home.clone() };
        bare.objects.retain(|thing| [DOOR, TOTEM].contains(&thing[0]) || PARTS.contains(&thing[0]));
        let door = bare.places(DOOR).next()?;
        let spots = (0..2 * WIDE).flat_map(|x| (0..2 * HIGH).map(move |y| (HALF * x + 32, HALF * y + 32)));
        let free = spots.filter(|(x, y)| empty(&bare.room, *x, *y)).collect();
        Some(Place { bare, door, free })
    }

    fn with<'a>(&self, traps: impl IntoIterator<Item = &'a Trap>) -> Dungeon {
        let mut dungeon = self.bare.clone();
        dungeon.objects.extend(traps.into_iter().cloned());
        dungeon
    }

    /// Whoever shoots one way through this point, or if there is no point, at least across two half-cells. Cannons stand with their back to a wall.
    fn guns(&self, kind: i32, target: Option<Point>) -> Vec<Trap> {
        let reach = if kind == FLAME { 224.0 } else { f64::MAX };
        let room = &self.bare.room;
        let mut out = Vec::new();
        for (x, y) in &self.free {
            for (turn, dx, dy) in [(0, -1, 0), (90, 0, -1), (180, 1, 0), (270, 0, 1)] {
                let [px, py] = target.map_or([f64::from(HALF * 2 * dx), f64::from(HALF * 2 * dy)], |[px, py]| [px - f64::from(*x), py - f64::from(*y)]);
                let (far, aside) = (px * f64::from(dx) + py * f64::from(dy), (px * f64::from(dy) - py * f64::from(dx)).abs());
                let clear = |step| empty(room, x + HALF * dx * step, y + HALF * dy * step);
                if (kind != GUN || !clear(-1)) && (f64::from(HALF)..reach).contains(&far) && aside < 20.0 && (1..=(far / f64::from(HALF)).ceil() as i32).all(clear) {
                    out.push(vec![kind, *x, *y, turn]);
                }
            }
        }
        out
    }

    /// Where the game allows and not on top of each other, and those that reach across the whole room also farther from the door.
    fn fits(&self, traps: &[Trap], trap: &Trap) -> bool {
        let at = |trap: &Trap| [trap[1] as f64, trap[2] as f64];
        empty(&self.bare.room, trap[1], trap[2])
            && !self.bare.crowded(trap)
            && (!ROAMING.contains(&trap[0]) || gap(at(trap), self.door) > 200.0)
            && self.bare.objects.iter().filter(|thing| thing[0] == SWITCH).chain(traps).all(|other| gap(at(trap), at(other)) > 60.0)
    }

    /// A trap on the editor's grid: usually near the thief's way, otherwise wherever it happens.
    fn trap(&self, kind: i32, path: &[Point], luck: &mut StdRng) -> Option<Trap> {
        let room = &self.bare.room;
        let close = if luck.random_bool(0.8) { path.choose(luck).copied() } else { None };
        if [GUN, FLAME, ELECTRO].contains(&kind) {
            return self.guns(kind, close).choose(luck).cloned();
        }
        // the spider holds the thief from afar, and the Lil' Scorcher does not care where it stands
        let beside = |spot: &&(i32, i32)| {
            [SPIDER, ROASTER].contains(&kind) || close.is_none_or(|point| (27.0..75.0).contains(&gap(point, [spot.0 as f64, spot.1 as f64])))
        };
        let spots: Vec<&(i32, i32)> = self.free.iter().filter(beside).collect();
        let (x, y) = **spots.choose(luck)?;
        let (dx, dy) = *[(1, 0), (-1, 0), (0, 1), (0, -1)].choose(luck)?;
        match kind {
            RICOCHET => Some(vec![kind, x, y, *[45, 135, 225, 315].choose(luck)?]),
            // hops along the floor
            HOPBLOB => (!empty(room, x, y + HALF)).then(|| vec![kind, x, y, dx + dy]),
            HOUND => {
                let turn = *[0, 90, 180, 270].choose(luck)?;
                let [dx, dy] = ahead(turn)?;
                let good = |far: i32| empty(room, x + HALF * dy * far, y + HALF * dx * far) && !empty(room, x + HALF * (dy * far + dx), y + HALF * (dx * far + dy));
                let run = [-1, 1].map(|way| (1..).take_while(|far| good(way * far)).count()).iter().sum::<usize>();
                (good(0) && run >= 2).then(|| vec![kind, x, y, turn])
            }
            WARDER => {
                // travels in a straight line inside the map, shoots sideways
                let inside = |far: &i32| (0..WIDE * SIZE).contains(&(x + HALF * dx * far)) && (0..HIGH * SIZE).contains(&(y + HALF * dy * far));
                let length = (1..=6).take_while(inside).count() as i32;
                let turn = *if dx == 0 { [0, 180] } else { [90, 270] }.choose(luck)?;
                (length >= 2).then(|| luck.random_range(2..=length)).map(|steps| vec![kind, x, y, turn, HALF * dx * steps, HALF * dy * steps])
            }
            RED_GUARD => {
                // walks in a straight line, no walls in the way
                let (least, most) = (RED_WALK.start() / HALF, RED_WALK.end() / HALF);
                let length = (1..=most).take_while(|far| empty(room, x + HALF * dx * far, y + HALF * dy * far)).count() as i32;
                let steps = if length < least { return None } else { luck.random_range(least..=length) };
                Some(vec![kind, x, y, HALF * dx * steps, HALF * dy * steps])
            }
            BLUE_GUARD => {
                // walls do not stop it, but a circle entirely in empty space is easier to see: we try that kind more often
                let sides = [-78, -55, 0, 55, 78];
                let mut round = sides.iter().flat_map(|a| sides.map(|b| (*a, b))).filter(|(a, b)| a * a + b * b < 80 * 80);
                let clear = |a, b| empty(room, x + HALF * dx + a, y + HALF * dy + b);
                (if luck.random_bool(0.2) { clear(0, 0) } else { round.all(|(a, b)| clear(a, b)) }).then(|| vec![kind, x, y, HALF * dx, HALF * dy])
            }
            _ => Some(vec![kind, x, y]),
        }
    }
}
