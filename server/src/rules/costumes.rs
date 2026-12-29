//! Costumes and the Style-O-Thief machine.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::rules;
use crate::clock::{date, now};
use crate::luck;

pub const START: &str = "default";
/// Orbs by rank: diamond (not sold), wood, stone, silver, gold.
const PRICES: [i64; 5] = [0, 499, 999, 1999, 2999];
pub const REFUNDS: [i64; 5] = [80, 5, 10, 20, 40]; // for a duplicate
pub const LESSON: i64 = 19; // in this lesson the leaves for the machine are free
pub const LESSON_LEAVES: i64 = 5;
pub const MACHINE_MOST: i64 = 10; // items of each kind
const WEIGHT_UNIT: f64 = 1.0 / (10.0 * (10 + 35 + 95 + 295) as f64);
/// Machine fill -> chances of wood, stone, silver and gold.
pub const CHANCES: [(f64, [f64; 4]); 6] = [
    (0.0, [0.7, 0.3, 0.0, 0.0]), (0.05, [0.4, 0.4, 0.2, 0.0]), (0.15, [0.1, 0.4, 0.4, 0.1]),
    (0.35, [0.0, 0.2, 0.5, 0.3]), (0.65, [0.0, 0.0, 0.5, 0.5]), (0.95, [0.0, 0.0, 0.2, 0.8]),
];

#[derive(Deserialize)]
pub struct Costume {
    pub id: String,
    pub title: String,
    pub text: String,
    /// 1 wood, 2 stone, 3 silver, 4 gold, 0 diamond.
    pub rank: usize,
    pub way: Way,
    /// What the game writes about how to get the costume, if it is not about the machine or orbs.
    pub note: Option<String>,
}

/// How to get a costume.
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// Everyone has it from the start.
    Start,
    /// For orbs or from the machine.
    Orbs,
    Machine,
    /// From the machine, but only from December 17 to January 17.
    Christmas,
    /// Shows up in the shop, each one for a few days.
    Offer,
    /// For winning the last league.
    King,
    /// For the first Architect: in the game it is a gift for the first purchase.
    Architect,
    /// For everyone who plays on this platform.
    Platform(String),
    /// For the winners of the guild season with this number.
    Season(i64),
    /// The server doesn't give it out itself: the event is over or hasn't happened yet. The server owner gifts it.
    Gift,
}

impl Costume {
    pub fn in_machine(&self) -> bool {
        self.way == Way::Orbs || self.way == Way::Machine || self.way == Way::Christmas && matches!(date(now()), (12, 17..) | (1, ..=17))
    }
    pub fn price(&self) -> Option<i64> {
        (self.way == Way::Orbs).then(|| PRICES[self.rank])
    }
    /// Where a costume comes from, in a couple of words.
    pub fn short(&self) -> String {
        match &self.way {
            Way::Start => "everyone has it".into(),
            Way::Orbs => format!("{} orbs", PRICES[self.rank]),
            Way::Machine => "machine".into(),
            Way::Christmas => "machine in winter".into(),
            Way::Offer => "shop".into(),
            Way::King => "last league".into(),
            Way::Architect => "for the Architect".into(),
            Way::Platform(name) => name[..1].to_uppercase() + &name[1..],
            Way::Season(number) => format!("season {number}"),
            Way::Gift => "gift".into(),
        }
    }
}

/// The costume given for this.
pub fn prize_for(way: &Way) -> Option<&'static Costume> {
    rules().costumes.iter().find(|costume| costume.way == *way)
}

/// The store the game was installed from: the game names it by number at login.
pub fn platform(number: i64) -> &'static str {
    if number == 1 { "google" } else { "" }
}

pub fn costume(id: &str) -> Option<&'static Costume> {
    rules().costumes.iter().find(|costume| costume.id == id)
}

/// How much an item of this kind fills the machine.
pub fn weight(kind: i64) -> f64 {
    super::throne::artifact_price(kind).map_or(0.0, |price| price as f64 * WEIGHT_UNIT)
}

/// The lever opens at five leaves or one other item.
pub fn least_fill() -> f64 {
    4.5 * weight(1)
}

pub fn fill(loaded: &BTreeMap<i64, i64>) -> f64 {
    loaded.iter().map(|(kind, count)| weight(*kind) * *count as f64).sum()
}

/// First the rank by chances, then any costume of that rank, even an already owned one.
pub fn prize(loaded: &BTreeMap<i64, i64>) -> String {
    let fill = fill(loaded);
    let chances = CHANCES.iter().rev().find(|(least, _)| *least <= fill).unwrap_or(&CHANCES[0]).1;
    let rank = 1 + luck::weighted(&chances);
    let ready: Vec<_> = rules().costumes.iter().filter(|one| one.rank == rank && one.in_machine()).collect();
    luck::pick(&ready).map_or(START, |one| one.id.as_str()).to_owned()
}
