//! The totem's secret slot: a second gem for the same ritual, but paid with Suns.
//!
//! The gem is half the ritual one. Each attempt may give it in full at once, while a failure secures another twentieth and makes the next
//! attempt more expensive. These numbers are taken from videos (`docs/numbers.md`), where the chance of the first attempt is about ten
//! percent. How it grows and how much it costs to open the slot is made up.

use super::totem::Totem;
use crate::luck;

/// A ritual this long opens the slot, minutes.
const RITUAL: i64 = 12 * 60;
/// Opening the slot, orbs. Once is enough for all totems.
pub const OPENING: i64 = 100;
/// What percent of the gem a failure secures.
const SHARE: i64 = 5;
/// After this many failures the gem is full even without luck. Luck and a Supersun finish it at once.
pub const STEPS: i64 = 100 / SHARE;
/// Rating per Sun, and by what percent each failure raises the price.
const VALUE_PER_SUN: i64 = 500;
const DEARER: i64 = 4;
const CHANCE: f64 = 0.10;
const LUCKIER: f64 = 0.05;
pub const SUNS_MOST: i64 = 200_000;
/// The game has no limit on Supersuns, but numbers in the protocol are 32-bit.
pub const SUPER_MOST: i64 = 1_000_000;

pub fn has_slot(totem: &Totem) -> bool {
    totem.minutes >= RITUAL
}

/// The slot's gem when the ritual will yield a gem with rating `ritual`.
pub fn best(ritual: i64) -> i64 {
    ritual / 2
}

/// The rating secured after `step` failures if the full gem is `value`.
pub fn assured(value: i64, step: i64) -> i64 {
    value * SHARE * step.clamp(0, STEPS) / 100
}

/// The step one more attempt will bring it to.
pub fn attempt(step: i64) -> i64 {
    if luck::chance(CHANCE + LUCKIER * step as f64) { STEPS } else { step + 1 }
}

/// The word the game uses for the chance: 2 low, 3 medium, 4 high, 5 very high, 6 guaranteed. The first two thresholds are from videos.
pub fn word(step: i64) -> i64 {
    match step {
        ..=0 => 2,
        1..=6 => 3,
        7..=13 => 4,
        STEPS.. => 6,
        _ => 5,
    }
}

/// Suns for an attempt to grow a gem with rating `value`.
pub fn price(value: i64, step: i64) -> i64 {
    (value * (100 + DEARER * step) / (100 * VALUE_PER_SUN)).max(1)
}
