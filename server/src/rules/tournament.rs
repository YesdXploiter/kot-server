//! Weekend tournament: who does the most in 66 hours.
//!
//! Durations, level groups, the twelve tasks and the prizes of the lowest and highest groups are from the publisher's help and videos
//! (`docs/events.md`). Prizes of the middle groups and the consolation one are made up. There a group has thousands of thieves, while we have
//! dozens, so prize places are a share of the participants.

use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

use super::bazaar::Ware;
use crate::clock::{DAY, HOUR};
use crate::msg;
use crate::proto::Msg;

/// The level from which one is invited to the tournament.
pub const LEVEL: i64 = 5;
pub const LASTS: f64 = 66.0 * HOUR;
pub const WEEK: f64 = 7.0 * DAY;
const FIRST: f64 = DAY + 9.0 * HOUR; // Friday, 2 January 1970, 09:00 GMT

/// What points are given for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    Gold,
    Stones,
    Colour(i64),
    Flawless,
    Raids,
    Stars,
    /// The longest streak of three-star raids.
    ThreeStars,
    /// The longest streak of raids with a stolen gem.
    Streak,
}

pub struct Contest {
    pub id: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    /// Picture number in the game.
    pub picture: i64,
    pub goal: Goal,
}

const fn contest(id: &'static str, picture: i64, goal: Goal, title: &'static str, about: &'static str) -> Contest {
    Contest { id, title, about, picture, goal }
}
pub const CONTESTS: [Contest; 12] = [
    contest("gold", 1, Goal::Gold, "@CH_MONEY_GRABBERS_TITLE", "@CH_MONEY_GRABBERS_DESCRIPTION"),
    contest("stones", 2, Goal::Stones, "@CH_STONE_GRABBERS_TITLE", "@CH_STONE_GRABBERS_DESCRIPTION"),
    contest("flawless", 10, Goal::Flawless, "@CH_FLAWLESS_RAIDERS_TITLE", "@CH_FLAWLESS_RAIDERS_DESCRIPTION"),
    contest("red", 4, Goal::Colour(1), "@CH_RED_GEMS_THEFT_TITLE", "@CH_RED_GEMS_THEFT_DESCRIPTION"),
    contest("green", 6, Goal::Colour(3), "@CH_GREEN_GEMS_THEFT_TITLE", "@CH_GREEN_GEMS_THEFT_DESCRIPTION"),
    contest("blue", 5, Goal::Colour(2), "@CH_BLUE_GEMS_THEFT_TITLE", "@CH_BLUE_GEMS_THEFT_DESCRIPTION"),
    contest("yellow", 8, Goal::Colour(4), "@CH_YELLOW_GEMS_THEFT_TITLE", "@CH_YELLOW_GEMS_THEFT_DESCRIPTION"),
    contest("purple", 7, Goal::Colour(5), "@CH_PURPLE_GEMS_THEFT_TITLE", "@CH_PURPLE_GEMS_THEFT_DESCRIPTION"),
    contest("stars", 11, Goal::Stars, "@CH_TWINKLE_LITTLE_STAR_TITLE", "@CH_TWINKLE_LITTLE_STAR_DESCRIPTION"),
    contest("three_stars", 3, Goal::ThreeStars, "@CH_THREE_STARS_STREAK_TITLE", "@CH_THREE_STARS_STREAK_DESCRIPTION"),
    contest("streak", 12, Goal::Streak, "@CH_SHINY_STREAK_TITLE", "@CH_SHINY_STREAK_DESCRIPTION"),
    contest("raids", 13, Goal::Raids, "@CH_UNSTOPPABLE_RAIDERS_TITLE", "@CH_UNSTOPPABLE_RAIDERS_DESCRIPTION"),
];

pub fn contest_named(id: &str) -> Option<&'static Contest> {
    CONTESTS.iter().find(|contest| contest.id == id)
}

/// The last tournament started by this moment: the task and when it began. Over twelve weeks all tasks go by.
pub fn latest(moment: f64) -> (&'static Contest, f64) {
    let number = ((moment - FIRST) / WEEK).floor();
    let mut order: Vec<usize> = (0..CONTESTS.len()).collect();
    order.shuffle(&mut StdRng::seed_from_u64((number / 12.0).floor() as u64));
    (&CONTESTS[order[number.rem_euclid(12.0) as usize]], FIRST + number * WEEK)
}

pub const GROUPS: usize = 5;
/// Group: levels 1-10, 11-20, 21-30, 31-40 and higher.
pub fn group(level: i64) -> usize {
    ((level.max(1) - 1) / 10).min(GROUPS as i64 - 1) as usize
}
pub fn levels(group: usize) -> (i64, i64) {
    let first = group as i64 * 10 + 1;
    (first, if group + 1 < GROUPS { first + 9 } else { super::LEVEL_MOST })
}

const GEMS: [i64; GROUPS] = [30_000, 75_000, 150_000, 300_000, 600_000];
const ORBS: [i64; GROUPS] = [30, 50, 75, 100, 150];
const FEW_ORBS: [i64; GROUPS] = [15, 25, 35, 45, 60];
const GOLD: [i64; GROUPS] = [20_000, 30_000, 50_000, 75_000, 100_000];
/// Up to what share of participants each prize reaches. The last is the consolation one.
const SHARES: [f64; 5] = [0.03, 0.2, 0.5, 0.9, 1.0];

/// Captions of the prizes in the window.
const TITLES: [(&str, &str); 5] = [
    ("@CHALLENGE_GREEN_TITLE", "@CHALLENGE_GREEN_DESC"), ("@CH_REWARD_TITLE_2", "@CH_REWARD_DESCRIPTION_2"), ("@CH_REWARD_TITLE_3", "@CH_REWARD_DESCRIPTION_3"),
    ("@CH_REWARD_TITLE_4", "@CH_REWARD_DESCRIPTION_4"), ("@CH_REWARD_TITLE_5", "@CH_REWARD_DESCRIPTION_5"),
];

pub struct Prize {
    pub title: &'static str,
    pub about: &'static str,
    pub first: usize,
    pub last: usize,
    pub ware: Ware,
}

/// Prizes of a group with this many thieves.
pub fn prizes(group: usize, thieves: usize) -> Vec<Prize> {
    let wares = [
        Ware::Gem { value: GEMS[group], colour: 1 + group as i64 }, Ware::Orbs(ORBS[group]), Ware::Orbs(FEW_ORBS[group]), Ware::Gold(GOLD[group]), Ware::Gold(GOLD[group] / 4),
    ];
    let mut first = 1;
    wares.into_iter().zip(SHARES).zip(TITLES).map(|((ware, share), (title, about))| {
        let last = ((thieves as f64 * share).ceil() as usize).max(first);
        let prize = Prize { title, about, first, last, ware };
        first = last + 1;
        prize
    }).collect()
}

/// Tasks for the game's settings: it looks up the running, past and next tournaments in this list by name.
pub fn config() -> Vec<Msg> {
    CONTESTS.iter().map(|one| msg! { 1 => one.id, 2 => one.title, 3 => one.about, 4 => one.picture }).collect()
}
