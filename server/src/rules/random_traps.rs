//! The "Random traps" set: three traps come up, as on a one-armed bandit. The liked ones are held, the rest are spun again for orbs,
//! and then you place them yourself.

use sim::{Dungeon, HOPBLOB, SPIDER, TRAPS_IN_HOUSE};

use super::rules;
use crate::luck;

/// Set number. The first and second are ready-made, and the game shows sets in number order.
pub const SET: i64 = 3;
/// Orbs per spin: nothing held, one trap held, two. The numbers and the set price are from videos (`docs/numbers.md`).
pub const PRICES: [i64; TRAPS_IN_HOUSE] = [20, 75, 135];
/// The set itself, emeralds.
pub const OPENING: i64 = 1;
/// How many traps of this kind can come up: the game doesn't allow three identical ones, and there is only one spider.
pub fn most(kind: i64) -> usize {
    if kind == i64::from(SPIDER) { 1 } else { 2 }
}

/// What is missing for a full set in this dungeon.
pub fn roll(held: &[i64], home: &Dungeon) -> Vec<i64> {
    let fits = |kind: i64| kind != i64::from(HOPBLOB) || home.suits_hopblob();
    let mut all = held.to_vec();
    while all.len() < TRAPS_IN_HOUSE {
        let kinds: Vec<i64> = rules().traps.iter().map(|trap| trap.kind).filter(|kind| fits(*kind) && all.iter().filter(|one| *one == kind).count() < most(*kind)).collect();
        all.push(*luck::pick(&kinds).expect("there are more kinds than places"));
    }
    all.split_off(held.len())
}
