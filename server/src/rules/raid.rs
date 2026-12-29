//! Raid: stars, loot share, chances.

use super::totem;
use crate::luck;

/// Share of remaining health up to which this many stars are given.
pub const STAR_LIMITS: [f64; 3] = [0.27, 0.69, 1.0];
pub const STAR_XP: i64 = 4; // XP for each star (wiki)
pub const HEARTS: i64 = 40; // it is known this many deaths ahead whether health will come back
/// After this many deaths in a raid the game itself disarms the trap that killed most often. Share of all traps: at a quarter it is
/// one trap out of two to five.
pub const DEATHS_TO_DISARM: i64 = 7;
pub const DISARMED: f64 = 0.25;
/// Fewer stars, less gold and chance at a gem (wiki).
pub const STAR_SHARE: [f64; 3] = [0.1, 0.5, 1.0];
pub const CHANCE_LEAST: f64 = 0.05;
pub const CHANCE_MOST: f64 = 0.95; // losing is always possible
pub const STEAL_CHANCE: f64 = 0.5; // at three stars without protection

pub const LESSON: i64 = 15; // tutorial part with the first raid
pub const LESSON_ATTEMPT: i64 = 2; // the lock in it opens on the second attempt
pub const LESSON_WIN_SPIN: i64 = 2; // and the gem drops on the second spin
pub const THEFT_LESSON: i64 = 23; // the part with the theft: before it other thieves don't come

/// What can be in a false keyhole: a potion, 1 or 3 orbs (wiki). Chances are made up: 5-7 potions per day of diligent play.
pub const FIND_POTION: f64 = 0.05;
pub const FIND_ORBS: [(i64, f64); 2] = [(1, 0.04), (3, 0.01)];

pub const LOCK_LIMIT: f64 = 15.0 * 60.0; // a thief doesn't hold anyone longer than this
pub const SPIN_TIME: f64 = 60.0; // the dungeon stays locked this long while the roulette spins
pub const FOUND_FOR: f64 = 600.0; // after this many seconds the record of a found rival is updated
pub const LEVELS_APART: i64 = 5; // a rival is no further than this many levels (publisher's Q&A),
pub const POOL: i64 = 50; // and above this level everyone meets everyone (wiki)
/// Revenge: a gem more expensive than the first number goes to the thief as the second (wiki). The owner loses it entirely.
pub const REVENGE_FROM: i64 = 50_000;
pub const REVENGE_GEM: i64 = 10_000;
pub const NEAR: usize = 40; // how many of the most similar ones are chosen from
pub const RECENT: usize = 20; // and how many of the latest ones are not repeated
pub const BURNING: f64 = 0.8; // how often someone with a running ritual is offered: from the others a gem can't be stolen
pub const LOG_MOST: usize = 30;
pub const SKULLS_MOST: usize = 12;

/// Shield after another thief's raid, successful or not: no second attack in a row (publisher's Q&A).
pub const SHIELD: f64 = 45.0 * 60.0;
/// No attacks for this long after leaving the game: maybe the connection just dropped (same source, "the first few minutes").
pub const JUST_LEFT: f64 = 3.0 * 60.0;

// The game's own words
pub const ONLINE: &str = "@PLAYER_ONLINE";
pub const SAME_GUILD: &str = "You are in the same guild.";
pub const FRIENDS: &str = "You are friends.";
pub const UNDER_SHIELD: &str = "@PLAYER_UNDER_SHIELD";
pub const UNDER_ATTACK: &str = "@PLAYER_UNDER_ATTACK";
pub const UNDER_RETURN: &str = "@PLAYER_UNDER_RETRIEVE";

pub fn stars(health: i64, full: i64) -> i64 {
    let share = health as f64 / full.max(1) as f64;
    1 + STAR_LIMITS.iter().position(|limit| share <= *limit).unwrap_or(2) as i64
}

pub fn star_share(stars: i64) -> f64 {
    if stars < 1 { 0.0 } else { STAR_SHARE[(stars as usize).min(3) - 1] }
}

/// Gold together with the throne bonus. The chest splits it back into two parts, so we round up.
pub fn with_bonus(gold: i64, percent: i64) -> i64 {
    (gold * (100 + percent) + 99).div_euclid(100)
}

/// How much gold the thief takes away: the chest share for the stars, the "Double Gold" potion and the throne bonus.
pub fn haul(chest: i64, stars: i64, potions: &[String], percent: i64) -> i64 {
    let times = if potions.iter().any(|potion| potion == totem::GOLD_POTION) { 2 } else { 1 };
    with_bonus((chest as f64 * star_share(stars)) as i64 * times, percent)
}

/// The game itself computes the chance the same way when it draws the roulette before and during a raid.
pub fn steal_chance(base: f64, stars: i64, percent: i64) -> f64 {
    ((base + percent as f64 / 100.0) * star_share(stars)).clamp(CHANCE_LEAST, CHANCE_MOST)
}

/// How much of their gold the owner keeps in the chest and risks losing in one raid.
pub fn chest_share(gold: i64, level: i64) -> i64 {
    ((gold as f64 * 0.15) as i64).min(2500 * level)
}
pub const CHEST_BONUS: (i64, i64) = (1500, 4500); // the server puts the rest of the gold into the chest
pub const CHEST_LEVEL: i64 = 300;

/// "Skip" costs gold per thief level, but no more than 300 (wiki).
pub const SKIP_PRICE: i64 = 100;
pub const SKIP_PRICE_MOST: i64 = 300;
pub fn skip_price(level: i64) -> i64 {
    (level * SKIP_PRICE).min(SKIP_PRICE_MOST)
}

/// Index of the gem the roulette spins for: random, and with the throne chance (`best`, %) the most expensive one.
pub fn aim(values: &[i64], best: i64) -> usize {
    if luck::chance(best as f64 / 100.0) {
        (0..values.len()).max_by_key(|n| (values[*n], usize::MAX - n)).unwrap_or(0)
    } else {
        luck::below(values.len())
    }
}
