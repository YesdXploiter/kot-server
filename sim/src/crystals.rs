//! Where to put crystals: on the recorded way, so that one who presses slightly earlier or later collects them too.
//! The way is taken only up to the chest: if the thief passes right next to it, in the game he will most likely touch it already there.

use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::physics::{CRYSTAL_REACH, Point, gap, near};
use crate::player::gauss;
use crate::replay::{Stage, presses};
use crate::{CRYSTAL, DOOR, Dungeon, SAW, TOTEM};

/// This many crystals lie in another player's dungeon.
pub const CRYSTALS: usize = 3;
/// Hand errors in steps with which we check the way, and how many times with each.
const SLIPS: [f64; 3] = [4.0, 3.0, 1.5];
const TIMES: usize = 25;
/// A crystal must be collected by no less than this share of those who reached the chest.
const SURE: f64 = 0.9;
/// The thief must touch the crystal with a margin of this many map units.
const SPARE: f64 = 2.0;
/// Closer than this to the chest the raid might already be over.
const NEAR_CHEST: f64 = 80.0;
/// Further than this from the way a ready crystal lies off to the side.
const ASIDE: f64 = 12.0;
/// How far apart the crystals are: first we try spaciously.
const APART: [f64; 4] = [120.0, 95.0, 75.0, 55.0];

/// Crystals for a dungeon with a ready way. None if that many do not fit.
pub fn scatter(dungeon: &Dungeon, count: usize) -> Option<Vec<Vec<i32>>> {
    if count == 0 {
        return Some(Vec::new());
    }
    let (stage, way) = (Stage::new(dungeon), presses(&dungeon.way));
    let path = before_chest(dungeon, stage.walk(&way)?);
    let mut luck = StdRng::seed_from_u64(0);
    let mut walks = Vec::new();
    for slip in SLIPS.iter().flat_map(|slip| [slip; TIMES]) {
        let mut way: Vec<i32> = way.iter().map(|press| (press + (slip * gauss(&mut luck)).round() as i32).max(0)).collect();
        way.sort_unstable();
        way.dedup();
        walks.extend(stage.walk(&way).map(|walk| before_chest(dungeon, walk)));
    }
    let far = |at: Point, kind: i32, reach: f64| dungeon.places(kind).all(|place| gap(at, place) > reach);
    let taken = |at: Point| walks.iter().filter(|walk| walk.iter().any(|point| near(*point, at, CRYSTAL_REACH - SPARE))).count();
    let spots: Vec<(f64, f64, Point)> = path
        .iter()
        .enumerate()
        .step_by(3)
        .map(|(tick, at)| (tick as f64 / path.len() as f64, at.map(f64::round)))
        .filter(|(_, at)| far(*at, DOOR, 75.0) && far(*at, SAW, 60.0))
        .map(|(part, at)| (part, taken(at) as f64 / walks.len().max(1) as f64, at))
        .filter(|(_, sure, _)| *sure >= SURE)
        .collect();
    let choose = |apart: f64| {
        let mut out: Vec<(f64, Point)> = Vec::new();
        for n in 1..=count {
            // evenly along the way, but reliability matters more
            let want = n as f64 / (count + 1) as f64;
            let price = |(part, sure, _): &(f64, f64, Point)| sure * 2.0 - (part - want).abs() * 1.5;
            let free = spots.iter().filter(|spot| out.iter().all(|other| gap(spot.2, other.1) >= apart));
            let best = free.max_by(|a, b| price(a).total_cmp(&price(b)))?;
            out.push((best.0, best.2));
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        Some(out.into_iter().map(|(_, [x, y])| vec![CRYSTAL, x as i32, y as i32]).collect())
    };
    APART.into_iter().find_map(choose)
}

/// Whether the recorded way leads to the chest and all crystals lie right on it, before the first approach to the chest.
pub fn on_way(dungeon: &Dungeon) -> bool {
    let Some(path) = Stage::new(dungeon).walk(&presses(&dungeon.way)) else { return false };
    let path = before_chest(dungeon, path);
    dungeon.places(CRYSTAL).all(|crystal| path.iter().any(|point| near(*point, crystal, ASIDE)))
}

fn before_chest(dungeon: &Dungeon, mut path: Vec<Point>) -> Vec<Point> {
    let close = |point: &Point| dungeon.places(TOTEM).any(|chest| near(*point, chest, NEAR_CHEST));
    path.truncate(path.iter().position(close).unwrap_or(path.len()));
    path
}
