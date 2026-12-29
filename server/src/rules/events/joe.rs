//! Joe's Game: a table of face-down cards. Each one opened costs health, and under it is a reward, a key, an enemy or a trap.
//!
//! The table's makeup, enemy strengths, prices and rewards were taken from videos (`docs/events.md`). The last level is not in them,
//! its numbers are made up.

use serde::{Deserialize, Serialize};

use super::{colour, grown};
use crate::luck;
use crate::rules::bazaar::Ware;
use crate::rules::totem::REWARD_POTIONS;

pub const LEVELS: i64 = 5;
pub const HEALTH: i64 = 100;
/// This much health it costs to open a card.
pub const TOUCH: i64 = 1;
/// Leave with the loot without a key, and revive other than the first time: the further, the more expensive.
pub const RANSOM: [i64; 5] = [15, 40, 70, 100, 150];
pub const REVIVE: [i64; 5] = [20, 30, 50, 100, 150];

/// Help: number, price in orbs and how many cards it affects.
pub const TORCH: i64 = 1;
pub const EYE: i64 = 2;
pub const SWORD: i64 = 3;
pub const HOUND: i64 = 4;
pub const SKILLS: [(i64, i64, usize); 4] = [(TORCH, 10, 3), (EYE, 15, 3), (SWORD, 15, 1), (HOUND, 10, 1)];

/// What is under a card.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    Ware(Ware),
    /// How much health beating it takes. While it is alive, the cards around can't be opened.
    Enemy(i64),
    Trap(i64),
    Heart(i64),
    /// The exit key: you can leave with the loot for free.
    Exit,
    /// The key to the next level.
    Key,
    Points(i64),
}

impl Face {
    pub fn is_useful(&self) -> bool {
        !matches!(self, Face::Enemy(_) | Face::Trap(_))
    }
}

/// Columns and rows of the table.
const FIELD: (i64, i64) = (6, 4);
const ENEMIES: [&[i64]; 5] = [&[3, 5, 9], &[3, 5, 10, 20], &[5, 16, 32], &[5, 12, 45], &[10, 25, 60]];
const TRAPS: [&[i64]; 5] = [&[5, 11, 18], &[5, 10, 25, 40], &[10, 16, 39, 63], &[15, 30, 59], &[20, 45, 80]];
const HEARTS: [&[i64]; 5] = [&[5, 12, 18], &[5, 11, 18, 26], &[11, 16, 40, 64], &[25, 50, 97], &[30, 60, 100]];
const MORE: f64 = 0.2; // there can also be a fifth enemy and a fourth heart

/// The deal of a level: position, frame rarity from one to three and what is under the card.
pub fn deal(level: i64, thief: i64) -> Vec<((i64, i64), i64, Face)> {
    let mut places: Vec<(i64, i64)> = (0..FIELD.1).flat_map(|y| (0..FIELD.0).map(move |x| (x, y))).collect();
    luck::shuffle(&mut places);
    let one = |of: &[&[i64]; 5]| of[level as usize - 1][luck::below(of[level as usize - 1].len())];
    let more = |count: usize| count + usize::from(luck::chance(MORE));
    let mut faces = vec![(1, Face::Exit)];
    if level < LEVELS {
        faces.push((1, Face::Key));
    }
    faces.extend((0..more(4)).map(|_| (1, Face::Enemy(one(&ENEMIES)))));
    faces.extend((0..3).map(|_| (1, Face::Trap(one(&TRAPS)))));
    faces.extend((0..more(3)).map(|_| (1, Face::Heart(one(&HEARTS)))));
    let wares = places.len() - faces.len();
    faces.extend((0..wares).map(|n| match n {
        0..=1 => (3, prize(3, level, thief)),
        2..=5 => (2, prize(2, level, thief)),
        _ => (1, prize(1, level, thief)),
    }));
    places.into_iter().zip(faces).map(|(place, (rank, face))| (place, rank, face)).collect()
}

/// Coins by game level and rarity: they don't depend on thief level.
const COINS: [[i64; 3]; 5] = [[20, 45, 70], [20, 70, 115], [30, 80, 130], [60, 100, 160], [70, 130, 200]];

/// The reward under a card. Gold, gems and the rest were taken from a level eight thief.
fn prize(rank: usize, level: i64, thief: i64) -> Face {
    let step = level as usize - 1;
    let some = |by_level: [f64; 5], by_rank: [f64; 3]| by_level[step] * by_rank[rank - 1] * luck::uniform(0.8, 1.2);
    let few = |by_level, by_rank| (some(by_level, by_rank).round() as i64).max(1);
    let round = |count: f64| (count / 100.0).round() * 100.0;
    Face::Ware(match luck::weighted(&[4.0, 2.0, 1.5, 1.5, 1.0, 1.0, 1.0, 1.0, 0.5]) {
        0 => return Face::Points((COINS[step][rank - 1] as f64 * luck::uniform(0.9, 1.15) / 10.0).round() as i64 * 10),
        1 => Ware::Gold(grown(round(some([2300.0, 3300.0, 4800.0, 6000.0, 8000.0], [1.0, 1.7, 2.4])), thief)),
        2 => Ware::Gem { value: grown(round(some([500.0, 800.0, 1000.0, 1600.0, 2200.0], [1.0, 2.0, 3.5])), thief), colour: colour() },
        3 => Ware::Tears(few([2.0, 3.0, 5.0, 5.0, 8.0], [1.0, 2.0, 3.0])),
        4 => Ware::Emeralds(few([1.0, 2.0, 3.0, 5.0, 7.0], [1.0, 1.6, 3.5])),
        5 => Ware::Orbs(few([1.0, 1.0, 1.5, 2.0, 3.0], [1.0, 2.0, 3.0])),
        6 => Ware::Picks(few([2.0, 3.0, 4.0, 5.0, 6.0], [1.0, 2.0, 3.0])),
        7 => Ware::Potion(REWARD_POTIONS[luck::below(REWARD_POTIONS.len())].into(), rank.div_ceil(2) as i64),
        _ => Ware::Artifact(rank as i64, 1),
    })
}
