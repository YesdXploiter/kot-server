//! Raids: own, someone else's and ordered, the defence log and stolen gems.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rules::raid;
use super::*;

/// A gem in someone else's totem.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stone {
    pub socket: i64,
    pub value: i64,
    pub colour: i64,
}

/// The rival's home as seen at the door. From there on the raid follows this record, even if the owner changes something.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Met {
    pub id: Id,
    pub name: String,
    pub level: i64,
    pub at: f64,
    /// Gold in the chest and how much of it the owner will lose.
    pub gold: i64,
    pub own: i64,
    pub gems: Vec<Stone>,
    pub sockets: i64,
    /// Dungeon number counting from zero: the totem's look depends on it.
    #[serde(default)]
    pub index: i64,
    pub chance: f64,
    /// How much lower the chance of stealing the best gem is, percent.
    #[serde(default)]
    pub guard: i64,
    pub door: i64,
    #[serde(default)]
    pub stickers: Stickers,
    /// Trap outfits by trap kind.
    #[serde(default)]
    pub suits: BTreeMap<i64, String>,
    pub dungeon: String,
    /// Ghost's route.
    pub way: Vec<i64>,
    pub traps: BTreeMap<i64, i64>,
    /// Traps that are being upgraded now: they will not touch the thief.
    #[serde(default)]
    pub repair: BTreeMap<i64, TrapState>,
    /// Came for revenge: big gems are not to be seen in the totem.
    #[serde(default)]
    pub revenge: bool,
}

impl Met {
    /// Gems in the totem as the thief sees them and carries them off.
    pub fn shown(&self) -> Vec<Stone> {
        let value = |stone: &Stone| if self.revenge && stone.value > raid::REVENGE_FROM { raid::REVENGE_GEM } else { stone.value };
        self.gems.iter().map(|stone| Stone { value: value(stone), ..stone.clone() }).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Target {
    /// The rival from the tutorial.
    Lesson,
    Rival(Box<Met>),
    Solo(i64),
    /// A stolen gem, own or a friend's: `game::theft::name_of`.
    Theft(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Raid {
    pub target: Target,
    /// Tutorial: the roulette is free.
    pub free: bool,
    pub opened: f64,
    /// When the first lock pick was spent: from this moment the home is locked.
    pub locked: Option<f64>,
    /// How many lock picks this door took. For a run without a single death they are all returned.
    pub picks: i64,
    /// How many keyholes have already been tried.
    #[serde(default)]
    pub tries: i64,
    pub potions: Vec<String>,
    /// Numbers of the traps that were not working in the last attempt.
    #[serde(default)]
    pub off: Vec<i64>,
    pub spins: i64,
    pub loot: Option<Loot>,
    pub gem: Option<Gem>,
    /// Which postcards have already been left.
    #[serde(default)]
    pub cards: Vec<i64>,
    #[serde(default)]
    pub kept: Kept,
}

/// What is decided before the raid: on which false keyholes the pick will not break, after which deaths health comes back and what
/// is in the lock. Numbers count from zero.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub picks: Vec<i64>,
    pub health: Vec<i64>,
    pub finds: Vec<(i64, Find)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Find {
    Orbs(i64),
    Potion(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loot {
    pub stars: i64,
    pub gold: i64,
    pub xp: i64,
    pub lock_picks: i64,
    pub chance: f64,
    /// Which of the rival's gems the roulette spins for.
    pub aim: usize,
}

/// A run through someone else's home: routes of the attempts, their length in steps and the places of death.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub won: bool,
    pub health: i64,
    pub crystals: i64,
    pub ways: Vec<Vec<i64>>,
    pub ticks: Vec<i64>,
    pub deaths: Vec<(i64, i64)>,
    /// Potions drunk before the raid.
    #[serde(default)]
    pub potions: Vec<String>,
    /// Numbers of the traps disabled by a potion or by the game itself.
    #[serde(default)]
    pub off: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Siege {
    pub thief: Id,
    pub name: String,
    pub at: f64,
    pub until: f64,
    #[serde(default)]
    pub picks: i64,
    /// A bot's finished run; a person has none and runs it themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<Run>,
    #[serde(default)]
    pub gem: GemWish,
}

/// Order: what to do with the gem.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GemWish {
    #[default]
    Luck,
    Take,
    Leave,
}

/// What the server owner wants the raid to be like. Whatever is not here, the bot decides itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wish {
    pub won: Option<bool>,
    pub gem: GemWish,
    pub deaths: Option<usize>,
    /// On which lock pick it opens the lock.
    pub tries: Option<i64>,
    /// How long the whole raid will last.
    pub seconds: Option<f64>,
    pub potions: Option<Vec<String>>,
}

/// Order for a bot to attack. `round` - how many times such a raid has already been tried.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub thief: Id,
    #[serde(default)]
    pub wish: Wish,
    pub round: i64,
    /// A finished run and the marks of the home it was played for.
    pub ready: Option<(String, Run)>,
}

/// A defence log row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    pub n: i64,
    pub thief: Id,
    pub name: String,
    pub level: i64,
    pub throne: String,
    pub costume: String,
    pub at: f64,
    pub gold: i64,
    pub stars: i64,
    pub picks: i64,
    pub deaths: i64,
    /// For the replay: routes of the attempts, the home of that day, trap levels and the dungeon number counting from zero.
    pub ways: Vec<Vec<i64>>,
    pub dungeon: String,
    pub levels: BTreeMap<i64, i64>,
    pub index: i64,
    #[serde(default)]
    pub potions: Vec<String>,
    #[serde(default)]
    pub off: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theft: Option<String>,
    /// The chance with which the roulette gave them the gem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chance: Option<f64>,
    #[serde(default)]
    pub avenged: bool,
}

/// A stolen gem. Without `thief` - the theft from the tutorial.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theft {
    pub id: String,
    pub value: i64,
    pub colour: i64,
    pub at: f64,
    pub thief: Option<Id>,
    /// The owner has already tried to retrieve it. After a failure the gem is visible to their friends.
    pub tried: bool,
    pub returned: bool,
    /// Which friends have tried and who succeeded.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub helpers: Vec<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saver: Option<Id>,
    /// What was in the dungeon when they came for the gem.
    pub crystals: Vec<i64>,
    pub gold: i64,
    pub chance: f64,
}

impl Theft {
    /// The owner failed to retrieve it: now it is up to friends.
    pub fn is_public(&self) -> bool {
        self.thief.is_some() && self.tried && (!self.returned || self.saver.is_some())
    }
}
