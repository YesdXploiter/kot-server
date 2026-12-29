//! Mystic Realm: a minute on a big map to collect as many samples as possible without getting caught by the boss.
//!
//! Time, samples, flasks, prices and rewards are from `docs/events.md`. Maps are made in advance (`content/maps.json`), how many samples lie
//! there and how hard traps hit is made up.

use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::{IndexedRandom, SliceRandom};
use serde::Deserialize;

use crate::luck;
use crate::rules::bazaar::Ware;
use crate::rules::rules;
use crate::rules::totem::REWARD_POTIONS;

pub const HEALTH: i64 = 150;
pub const TIME: i64 = 60_000; // ms
/// Level of the traps and the boss, and for how many ms a trap goes out after a hit.
pub const TRAPS: i64 = 8;
pub const BOSS: i64 = 15;
pub const CALM: i64 = 10_000;
/// Boss bird: size, strength and speed, as for an ordinary Seeker Bird. Without them it doesn't move.
pub const BIRD: (f64, f64, f64) = (21.34, 1000.0, 1.8);
pub const REVIVE: [i64; 4] = [15, 25, 40, 65];
/// Sample kinds: blue, pink, yellow. Points each, how many lie on the map, and how many are needed for the first flask and for each next one
/// on top of the previous.
pub const KINDS: usize = 3;
pub const POINTS: [i64; KINDS] = [1, 3, 25];
const LIE: [usize; KINDS] = [24, 10, 7];
const FLASKS: [(i64, i64); KINDS] = [(10, 3), (7, 2), (7, 1)];

/// A map from `content/maps.json`.
#[derive(Deserialize)]
pub struct Map {
    pub room: Vec<String>,
    pub start: [i64; 2],
    pub traps: Vec<Vec<i32>>,
    pub boss: Vec<i32>,
    /// Where samples can lie, from near places to far ones.
    pub spots: Vec<[i64; 2]>,
}

/// The event's map and the samples on it: place and kind from one. They are the same for the whole event.
pub fn map(starts: f64) -> (&'static Map, Vec<([i64; 2], i64)>) {
    let luck = &mut StdRng::seed_from_u64(starts as u64);
    let map = rules().maps.realms.choose(luck).expect("there are maps");
    let far = map.spots.len() / 2;
    let (mut near, mut hard) = (map.spots[..far].to_vec(), map.spots[far..].to_vec());
    near.shuffle(luck);
    hard.shuffle(luck);
    // yellow and pink go in the far half, blue wherever there is room left
    let mut kinds = [3, 2].into_iter().flat_map(|kind| std::iter::repeat_n(kind, LIE[kind as usize - 1])).chain(std::iter::repeat_n(1, LIE[0]));
    (map, hard.into_iter().chain(near).map_while(|spot| Some((spot, kinds.next()?))).collect())
}

/// How many samples in the flask with this ordinal number, from zero.
pub fn flask(kind: usize, number: i64) -> i64 {
    FLASKS[kind].0 + FLASKS[kind].1 * number
}

/// Rewards of a full flask: how many items and what they are picked from.
pub fn prizes(kind: usize, number: i64, thief: i64) -> Vec<Ware> {
    let any = |counts: &[i64]| *luck::pick(counts).expect("there are rewards");
    let count = |most: usize, step: i64| (1 + (thief / step) as usize + luck::below(2)).min(most);
    let mut wares: Vec<Ware> = match kind {
        0 => {
            let mut wares: Vec<Ware> = REWARD_POTIONS.iter().map(|name| Ware::Potion((*name).into(), 1)).collect();
            wares.extend([Ware::Artifact(1, 1), Ware::Gold(1100.max(105 * thief))]);
            luck::shuffle(&mut wares);
            wares.truncate(count(6, 8));
            wares
        }
        1 => {
            let mut wares = vec![Ware::Picks(any(&[5, 10])), Ware::Artifact(luck::between(2, 4), 1), Ware::Tears(any(&[12, 15, 20])), Ware::Emeralds(any(&[7, 10, 15])), Ware::Suns(any(&[25, 50]))];
            luck::shuffle(&mut wares);
            wares.truncate(count(3, 25));
            wares
        }
        _ => vec![Ware::Gem { value: 50_000 + 20_000 * number, colour: 4 }],
    };
    if kind == 2 && luck::chance(0.5) {
        wares.push([Ware::Gold(25_000), Ware::Tears(250), Ware::Artifact(4, 1), Ware::Emeralds(250), Ware::Suns(any(&[750, 1200]))][luck::below(5)].clone());
    }
    wares
}
