//! Thrones ("outfit" in the game's code) and artifacts for them. The table in `content/thrones.json` is from the wiki.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::rules;

#[derive(Deserialize)]
pub struct Throne {
    pub id: String,
    pub title: String,
    pub levels: Vec<Step>,
}

/// Throne level: the thief's health and percent bonuses to gold, to the chance to steal a gem and to the chance at the best gem.
#[derive(Deserialize)]
pub struct Step {
    pub health: i64,
    pub gold: i64,
    pub gem: i64,
    pub best: i64,
    pub price: i64,
    pub artifacts: BTreeMap<i64, i64>,
}

pub fn first() -> &'static Throne {
    &rules().thrones[0]
}

/// Winners' thrones, the best last: of the guild that won the Crown Arena and of the first in the last league. They are not crafted: they go
/// to the winner and pass on to the next one. In the table they come after the regular ones.
pub const CHAMPION: &str = "outfit_guild_king";
pub const KING: &str = "outfit_true_king";
pub const HONOURS: [&str; 2] = [CHAMPION, KING];

/// All steps of the regular thrones in a row: throne, level from zero, what it gives.
pub fn steps() -> impl Iterator<Item = (&'static str, i64, &'static Step)> {
    rules().thrones.iter().filter(|throne| !HONOURS.contains(&throne.id.as_str())).flat_map(|throne| throne.levels.iter().enumerate().map(|(n, step)| (throne.id.as_str(), n as i64, step)))
}

pub const GOLD_PER_ORB: i64 = 2000; // 10 000 gold for 5 orbs, as the server owner remembers
/// Artifact kinds. What is missing is bought with orbs (wiki).
pub const ARTIFACTS: [i64; 4] = [1, 2, 3, 4];
/// What the game calls them in the shop.
pub const CODES: [&str; 4] = ["COMMON", "UNCOMMON", "RARE", "LEGENDARY"];
pub const TITLES: [&str; 4] = ["common", "uncommon", "rare", "legendary"];
pub fn artifact_price(kind: i64) -> Option<i64> {
    [10, 35, 95, 295].get((kind - 1) as usize).copied().filter(|_| kind > 0)
}
