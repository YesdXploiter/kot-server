//! Missions. The names are hardwired into the game. The first ones go one at a time, then three are always open,
//! including the next of the first.
//!
//! "Steal 5 gems" is counted from when the mission appears, and "upgrade the castle to level 3" by what you have (`is_total`).

use serde::Deserialize;

use super::rules;

pub const LESSON: i64 = 8; // missions appear after this part of the tutorial
pub const TOLD: i64 = 24; // and they are explained in this one, the last before free play: the shop opens with it too
pub const OPEN: usize = 3;
pub const AFTER_THRONE: &str = "TUTORIAL_STEAL_GOLD"; // it is mentioned at the end of the throne lesson
/// It unlocks daily quests, the maze and the Tree. The thief level in it is from the game itself.
pub const OPENS_TREE: &str = "REACH_LEVEL";

#[derive(Deserialize)]
pub struct Missions {
    pub first: Vec<Mission>,
    pub later: Vec<Mission>,
}

#[derive(Deserialize)]
pub struct Mission {
    pub id: String,
    /// What we count.
    pub count: String,
    pub text: String,
    pub goals: Vec<i64>,
    pub orbs: Option<i64>,
    #[serde(default)]
    pub tears: i64,
}

#[derive(Default)]
pub struct Reward {
    pub orbs: i64,
    pub xp: i64,
    pub tears: i64,
}

pub fn all() -> impl Iterator<Item = &'static Mission> {
    rules().missions.first.iter().chain(&rules().missions.later)
}

pub fn mission(id: &str) -> Option<&'static Mission> {
    all().find(|mission| mission.id == id)
}

impl Mission {
    pub fn is_total(&self) -> bool {
        matches!(self.count.as_str(), "rating" | "level" | "door" | "picks" | "stars")
    }

    /// By mission level (from one).
    pub fn reward(&self, level: i64) -> Reward {
        let (orbs, xp) = self.orbs.map_or(((3 + 2 * level).min(15), (5 * level).min(50)), |orbs| (orbs, 0));
        Reward { orbs, xp, tears: self.tears }
    }
}
