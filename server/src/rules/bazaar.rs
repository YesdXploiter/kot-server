//! Bazaar: a stall on the map where goods are given away for free.
//!
//! The term, replacement price, five goods and three rarities are from the wiki, as are sample goods: 70 000 gold, 15 emeralds, spells for
//! 5-15 minutes. Chances and the other amounts are made up.

use serde::{Deserialize, Serialize};

use super::{daily, hall::AMULET, totem::REWARD_POTIONS};
use crate::clock::HOUR;
use crate::luck;
use crate::msg;
use crate::proto::Msg;

/// Opens after the talk about the new costume, right after the throne lesson (`docs/original.md`).
const LESSON: i64 = 28;
pub const LOTS: usize = 5;
pub const EVERY: f64 = 23.0 * HOUR;
/// Put a new item into an empty slot right away, in orbs.
pub const SWAP: i64 = 10;

/// The better the item, the rarer: wooden, stone and gold frame.
const CHANCES: [f64; 3] = [0.6, 0.3, 0.1];
const GOLD: [i64; 3] = [30_000, 70_000, 120_000]; // for a thief of the last levels
const ORBS: [i64; 3] = [3, 6, 15];
const EMERALDS: [i64; 3] = [15, 30, 60];
const POTIONS: [i64; 3] = [1, 2, 3];
const MINUTES: [(i64, i64); 3] = [(1, 2), (2, 2), (3, 3)]; // a spell, five minutes each
/// How often gold, orbs, emeralds, potions and spells come up.
const KINDS: [f64; 5] = [3.0, 1.0, 2.0, 2.0, 3.0];

/// Bazaar spells and their captions from the game.
pub const SPELLS: [(&str, &str); 5] = [
    ("TEMPORARY_FREE_MATCHMAKING_SKIP", "@SPELL_FREE_SKIP_SHORT_DESC"), ("TEMPORARY_STEAL_CHANCE", "@SPELL_STEAL_CHANCE_SHORT_DESC"),
    ("TEMPORARY_DEFENCE_CHANCE", "@SPELL_DEFENCE_CHANCE_SHORT_DESC"), ("TEMPORARY_AUTO_RETRIEVE", "@SPELL_AUTO_RETRIEVE_ITEM_SHORT_DESC"),
    ("TEMPORARY_RATING_UNIVERSAL", "@EFFECT_TITLE_STONE_BONUS_STEAL"),
];

/// A Bazaar item or a prize: of the wheel, Thieves Racing, Star Master, Thief Pass.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ware {
    Gold(i64),
    Orbs(i64),
    Emeralds(i64),
    Tears(i64),
    Suns(i64),
    /// Supersuns.
    Strong(i64),
    Picks(i64),
    Potion(String, i64),
    /// A spell and for how many minutes.
    Spell(String, i64),
    Costume(String),
    Glory(i64),
    /// A magic item.
    Artifact(i64, i64),
    /// A unique gem of the Treasure Hall.
    Unique(i64, i64),
    Gem { value: i64, colour: i64 },
    /// A festival souvenir: kind from zero and how many.
    Coin(usize, i64),
}

impl Ware {
    /// The same item, even if in a different amount.
    pub fn is_like(&self, other: &Ware) -> bool {
        match (self, other) {
            (Ware::Potion(one, _), Ware::Potion(two, _)) | (Ware::Spell(one, _), Ware::Spell(two, _)) => one == two,
            (Ware::Unique(one, _), Ware::Unique(two, _)) => one == two,
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }

    /// Whether they can be put into one pile. Gems add up into one big one.
    pub fn is_same(&self, other: &Ware) -> bool {
        match (self, other) {
            (Ware::Artifact(one, _), Ware::Artifact(two, _)) => one == two,
            (Ware::Costume(_), _) => false,
            _ => self.is_like(other),
        }
    }

    /// How many there are; for a gem, the rating. A costume is always one.
    pub fn count(&mut self) -> Option<&mut i64> {
        match self {
            Ware::Costume(_) => None,
            Ware::Gem { value, .. } => Some(value),
            Ware::Gold(count) | Ware::Orbs(count) | Ware::Emeralds(count) | Ware::Tears(count) | Ware::Suns(count) | Ware::Strong(count) | Ware::Picks(count) | Ware::Potion(_, count)
            | Ware::Spell(_, count) | Ware::Glory(count) | Ware::Artifact(_, count) | Ware::Unique(_, count) | Ware::Coin(_, count) => Some(count),
        }
    }
}

/// Special weekend goods: White Gloves, Gold Pouches and the Legendary Amulet.
const SPECIAL: [(i64, i64); 3] = [(2, 54), (2, 55), (3, AMULET)];
const SPECIAL_CHANCE: f64 = 0.5;

/// A random item and its rarity, 1-3. `special`: the "Special Bazaar event!" is on.
pub fn draw(level: i64, special: bool) -> (i64, Ware) {
    if special && luck::chance(SPECIAL_CHANCE) {
        let (rank, kind) = SPECIAL[luck::below(SPECIAL.len())];
        return (rank, Ware::Unique(kind, 1));
    }
    let rank = luck::weighted(&CHANCES);
    let ware = match luck::weighted(&KINDS) {
        0 => Ware::Gold((GOLD[rank] as f64 * daily::grown(level) / 1000.0).ceil() as i64 * 1000),
        1 => Ware::Orbs(ORBS[rank]),
        2 => Ware::Emeralds(EMERALDS[rank]),
        3 => Ware::Potion(REWARD_POTIONS[luck::below(REWARD_POTIONS.len())].into(), POTIONS[rank]),
        _ => Ware::Spell(SPELLS[luck::below(SPELLS.len())].0.into(), 5 * luck::between(MINUTES[rank].0, MINUTES[rank].1)),
    };
    (rank as i64 + 1, ware)
}

/// 1 the lesson after which it is open, 3 how many slots, 4 how often new goods come, ms, 5 replacement price, 8 how many can be taken per
/// day: we have no limit, and we always tell the game that zero were taken.
pub fn config() -> Msg {
    msg! { 1 => LESSON, 2 => true, 3 => LOTS, 4 => (EVERY * 1000.0) as i64, 5 => SWAP, 8 => 1 }
}
