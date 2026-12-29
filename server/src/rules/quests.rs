//! Daily quests: each gives a part of the maze key.

use super::totem;
use crate::clock::{DAY, HOUR};

pub const SLOTS: i64 = 3;
pub const PARTS: i64 = 3;
pub const PRICE: i64 = 80; // orbs for a new quest without waiting for morning
const DAWN: f64 = 2.0 * HOUR; // new ones appear at two a.m. Greenwich time
/// Lessons about quests, the Tree and the maze.
pub const LESSONS: [i64; 2] = [20, 21];

/// What a quest counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    Gold,
    Rating,
    Stones,
    Colour(i64),
    Dungeons,
    ThreeStars,
    Flawless,
}

pub struct Quest {
    pub id: &'static str,
    /// Quest kind in the game: the picture is chosen by it.
    pub icon: i64,
    pub goal: Goal,
    pub title: &'static str,
    /// How many are needed, the game writes itself under it.
    pub text: &'static str,
}

const fn quest(id: &'static str, icon: i64, goal: Goal, title: &'static str, text: &'static str) -> Quest {
    Quest { id, icon, goal, title, text }
}

pub const QUESTS: [Quest; 11] = [
    quest("GOLD_STEALER", 1, Goal::Gold, "@DAILY_QUESTS_TITLE_GOLD_STEALER", "Steal gold from other players."),
    quest("STONES_RATING_STEALER", 2, Goal::Rating, "@DAILY_QUESTS_TITLE_STONES_RATING_STEALER", "Steal gems from other players, their rating counts."),
    quest("STONES_STEALER", 3, Goal::Stones, "@DAILY_QUESTS_TITLE_STONES_STEALER", "Steal gems from other players."),
    quest("RED_STONES_STEALER", 4, Goal::Colour(totem::RED), "@DAILY_QUESTS_TITLE_RED_STONES_STEALER", "Steal red gems from other players."),
    quest("BLUE_STONES_STEALER", 5, Goal::Colour(totem::BLUE), "@DAILY_QUESTS_TITLE_BLUE_STONES_STEALER", "Steal blue gems from other players."),
    quest("PURPLE_STONES_STEALER", 6, Goal::Colour(totem::PURPLE), "@DAILY_QUESTS_TITLE_PURPLE_STONES_STEALER", "Steal purple gems from other players."),
    quest("YELLOW_STONES_STEALER", 7, Goal::Colour(totem::YELLOW), "@DAILY_QUESTS_TITLE_YELLOW_STONES_STEALER", "Steal yellow gems from other players."),
    quest("GREEN_STONES_STEALER", 8, Goal::Colour(totem::GREEN), "@DAILY_QUESTS_TITLE_GREEN_STONES_STEALER", "Steal green gems from other players."),
    quest("PASS_DUNGEONS", 10, Goal::Dungeons, "@DAILY_QUESTS_TITLE_PASS_DUNGEONS", "Beat other players' dungeons."),
    quest("COLLECT_3STARS", 11, Goal::ThreeStars, "@DAILY_QUESTS_TITLE_COLLECT_3STARS", "Beat other players' dungeons with 3 stars."),
    quest("PASS_DUNGEONS_FLAWLESSLY", 12, Goal::Flawless, "@DAILY_QUESTS_TITLE_PASS_DUNGEONS_FLAWLESSLY", "Beat other players' dungeons without a single death."),
];

pub fn quest_named(id: &str) -> Option<&'static Quest> {
    QUESTS.iter().find(|quest| quest.id == id)
}

/// How much a thief of this level and rating has to do.
pub fn need(goal: Goal, level: i64, rating: i64) -> i64 {
    match goal {
        Goal::Gold => 1000 * (10 + level),
        Goal::Rating => round(rating / 5).max(100),
        Goal::Stones => 3,
        Goal::Colour(_) => 1,
        Goal::Dungeons => 5,
        Goal::ThreeStars => 3,
        Goal::Flawless => 2,
    }
}

/// Keeps the first two digits.
pub fn round(value: i64) -> i64 {
    let step = 10_i64.pow(value.max(1).ilog10().saturating_sub(1));
    value / step * step
}

/// Day number: quests change with it.
pub fn day(moment: f64) -> i64 {
    ((moment - DAWN) / DAY).floor() as i64
}

/// When the next day starts.
pub fn morning(moment: f64) -> f64 {
    (day(moment) + 1) as f64 * DAY + DAWN
}
