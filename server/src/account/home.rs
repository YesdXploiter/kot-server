//! Home: trap layout, upgrades, skins and stickers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rules::stickers;

/// Trap outfits.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrapCostumes {
    pub own: Vec<String>,
    /// What is worn, by trap kind.
    pub worn: BTreeMap<i64, String>,
}

/// Stickers: owned ones and those on the door.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stickers {
    pub own: BTreeMap<String, i64>,
    /// How many can be stuck on.
    pub slots: i64,
    pub stuck: Vec<Stuck>,
}

impl Default for Stickers {
    fn default() -> Stickers {
        Stickers { own: stickers::START.map(|id| (id.into(), 1)).into(), slots: stickers::SLOTS, stuck: vec![] }
    }
}

impl Stickers {
    /// How many of these are not on the door yet.
    pub fn free(&self, id: &str) -> i64 {
        self.own.get(id).copied().unwrap_or(0) - self.stuck.iter().filter(|one| one.id == id).count() as i64
    }
}

/// Sticker on the door: cell and rotation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stuck {
    pub id: String,
    pub at: (i64, i64),
    pub turn: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Work {
    pub name: String,
    pub started: f64,
    pub length: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrapState {
    pub done: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started: Option<f64>,
    pub length: f64,
}

/// A "Random Traps" slot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub kind: i64,
    /// Stays when spinning.
    pub held: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// `Dungeon` message from the editor, hex.
    pub dungeon: String,
    /// How the owner completed their own dungeon.
    #[serde(default)]
    pub run: Vec<i64>,
    /// Difficulty, if the traps were placed by the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Skulls {
    pub gold: i64,
    pub count: i64,
    pub places: Vec<(i64, i64)>,
}
