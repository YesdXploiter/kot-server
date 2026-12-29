//! Contracts: a week of quests, new ones open every day. Quests give a reward and tokens, and tokens give milestone rewards.
//!
//! The window, days, tokens and milestones are from the game itself, the week starting on Tuesday is from the original (`docs/calendar.md`).
//! Quests, numbers and rewards are made up.

use super::bazaar::Ware;
use super::goals::Goal;
use super::quests::day;
use super::{daily, totem};
use crate::luck;

/// From which thief level contracts are visible.
pub const LEVEL: i64 = 7;
pub const DAYS: usize = 7;
/// Tokens for the day's quests, from easy to hard.
pub const FAME: [i64; 3] = [10, 15, 20];
/// All the tokens of a week.
pub const MOST: i64 = (FAME[0] + FAME[1] + FAME[2]) * DAYS as i64;
/// Milestones: how many tokens are needed. Six days of quests are enough for the last one.
pub const MARKS: [i64; 5] = [40, 90, 150, 210, 270];

/// By a word from the name the game picks where the "Next" button leads: to raids, totem, upgrades, guild or maze.
const GOALS: [(Goal, &str); 12] = [
    (Goal::Raids, "PASS_DUNGEONS"), (Goal::Gold, "STEAL_GOLD"), (Goal::Stones, "STEAL_GEMS"), (Goal::Stars, "STARS"), (Goal::Flawless, "PERFECT_ATTACKS"),
    (Goal::Sober, "ATTACKS"), (Goal::Crystals, "ATTACK_CRYSTALS"), (Goal::Rituals, "RITUALS"), (Goal::Merged, "RITUAL_RATING"), (Goal::Upgrades, "UPGRADES"),
    (Goal::Donations, "GUILD_DONATIONS"), (Goal::Mazes, "MAZE"),
];

pub fn word(goal: Goal) -> &'static str {
    GOALS.iter().find(|(one, _)| *one == goal).map_or("", |(_, word)| word)
}

/// Number of the week and of its day, from zero. A week starts on Tuesday, a day together with the daily quests.
pub fn date(moment: f64) -> (i64, usize) {
    let days = day(moment) + 2; // day counting starts from Thursday
    (days.div_euclid(7), days.rem_euclid(7) as usize)
}

/// Quests for the week, by day. The same one repeats no sooner than two days later. The maze is only ever a hard quest.
pub fn draw(has_maze: bool, has_guild: bool) -> Vec<[Goal; 3]> {
    let mut goals: Vec<Goal> = GOALS.iter().map(|(goal, _)| *goal).filter(|goal| (*goal != Goal::Mazes || has_maze) && (*goal != Goal::Donations || has_guild)).collect();
    luck::shuffle(&mut goals);
    (0..DAYS).map(|day| {
        let mut today = [0, 1, 2].map(|tier| goals[(3 * day + tier) % goals.len()]);
        if let Some(place) = today.iter().position(|goal| *goal == Goal::Mazes) {
            today.swap(place, 2);
        }
        today
    }).collect()
}

/// The reward grows with thief level and is always a round number.
fn grown(level: i64, full: i64, step: i64) -> i64 {
    (full as f64 * daily::grown(level) / step as f64).ceil() as i64 * step
}

/// The reward for a daily quest.
pub fn reward(day: usize, tier: usize, level: i64) -> Ware {
    match (tier, day % 3) {
        (0, _) => Ware::Gold(grown(level, 25_000, 1000)),
        (1, 0) => Ware::Picks(3),
        (1, 1) => Ware::Tears(grown(level, 15, 5)),
        (1, _) => Ware::Emeralds(grown(level, 10, 5)),
        (_, 0) => Ware::Potion(totem::GOLD_POTION.into(), 1),
        (_, 1) => Ware::Orbs(3),
        _ => Ware::Potion(totem::SLOW_POTION.into(), 1),
    }
}

/// The reward at a milestone, counting from zero.
pub fn prize(mark: usize, level: i64) -> Ware {
    match mark {
        0 => Ware::Gold(grown(level, 60_000, 1000)),
        1 => Ware::Picks(10),
        2 => Ware::Emeralds(grown(level, 40, 5)),
        3 => Ware::Potion(totem::GANG_POTION.into(), 3),
        _ => Ware::Orbs(25),
    }
}
