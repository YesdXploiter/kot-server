//! Guild: what the server stores about it. Its number is its name: the game knows no other.

use serde::{Deserialize, Serialize};

use crate::account::Id;
use crate::msg;
use crate::proto::Msg;
use crate::rules::goals::Goal;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guild {
    pub badge: i64,
    pub language: String,
    /// Minimum rating to be accepted.
    pub least: i64,
    pub level: i64,
    /// XP within the level.
    pub xp: i64,
    /// Up to what moment the XP that high levels lose every second has already been subtracted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drained: Option<f64>,
    pub members: Vec<Member>,
    pub chat: Vec<Line>,
    /// Battles won over all time.
    pub wins: i64,
    /// Arena number from one, battles in it (won or not) and the score for them.
    pub arena: i64,
    pub battles: Vec<bool>,
    pub score: i64,
    /// Rating gain for the last battle: the opponent is matched by it.
    pub delta: i64,
    /// The guild the battle is against.
    pub rival: Option<String>,
    #[serde(default)]
    pub craze: Craze,
}

/// Guild Craziness: shared daily quests, stars and boost.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Craze {
    pub starts: f64,
    pub day: i64,
    pub tasks: Vec<Job>,
    pub stars: i64,
    /// When each milestone was passed.
    pub passed: Vec<f64>,
    /// Boost points and until when its last step holds.
    pub boost: i64,
    pub boost_until: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub kind: Goal,
    pub need: i64,
    pub done: i64,
    /// From zero: the bigger, the more stars it gives.
    pub size: usize,
    pub taken: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub id: Id,
    pub role: Role,
    /// The rating and given XP the thief started this battle with.
    pub rating: i64,
    pub gave: i64,
    /// How many gems were stolen before this arena season.
    pub stones: i64,
    /// Joined in the middle of a battle, it goes on without them.
    pub fresh: bool,
    /// How many battles they have been through in this guild: the rank depends on it.
    pub battles: i64,
    /// How much XP they have given to the guild.
    pub given: i64,
    /// What the guild asks from them in exchange for XP, from common to rare. The rare one is not always there.
    pub cards: Vec<Option<Cost>>,
    /// When they joined.
    #[serde(default)]
    pub since: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Member = 1,
    Officer = 2,
    Leader = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
/// How much of what: asked by the guild or sold by the Armory.
pub enum Cost {
    Gold(i64),
    Orbs(i64),
    Tears(i64),
    Emeralds(i64),
    /// Kind of magic item and how many.
    Artifact(i64, i64),
}

impl Cost {
    /// The `Resources` message: the same for a price and for a reward.
    pub fn resources(self) -> Msg {
        match self {
            Cost::Gold(gold) => msg! { 1 => gold },
            Cost::Orbs(orbs) => msg! { 2 => orbs },
            Cost::Artifact(kind, count) => msg! { 3 => vec![msg! { 1 => kind, 2 => count }] },
            Cost::Tears(tears) => msg! { 4 => tears },
            Cost::Emeralds(emeralds) => msg! { 5 => emeralds },
        }
    }
}

/// A guild in other guilds' windows: in battle results and in the exclusion letter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Banner {
    pub name: String,
    pub badge: i64,
    pub level: i64,
}

/// How the battle ended: us, them and the score.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Battle {
    pub ours: Banner,
    pub theirs: Banner,
    pub score: (i64, i64),
}

/// A chat line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub at: f64,
    pub said: Said,
    /// Who; battle results and new levels have nobody.
    pub by: Id,
    pub name: String,
    pub level: i64,
    /// The words themselves, the new request or the new level.
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battle: Option<Battle>,
    /// Who brought the guild the most in this battle: name, level and how much.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub best: Vec<(String, i64, i64)>,
}

/// Chat line kinds, as the game numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Said {
    Words = 0,
    Joined = 1,
    Left = 2,
    Terms = 4,
    /// Became the leader because the previous one left.
    Heir = 5,
    Crowned = 6,
    LevelUp = 7,
    Won = 8,
    Lost = 9,
    LevelDown = 11,
    Officer = 12,
    NotOfficer = 13,
    ExpelledByOfficer = 14,
    ExpelledByLeader = 15,
}

/// The battle happens at the same time for all guilds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Round {
    pub number: i64,
    pub started: f64,
    pub ends: f64,
}

/// The past arena season: the game shows its table together with the reward.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Season {
    pub number: i64,
    pub places: Vec<Place>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub arena: i64,
    pub place: i64,
    pub guild: Banner,
    pub members: i64,
    pub score: i64,
}

impl Guild {
    pub fn member(&self, id: &str) -> Option<&Member> {
        self.members.iter().find(|member| member.id == id)
    }
    pub fn member_mut(&mut self, id: &str) -> Option<&mut Member> {
        self.members.iter_mut().find(|member| member.id == id)
    }
    pub fn leader(&self) -> Option<&Member> {
        self.members.iter().find(|member| member.role == Role::Leader)
    }
    pub fn banner(&self, name: &str) -> Banner {
        Banner { name: name.into(), badge: self.badge, level: self.level }
    }

    /// Removes a member. If the leader left, the deputy becomes the leader, and without one, whoever has given the guild more.
    /// Returns the new leader.
    pub fn drop_member(&mut self, id: &str) -> Option<Id> {
        self.members.retain(|member| member.id != id);
        if self.leader().is_some() {
            return None;
        }
        let heir = self.members.iter_mut().max_by_key(|member| (member.role == Role::Officer, member.given))?;
        heir.role = Role::Leader;
        Some(heir.id.clone())
    }
}
