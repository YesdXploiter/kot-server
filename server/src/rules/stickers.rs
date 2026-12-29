//! Door stickers. Kinds and names are from the game, prices and the first stickers from the original (`docs/numbers.md`). Event ones were
//! sold there only for money or raffled off, here they cost orbs, and that price is made up. The tab depends on the price.

use serde::Deserialize;

use super::rules;
use crate::guild::Cost;

pub const SLOTS: i64 = 1; // how many can be stuck at first, as in the original
pub const SLOTS_MOST: i64 = 10;
/// Door cells left and right of the lock where a sticker is fully visible: columns and rows.
pub const SIDES: [(i64, i64); 2] = [(5, 20), (45, 57)];
pub const ROWS: (i64, i64) = (12, 64);
pub const TURN_MOST: f64 = 40.0;
const SLOT_PRICE: i64 = 25; // each next slot costs this much more
/// A newcomer's four stickers: Lone Star, Flower, Golden Gem and Cool Bone.
pub const START: [&str; 4] = ["sticker_26", "sticker_27", "sticker_2", "sticker_29"];

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Common,
    Rare,
    Legendary,
    Event,
}

#[derive(Deserialize)]
pub struct Sticker {
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub price: Cost,
}

impl Kind {
    /// This is what the game calls the tab.
    pub fn tab(self) -> &'static str {
        match self {
            Kind::Common => "common",
            Kind::Rare => "rare",
            Kind::Legendary => "legendary",
            Kind::Event => "event",
        }
    }
}

pub fn sticker(id: &str) -> Option<&'static Sticker> {
    rules().stickers.iter().find(|one| one.id == id)
}

/// Price of the next slot.
pub fn slot_price(slots: i64) -> Option<i64> {
    (slots < SLOTS_MOST).then_some(SLOT_PRICE * slots)
}
