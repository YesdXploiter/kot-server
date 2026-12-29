//! Daily wheel of fortune: one free attempt a day, two more for orbs.
//!
//! The level, the free attempt and buying with orbs are from the game itself. Prizes, chances, prices and the number of attempts are made up.

use super::bazaar::Ware;
use super::{daily, totem};
use crate::clock::DAY;
use crate::luck;

/// The level the wheel unlocks at.
pub const LEVEL: i64 = 10;
pub const EVERY: f64 = DAY;
/// Price of each attempt of the day, orbs.
pub const PRICES: [i64; 3] = [0, 10, 20];

pub struct Sector {
    /// Chance in percent, also the width of the sector.
    pub chance: i64,
    pub prize: Ware,
}

/// The wheel, going round. The chances sum to exactly a hundred: otherwise the game draws it empty.
pub fn wheel(level: i64) -> [Sector; 10] {
    let grown = |full: i64, step: i64| (full as f64 * daily::grown(level) / step as f64).ceil() as i64 * step;
    let sector = |chance, prize| Sector { chance, prize };
    [
        sector(16, Ware::Gold(grown(20_000, 1000))), sector(12, Ware::Picks(5)), sector(12, Ware::Tears(grown(20, 5))), sector(10, Ware::Orbs(5)),
        sector(12, Ware::Gold(grown(40_000, 1000))), sector(10, Ware::Potion(totem::GOLD_POTION.into(), 1)), sector(12, Ware::Emeralds(grown(15, 5))),
        sector(8, Ware::Picks(15)), sector(5, Ware::Gold(grown(100_000, 1000))), sector(3, Ware::Orbs(30)),
    ]
}

/// Which sector comes up.
pub fn spin(wheel: &[Sector]) -> usize {
    luck::weighted(&wheel.iter().map(|sector| sector.chance as f64).collect::<Vec<_>>())
}
