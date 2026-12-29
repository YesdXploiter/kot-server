//! A thief's participation in the big weekly event.

use serde::{Deserialize, Serialize};
use sim::Dungeon;

use crate::rules::bazaar::Ware;
use crate::rules::events::Event;
use crate::rules::events::joe::Face;
use crate::rules::feast::COINS;
use crate::rules::rare::Rare;

/// The running event, or the last one the thief was in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fair {
    /// An event is told apart from others by its start.
    pub starts: f64,
    pub ends: f64,
    pub event: Option<Event>,
    /// What entry is paid with.
    pub tickets: i64,
    /// The day the gift has already come for.
    pub day: i64,
    /// Championship points and group.
    pub points: i64,
    pub group: usize,
    /// Reward bar: how many points are on the stage and which stage it is, counting from zero.
    pub filled: i64,
    pub stage: i64,
    /// How many booster steps were bought.
    pub boost: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vault: Option<Vault>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joe: Option<Joe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tower: Option<Tower>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maze: Option<Maze>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub realm: Option<Realm>,
}

/// The running postcard festival, or the last one the thief was in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Party {
    pub starts: f64,
    pub ends: f64,
    pub feast: String,
    /// Souvenirs by kind.
    pub coins: [i64; COINS],
    /// Bought postcards and those taken along on raids.
    pub cards: Vec<i64>,
    pub chosen: Vec<i64>,
    /// The last daily gift taken.
    pub gift: String,
}

/// A postcard left in a home.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Postcard {
    pub card: i64,
    pub from: String,
    pub until: f64,
}

/// Vault Heist: floors, with a chest to choose on each.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vault {
    pub step: Step,
    /// Floor, counting from zero.
    pub room: i64,
    /// What is in the chests; empty - Red Guard.
    pub chests: Vec<Option<Ware>>,
    /// Which of them the thief gets, whatever they choose: that is how the game is built.
    pub aim: usize,
    /// Whether doubling this floor's reward will be offered.
    pub twice: bool,
    /// How many times the guard was fed.
    pub fed: usize,
    /// What has been collected so far.
    pub bag: Vec<Ware>,
}

/// Numbers in the protocol.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    #[default]
    Out = 1,
    Room = 2,
    /// A hidden floor is offered.
    Offer = 3,
    Hidden = 4,
    Guard = 6,
}

/// Joe's game: a round at a table with cards.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Joe {
    /// Round level, counting from one.
    pub level: i64,
    /// Entry is paid. The game asks for the table even when it merely opens the event window.
    pub paid: bool,
    pub health: i64,
    pub dead: bool,
    /// New deal: the cards are still face up until Joe shuffles them.
    pub fresh: bool,
    pub cards: Vec<Card>,
    /// The keys to the exit and to the next level have been found.
    pub exit: bool,
    pub key: bool,
    pub bag: Vec<Ware>,
    pub revived: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Card {
    pub x: i64,
    pub y: i64,
    /// Rarity, 1-3.
    pub rank: i64,
    pub face: Face,
    pub open: bool,
    /// The Eye has shown what is under it, the Torch its rarity, and the Bloodhound has marked it useful.
    pub seen: bool,
    pub known: bool,
    pub lit: bool,
}

/// Living Totem: a run through dungeons.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tower {
    /// Which dungeon in order, counting from zero, and the dungeon itself. Without it the run is over.
    pub floor: i64,
    pub place: Option<Dungeon>,
    /// Level of its traps, how many runes it holds and what is in the chest next to them.
    pub traps: i64,
    pub prize: i64,
    pub ware: Option<Ware>,
    /// Rooms of the last dungeons: they do not repeat.
    pub rooms: Vec<Vec<String>>,
    /// Health and switched-on potions in this dungeon.
    pub health: i64,
    pub potions: Vec<i64>,
    /// Collected.
    pub runes: i64,
    pub bag: Vec<Ware>,
    pub deaths: i64,
    pub revived: i64,
    pub skipped: i64,
}

/// Catacombs: a run from mark to mark.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Maze {
    pub mark: i64,
    pub health: i64,
    pub dead: bool,
    /// The road to the next mark: room numbers and the skulls in them - place and colour counting from one.
    pub rooms: Vec<usize>,
    pub skulls: Vec<Vec<([i64; 2], i64)>>,
    /// Skulls of each colour collected.
    pub found: [i64; 4],
    pub revived: i64,
}

/// Mystic Realm.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Realm {
    pub stage: Stage,
    /// How many ms are left and which samples have already been collected in this go.
    pub left: i64,
    pub found: Vec<i64>,
    pub revived: usize,
    /// Flasks over the whole event: how much is poured and which one in order counting from zero; the same before the last go and how much it
    /// brought.
    pub flasks: [(i64, i64); 3],
    pub before: [(i64, i64); 3],
    pub counts: [i64; 3],
}

/// Numbers in the protocol.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Out = 1,
    /// The card is shown, waiting for a tap.
    Ready = 2,
    Runs = 3,
    Done = 4,
    Dead = 5,
}

/// A thief's participation in a rare event: the running one or the last one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guest {
    pub starts: f64,
    pub ends: f64,
    pub rare: Option<Rare>,
    /// How much rating the Color Festival added.
    pub won: i64,
    pub fever: Fever,
    pub share: Share,
}

/// Gold Rush: sticks and until when it is switched on, resting and waiting for a gift.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fever {
    pub sticks: i64,
    pub until: f64,
    pub rests: f64,
    pub gift: f64,
}

/// A thief's contribution to Guild Madness.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Share {
    /// Which guild and which day the contribution is counted for, and what the counters showed then.
    pub guild: String,
    pub day: i64,
    pub seen: Vec<i64>,
    /// Personal Pass and how many milestones are passed on both tracks.
    pub pass: bool,
    pub given: usize,
    pub paid_given: usize,
    /// For the members table: stars, collected quests and bought boost points.
    pub stars: i64,
    pub missions: i64,
    pub boosts: i64,
    /// How many stars there were when last looked.
    pub shown: i64,
}
