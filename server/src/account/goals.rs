//! What a thief collects and completes: rewards, quests, the race, the Pass, events.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rules::{bazaar::Ware, goals::Goal};

/// Daily reward.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Daily {
    /// How many days of this week have been collected.
    pub days: i64,
    /// The day the reward was last taken.
    pub last: i64,
    /// How many weekly keys have been received in all: they tell which chest is current.
    pub weeks: i64,
}

/// Stars for the Star Master's wheel.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stars {
    pub had: i64,
    /// When the collected ones expire.
    pub until: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Blessing {
    /// How many times the god has helped.
    pub got: i64,
    /// When the god last helped.
    pub at: f64,
}

/// Daily wheel of fortune.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spinner {
    /// When the first try of the day was spent and how many have been spent since.
    pub at: f64,
    pub spent: usize,
    /// The next try is already paid for.
    pub paid: bool,
}

/// Participation in Thieves Racing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Runner {
    pub race: Option<u64>,
    /// What the goal's counter showed at the start.
    pub from: i64,
    /// When the next one can be joined.
    pub rests: f64,
}

/// Last bought deal of the day: which one and what has already been received from it, by places counting from zero.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deal {
    pub id: String,
    pub got: Vec<usize>,
}

/// Participation in a tournament: the running one or the last one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cup {
    /// It is told apart from other tournaments by its start.
    pub starts: f64,
    pub ends: f64,
    pub contest: String,
    pub group: usize,
    pub score: i64,
    /// Current streak, and whether a gem was stolen in the last home.
    pub streak: i64,
    pub lucky: bool,
}

/// The thief's Pass in this season.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pass {
    pub season: i64,
    /// Number of the day the missions were given out for.
    pub day: i64,
    pub tasks: Vec<Task>,
    pub stars: i64,
    pub premium: bool,
    /// How many boost points were bought and until when the last step holds.
    pub boost: i64,
    pub boost_until: f64,
    /// Rewards of how many milestones have already been given: regular and premium.
    pub given: i64,
    pub premium_given: i64,
}

/// This week's contracts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contracts {
    pub week: i64,
    /// How many days are already open.
    pub open: usize,
    pub days: Vec<Vec<Task>>,
    /// Tokens for what was completed.
    pub fame: i64,
    /// Claimed milestone rewards.
    pub marks: Vec<usize>,
}

/// A Pass mission or a contracts task.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub kind: Goal,
    pub need: i64,
    /// What the counter showed at the beginning.
    pub from: i64,
    /// The reward has been received.
    pub taken: bool,
    /// The contracts day has passed and the task is not completed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub missed: bool,
}

/// The Bazaar stall.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bazaar {
    pub lots: Vec<Lot>,
    /// When the new goods were laid out.
    pub at: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lot {
    /// Rarity, 1-3.
    pub rank: i64,
    pub ware: Ware,
    /// Taken or thrown away.
    pub gone: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Solo {
    pub stars: i64,
    pub crystals: Vec<i64>,
}

/// `open` - list rows from top to bottom, `done` - how many mission levels have been received, `next` - which common one to continue with,
/// `from` - how much had been done when the mission appeared.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Missions {
    pub open: Vec<String>,
    pub done: BTreeMap<String, i64>,
    pub next: usize,
    #[serde(default)]
    pub from: BTreeMap<String, i64>,
    pub ready: Vec<String>,
}

/// Daily quests and collected key pieces. `day` - when they were handed out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quests {
    pub day: i64,
    pub parts: i64,
    pub list: Vec<Quest>,
}

impl Quests {
    /// In which places a completed quest awaits its reward.
    pub fn done_slots(&self) -> Vec<i64> {
        self.list.iter().filter(|quest| quest.state == QuestState::Done).map(|quest| quest.slot).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quest {
    pub slot: i64,
    /// Name from `rules::quests::QUESTS`.
    pub kind: String,
    pub state: QuestState,
    pub have: i64,
    pub need: i64,
}

impl Quest {
    pub fn advance(&mut self, amount: i64) {
        self.have = (self.have + amount).min(self.need);
        if self.have == self.need {
            self.state = QuestState::Done;
        }
    }
}

/// Quest states, as the protocol numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuestState {
    /// The player has not seen it yet.
    New = 2,
    Active = 3,
    /// Completed, the key piece is not collected yet.
    Done = 4,
    Taken = 5,
}

impl QuestState {
    pub fn is_open(self) -> bool {
        matches!(self, QuestState::New | QuestState::Active)
    }
}

/// A walk through the maze. While there is no reward, the thief is still inside.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MazeRun {
    /// How many times the wheel was respun and which sector came up.
    pub spins: i64,
    pub prize: Option<String>,
}
