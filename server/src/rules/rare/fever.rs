//! Gold Fever: for a few minutes there are expensive gems in other players' totems.
//!
//! Sticks, minutes and prices are from `docs/events.md`. Gems are known for levels 26 and 45, for the others they are recalculated from these
//! and the league. How often they come up is made up.

use crate::account::Stone;
use crate::clock::{DAY, HOUR};
use crate::luck;

pub const PART: f64 = 300.0; // it is turned on, extended and shortened by this much
pub const REST: f64 = HOUR / 2.0;
pub const START: i64 = 5;
pub const EXTEND: i64 = 7;
pub const CUT: i64 = 2;
/// The gift, also the stock limit.
pub const GIFT: i64 = 60;
pub const EVERY: f64 = DAY;
/// Sticks in the shop and the price.
pub const SOLD: (i64, i64) = (7, 50);

const RICH: f64 = 0.75; // in how many dungeons such gems lie
const WEIGHTS: [f64; 4] = [0.4, 0.3, 0.2, 0.1];
/// Bounds of the four gem kinds for a thief of this level.
const YOUNG: (f64, [f64; 5]) = (26.0, [4400.0, 11_600.0, 26_100.0, 46_400.0, 74_000.0]);
const OLD: (f64, [f64; 5]) = (45.0, [30_000.0, 40_000.0, 70_000.0, 110_000.0, 170_000.0]);
/// The most expensive gem is worth at least this share of the league goal: otherwise in the higher leagues the Fever would bring less than
/// ordinary raids.
const LEAGUE: f64 = 0.1;

/// Rating of gems of each kind, from and to. `worth` is the rating people play around in the thief's league.
pub fn bands(level: i64, worth: f64) -> [(i64, i64); 4] {
    let level = level as f64;
    let share = ((level - YOUNG.0) / (OLD.0 - YOUNG.0)).clamp(0.0, 1.0);
    let far = if level < YOUNG.0 { (level / YOUNG.0).powf(1.5) } else { (level / OLD.0).max(1.0).powf(0.7) };
    let edges = [0, 1, 2, 3, 4].map(|n| YOUNG.1[n] * (OLD.1[n] / YOUNG.1[n]).powf(share) * far);
    let scale = (LEAGUE * worth / edges[4]).max(1.0);
    let edge = |n: usize| (edges[n] * scale / 100.0).round() as i64 * 100;
    [0, 1, 2, 3].map(|n| (edge(n), edge(n + 1)))
}

/// Gems in the rival's totem. `None`: everything is as usual in this dungeon.
pub fn bait(bands: [(i64, i64); 4], sockets: i64) -> Option<Vec<Stone>> {
    luck::chance(RICH).then(|| (0..luck::between(1, sockets)).map(|socket| {
        let (least, most) = bands[luck::weighted(&WEIGHTS)];
        Stone { socket, value: luck::between(least, most), colour: luck::between(1, 5) }
    }).collect())
}
