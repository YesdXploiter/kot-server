//! Gems: storage, totem and ritual, Treasure Hall, mines and the secret slot.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Suns for the totem's secret slot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Suns {
    pub common: i64,
    pub strong: i64,
    /// The slot is already open: once is enough for all totems.
    pub open: bool,
}

/// Gem in the secret slot: how many steps are done and what it will become after the last one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Secret {
    pub step: i64,
    pub value: i64,
    pub colour: i64,
}

/// Totem sockets are in the same list as the storage: their numbers follow right after the cells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gem {
    pub slot: i64,
    pub value: i64,
    pub colour: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Totem {
    pub level: i64,
    pub broken: Vec<i64>,
    /// How many times it has been restored: the price depends on it.
    #[serde(default)]
    pub restored: i64,
    /// A spell has allowed restoring it for free.
    #[serde(default)]
    pub free: bool,
}

impl Totem {
    pub fn new(level: i64) -> Totem {
        Totem { level, broken: vec![], restored: 0, free: false }
    }
}

/// Treasure Hall and Collection.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hall {
    /// What all saved gems are worth together. The gems themselves are gone.
    pub rating: i64,
    /// Totem number at which the first gem was saved.
    pub since: i64,
    /// Counters of the Treasure Hall window: how many gems of a million and up were saved, by colour, and how many perfect ones.
    pub big: BTreeMap<i64, i64>,
    pub perfect: i64,
    /// How many artifacts have been opened: regular and perfect. How many are due is seen from the rating and the counters.
    pub taken: [i64; 2],
    /// Unique gems: kind and count.
    pub uniques: BTreeMap<i64, i64>,
    /// How many artifacts were bought: parcels are named by it.
    pub bought: i64,
}

/// Running if `started` is set; otherwise paused after a theft, and `paused` is how many seconds have already passed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ritual {
    pub length: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<f64>,
    #[serde(default)]
    pub paused: f64,
    /// When the ritual was first started: the Color Festival counts only those started during it.
    #[serde(default)]
    pub begun: f64,
    /// "Strong teeth" triggered: the tooth stays intact.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spares: bool,
    /// Rating gained by missing on the theft roulette: it is added to the new gem.
    #[serde(default)]
    pub extra: i64,
    /// Sockets where gems of this ritual wait on pause: a stolen one can be replaced, and these are not to be touched without cancelling.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<i64>,
    /// The second gem, which grows for Suns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<Secret>,
}

/// Magic item on the wheel after the ritual and how many times it was respun. The thief gets it once the wheel is closed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spun {
    pub kind: i64,
    #[serde(default)]
    pub count: i64,
    pub spins: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GemMine {
    pub started: f64,
    pub length: f64,
    pub value: i64,
    pub colour: i64,
}
