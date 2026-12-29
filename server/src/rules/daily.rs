//! Daily reward: a week of rewards, weekly keys and a chest for them.
//!
//! Rewards by day, chest locks and the contents of the last chest are from the wiki. How chests grow and the doubling chance are made up.

use super::totem::{DISARM_POTION, GANG_POTION};
use crate::clock::DAY;
use crate::msg;
use crate::proto::{Maybe, Msg};

/// Rewards of six days; on the seventh a key is given.
pub const DAYS: [Gift; 6] = [
    Gift { gold: 10_000, ..NONE }, Gift { picks: 30, ..NONE }, Gift { potion: Some((GANG_POTION, 2)), ..NONE },
    Gift { picks: 50, ..NONE }, Gift { potion: Some((DISARM_POTION, 2)), ..NONE }, Gift { orbs: 20, ..NONE },
];
pub const WEEK: i64 = DAYS.len() as i64 + 1;
pub const DOUBLE: f64 = 0.05;
/// From which thief level the game shows the rewards.
pub const LEVEL: i64 = 2;
/// How many locks a chest can have. One on the first, then more, and the last one repeats.
pub const LOCKS_MOST: i64 = 4;
/// From which thief level what share of the full chest.
const GROWTH: [(i64, f64); 5] = [(1, 0.2), (15, 0.4), (30, 0.6), (45, 0.8), (51, 1.0)];

const NONE: Gift = Gift { gold: 0, picks: 0, orbs: 0, emeralds: 0, tears: 0, potion: None };
const FULL: Gift = Gift { gold: 200_000, orbs: 50, emeralds: 70, tears: 150, ..NONE };

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gift {
    pub gold: i64,
    pub picks: i64,
    pub orbs: i64,
    pub emeralds: i64,
    pub tears: i64,
    pub potion: Option<(&'static str, i64)>,
}

impl Gift {
    pub fn times(self, times: i64) -> Gift {
        Gift { gold: self.gold * times, picks: self.picks * times, orbs: self.orbs * times, emeralds: self.emeralds * times, tears: self.tears * times,
               potion: self.potion.map(|(name, count)| (name, count * times)) }
    }

    /// What is not there must not be in the message either: the game draws everything named in it.
    pub fn reward(self) -> Msg {
        let some = |count: i64| Maybe((count > 0).then_some(count));
        let money = msg! { 1 => some(self.gold), 2 => some(self.orbs), 4 => some(self.tears), 5 => some(self.emeralds) };
        msg! { 2 => Maybe((!money.0.is_empty()).then_some(money)), 5 => Maybe(self.potion.map(|(name, count)| vec![msg! { 1 => name, 2 => count }])), 12 => some(self.picks) }
    }
}

/// The chest after this many weeks: how many keys are already inserted and how many locks it has.
pub fn chest(weeks: i64) -> (i64, i64) {
    let (mut keys, mut locks) = (weeks, 1);
    while keys >= locks {
        keys -= locks;
        locks = (locks + 1).min(LOCKS_MOST);
    }
    (keys, locks)
}

/// What part of the full reward a thief of this level is due.
pub fn grown(level: i64) -> f64 {
    GROWTH.iter().rfind(|(least, _)| level >= *least).map_or(GROWTH[0].1, |(_, share)| *share)
}

/// What is inside a chest with this many locks for a thief of this level.
pub fn inside(locks: i64, level: i64) -> Gift {
    let grown = grown(level);
    let part = |full: i64, step: i64| ((full as f64 * grown * locks as f64 / LOCKS_MOST as f64 / step as f64).ceil() as i64) * step;
    Gift { gold: part(FULL.gold, 1000), orbs: part(FULL.orbs, 5), emeralds: part(FULL.emeralds, 5), tears: part(FULL.tears, 5), ..NONE }
}

/// 1 in how many ms the next reward is ready (for the reminder on the phone), 2 rewards by day.
pub fn config() -> Msg {
    msg! { 1 => (DAY * 1000.0) as i64, 2 => DAYS.map(Gift::reward).to_vec() }
}
