//! Treasure Hall: gems are given here forever. They can't be stolen or taken back, and the rating stays.
//!
//! From the game and the wiki come the dungeon, the bounds of big gems, how many gems are in an artifact, the emerald price and the limit of
//! 175 for a perfect gem. The other prices, steps and the rarity of most unique gems were not found online and are made up.

use crate::luck;

pub const DUNGEON: i64 = 3; // open from this dungeon, and rituals give emeralds
pub const LESSON: i64 = 33; // the lesson about the first gem
pub const BIG: i64 = 1_000_000; // such a one also gives a perfect artifact
pub const PERFECT: i64 = 2_999_997;
pub const ORBS_PER_EMERALD: i64 = 30;
pub const EMERALDS_MOST: i64 = 1_000_000;

/// From which gem rating how many emeralds a ritual gives.
pub const EMERALDS: [(i64, i64); 9] =
    [(0, 1), (1000, 2), (3000, 4), (10_000, 8), (30_000, 15), (100_000, 30), (300_000, 60), (BIG, 100), (PERFECT, 175)];
const PRICE: i64 = 3; // this many rituals pay back saving a gem like that

/// A common artifact is given for every this much saved rating: from which Treasure Hall rating and what step.
pub const STEPS: [(i64, i64); 5] = [(0, 25_000), (100_000, 50_000), (500_000, 100_000), (2_000_000, 250_000), (10_000_000, 1_000_000)];

/// Legendary Amulet.
pub const AMULET: i64 = 9;
/// Kinds of unique gems, as the game numbers them.
pub const UNIQUES: i64 = 73;
pub const RARITIES: [&str; 4] = ["common", "uncommon", "rare", "legendary"];

pub fn emeralds(value: i64) -> i64 {
    EMERALDS.iter().rev().find(|(least, _)| value >= *least).map_or(0, |(_, count)| *count)
}

pub fn price(value: i64) -> i64 {
    PRICE * emeralds(value)
}

/// How many common artifacts are due for the whole saved rating.
pub fn earned(rating: i64) -> i64 {
    let ends = STEPS.iter().skip(1).map(|(start, _)| *start).chain([i64::MAX]);
    STEPS.iter().zip(ends).map(|((start, step), end)| (rating.min(end) - start).max(0) / step).sum()
}

/// Rarity of a unique gem, from one. From the wiki: 1-6, 9, 16, 54 and 55 (feather, jingle bell, snow globe, doll, fish, leprechaun, amulet,
/// reaper, glove, pouch), the rest is made up.
pub fn rarity(kind: i64) -> i64 {
    match kind {
        1 | 6 | 9 | 24 | 42 | 43 | 47 | 48 | 52 | 53 | 58 => LEGENDARY,
        2 | 3 | 16 | 38 | 40 | 41 | 45 | 46 | 50 | 51 | 54 | 55 | 59 | 71..=73 => RARE,
        4 | 5 | 13 | 14 | 18..=23 | 25 | 30 | 32..=34 | 56 | 57 | 61..=70 => UNCOMMON,
        _ => COMMON,
    }
}
const COMMON: i64 = 1;
const UNCOMMON: i64 = 2;
const RARE: i64 = 3;
const LEGENDARY: i64 = 4;

fn one(rarity: i64) -> i64 {
    let kinds: Vec<i64> = (1..=UNIQUES).filter(|kind| self::rarity(*kind) == rarity).collect();
    kinds[luck::below(kinds.len())]
}

/// An artifact from the shop: price and how many gems of what rarity. The storefront screenshot on the wiki has three, the emerald one is gone.
pub struct Case {
    pub id: &'static str,
    pub orbs: i64,
    pub inside: &'static [(i64, i64)],
}

pub const CASES: [Case; 3] = [
    Case { id: "SILVER_SPHERE", orbs: 500, inside: &[(UNCOMMON, 3)] },
    Case { id: "GOLD_SPHERE", orbs: 700, inside: &[(RARE, 1), (UNCOMMON, 3)] },
    Case { id: "PLATINUM_SPHERE", orbs: 900, inside: &[(LEGENDARY, 1), (RARE, 4)] },
];

impl Case {
    pub fn draw(&self) -> Vec<i64> {
        self.inside.iter().flat_map(|(rarity, count)| (0..*count).map(|_| one(*rarity))).collect()
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sphere {
    /// One gem of any rarity.
    Common,
    /// Two gems, rare and legendary.
    Perfect,
}

impl Sphere {
    pub fn draw(self) -> Vec<i64> {
        match self {
            Sphere::Common => {
                let dice = luck::uniform(0.0, 1.0);
                vec![one(if dice < 0.6 { COMMON } else if dice < 0.9 { UNCOMMON } else if dice < 0.99 { RARE } else { LEGENDARY })]
            }
            Sphere::Perfect => (0..2).map(|_| one(if luck::chance(0.25) { LEGENDARY } else { RARE })).collect(),
        }
    }
}
