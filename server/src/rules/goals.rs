//! What Thief Pass missions and contracts ask for: kinds of deeds, their names and how much must be done.
//!
//! The numbers are from Thief Pass missions in videos (`docs/numbers.md`), what is not visible there follows their pattern.

use serde::{Deserialize, Serialize};

use super::quests::round;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    Stones,
    Rituals,
    Gold,
    Crystals,
    Merged,
    Flawless,
    Stars,
    Mazes,
    Sober,
    Raids,
    Upgrades,
    Donations,
    GuildXp,
    Kept,
    Skulls,
    Returned,
    GlorySpent,
    GoldSpent,
}

impl Goal {
    pub fn title(self) -> &'static str {
        match self {
            Goal::Stones => "steal gems",
            Goal::Merged => "rating in rituals",
            Goal::Rituals => "complete rituals",
            Goal::Gold => "steal gold",
            Goal::Crystals => "experience crystals",
            Goal::Flawless => "flawless raids",
            Goal::Stars => "collect stars",
            Goal::Mazes => "complete the Maze",
            Goal::Sober => "raids without potions",
            Goal::Raids => "beat dungeons",
            Goal::Upgrades => "start upgrades",
            Goal::Donations => "help the guild",
            Goal::GuildXp => "guild experience",
            Goal::Kept => "save rating",
            Goal::Skulls => "collect skulls",
            Goal::Returned => "retrieve gems",
            Goal::GlorySpent => "spend honor",
            Goal::GoldSpent => "spend gold",
        }
    }

    /// How much is needed at this difficulty, from zero.
    pub fn need(self, tier: usize, level: i64, rating: i64) -> i64 {
        // Loot grows with thief level, and the video numbers are up to the ninth
        let grown = |full: i64| full + full * (level.max(9) - 9) / 18;
        match self {
            Goal::Stones => [2, 4, 8][tier],
            Goal::Merged => round(rating * [1, 2, 4][tier] / 8).max([50, 100, 200][tier]),
            Goal::Rituals => [1, 2, 3][tier],
            Goal::Gold => grown([50_000, 100_000, 250_000][tier]),
            Goal::Crystals => [5, 10, 25][tier],
            Goal::Flawless => [1, 2, 3][tier],
            Goal::Stars => [4, 7, 15][tier],
            Goal::Mazes => 1,
            Goal::Sober => [2, 4, 6][tier],
            Goal::Raids => [2, 5, 9][tier],
            Goal::Upgrades => [1, 2, 3][tier],
            Goal::Donations => [1, 2, 4][tier],
            Goal::GuildXp => [1500, 5000, 10_000][tier],
            Goal::Kept => round(rating * [2, 4, 7][tier] / 12).max(100),
            Goal::Skulls => [10, 25, 50][tier],
            Goal::Returned => [1, 2, 3][tier],
            Goal::GlorySpent => [12, 25, 50][tier],
            Goal::GoldSpent => grown([45_000, 90_000, 200_000][tier]),
        }
    }
}
