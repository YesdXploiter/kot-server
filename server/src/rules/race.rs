//! Thieves Racing: whoever completes the shared goal first gets the better prize.
//!
//! Three participants, prizes, terms, price and tokens for stars and gems are from videos (`docs/numbers.md`). How many tokens one deed gives
//! and how many are needed in the other goals is made up.

use serde::{Deserialize, Serialize};

use super::bazaar::Ware;
use super::quests::round;
use crate::clock::HOUR;
use crate::luck;

/// From which level thieves are invited to races.
pub const LEVEL: i64 = 5;
pub const RACERS: usize = 3;
pub const PRIZES: usize = 3;
pub const LASTS: f64 = 4.0 * HOUR;
/// Rest until the next one.
pub const RESTS: f64 = 24.0 * HOUR;
/// Skip the rest, orbs.
pub const PRICE: i64 = 50;
/// How long after the start other real players can still join a real player.
pub const LATE: f64 = 0.25 * HOUR;

/// Numbers in the protocol.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Stones = 1,
    Gold = 3,
    /// Contribute to the guild. Only when all participants are in guilds.
    Guild = 5,
    Rituals = 6,
    Flawless = 8,
    Stars = 9,
    /// Retrieve gems for friends and guildmates. Only when everyone has something to retrieve.
    Saved = 13,
    Coloured = 17,
    Rating = 18,
    ColouredRating = 19,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub kind: Kind,
    /// Gem colour, if it matters.
    #[serde(default)]
    pub colour: i64,
}

impl Goal {
    /// At random from those that suit anyone and those from `special` that suit these participants.
    pub fn draw(special: &[Kind]) -> Goal {
        use Kind::*;
        let kind = *luck::pick(&[&[Stones, Gold, Rituals, Flawless, Stars, Coloured, Rating, ColouredRating], special].concat()).expect("there are goals");
        Goal { kind, colour: if matches!(kind, Coloured | ColouredRating) { luck::between(1, 5) } else { 0 } }
    }

    /// Which account counter shows how much is done.
    pub fn counter(self) -> String {
        match self.kind {
            Kind::Stones => "stones".into(),
            Kind::Gold => "gold".into(),
            Kind::Guild => "guild xp".into(),
            Kind::Rituals => "ritual rating".into(),
            Kind::Flawless => "flawless".into(),
            Kind::Stars => "stars".into(),
            Kind::Saved => "saved".into(),
            Kind::Coloured => format!("stones {}", self.colour),
            Kind::Rating => "stolen rating".into(),
            Kind::ColouredRating => format!("stolen rating {}", self.colour),
        }
    }

    pub fn title(self) -> &'static str {
        match self.kind {
            Kind::Stones => "steal gems",
            Kind::Gold => "steal gold",
            Kind::Guild => "give experience to the guild",
            Kind::Rituals => "rating in rituals",
            Kind::Flawless => "flawless raids",
            Kind::Stars => "collect stars",
            Kind::Saved => "retrieve gems for allies",
            Kind::Coloured => "steal gems of one colour",
            Kind::Rating => "steal rating",
            Kind::ColouredRating => "steal rating of one colour",
        }
    }

    /// How many tokens one deed gives. Gold, XP and rating count by themselves.
    pub fn tokens(self) -> i64 {
        if matches!(self.kind, Kind::Stones | Kind::Coloured | Kind::Flawless | Kind::Stars | Kind::Saved) { 5 } else { 1 }
    }

    /// How many tokens thieves of this level and rating need.
    pub fn need(self, level: i64, rating: i64) -> i64 {
        match self.kind {
            Kind::Stones => 30,
            Kind::Gold => 5000 * (10 + level),
            Kind::Guild => 20 * (10 + level),
            Kind::Rituals => round(rating / 2).max(100),
            Kind::Flawless => 30,
            Kind::Stars => 160,
            Kind::Coloured | Kind::Saved => 10,
            Kind::Rating => round(rating / 6).max(100),
            Kind::ColouredRating => round(rating / 20).max(50),
        }
    }
}

/// Prize for a place, counting from zero. From level five to nine it is the same, and how it grows after that is made up.
pub fn prize(place: usize, level: i64) -> Option<Ware> {
    let grown = |full: i64| full * level.max(9) / 9;
    let gem = |value| Ware::Gem { value: grown(value), colour: 1 + place as i64 };
    [gem(6000), gem(3000), Ware::Gold(grown(5000))].into_iter().nth(place)
}
