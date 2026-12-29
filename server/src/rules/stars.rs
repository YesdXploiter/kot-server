//! Star Master: a wheel of fortune for raid stars.
//!
//! The five stars, the duration, the sectors and their amounts are from 2026 videos (`docs/numbers.md`), which show the wheels of levels six,
//! ten and forty-five. The chances and everything between these levels are made up.

use super::bazaar::Ware;
use super::totem::{self, REWARD_POTIONS};
use crate::clock::DAY;
use crate::luck;

/// This many stars are the cost of one spin, and no more can be saved up.
pub const NEEDED: i64 = 5;
/// How long collected stars wait.
pub const WAIT: f64 = DAY;
/// The window was opened at the very end: there is still this long to think.
pub const GRACE: f64 = 300.0;
/// How often a sector of each rarity comes up: common, rare and the rarest.
const CHANCES: [f64; 3] = [6.0, 3.0, 1.0];
/// Rare sectors: in "Costume Master!" they hold outfits.
pub const RARE: i64 = 2;
pub const BEST: i64 = 3;
/// From this level the wheel has emeralds, tears, potions and artifacts instead of repeats.
const RICH: i64 = 20;

/// The ten sectors of the wheel going round: rarity and prize.
pub fn wheel(level: i64) -> [(i64, Ware); 10] {
    // Between levels ten and forty-five the amounts grow evenly
    let grown = |young: i64, old: i64| young + (old - young) * (level.clamp(10, 45) - 10) / 35;
    let gold = Ware::Gold(grown(18, 45) * 1000);
    let picks = Ware::Picks(grown(10, 30));
    let much = Ware::Gold(grown(18, 45) * 5 / 3 * 1000);
    let best = Ware::Orbs(grown(15, 20));
    if level < RICH {
        return [(3, best), (1, gold.clone()), (2, much.clone()), (1, picks.clone()), (1, Ware::Orbs(3)), (2, much), (1, gold), (1, picks), (2, Ware::Orbs(6)), (1, Ware::Orbs(3))];
    }
    [
        (3, best), (1, gold), (2, much), (1, picks), (1, Ware::Emeralds(grown(10, 24))), (2, Ware::Picks(2 * grown(10, 30))), (1, Ware::Tears(grown(10, 24))),
        (1, Ware::Potion(REWARD_POTIONS[level as usize % REWARD_POTIONS.len()].into(), 2)), (2, Ware::Potion(totem::GANG_POTION.into(), 4)), (1, Ware::Artifact(2, 1)),
    ]
}

/// Which sector comes up.
pub fn spin(wheel: &[(i64, Ware)]) -> usize {
    luck::weighted(&wheel.iter().map(|(rank, _)| CHANCES[*rank as usize - 1]).collect::<Vec<_>>())
}
