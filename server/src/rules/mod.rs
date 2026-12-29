//! Game rules: numbers, tables and everything that can be computed without knowing a single player.
//!
//! Big tables are in `content/*.json`, single numbers next to what they describe. "Wiki" in the notes is `docs/wiki.md`, "original" is
//! `docs/original.md`; the rest is made up.

pub mod architect;
pub mod bazaar;
pub mod blessings;
pub mod bots;
pub mod cards;
pub mod castle;
pub mod config;
pub mod contracts;
pub mod costumes;
pub mod daily;
pub mod dungeon;
pub mod events;
pub mod feast;
pub mod friends;
pub mod goals;
pub mod guild;
pub mod hall;
pub mod league;
pub mod maze;
pub mod missions;
pub mod pass;
pub mod quests;
pub mod race;
pub mod rare;
pub mod rush;
pub mod raid;
pub mod random_traps;
pub mod secret;
pub mod shop;
pub mod skins;
pub mod solo;
pub mod spells;
pub mod spinner;
pub mod stars;
pub mod stickers;
pub mod throne;
pub mod totem;
pub mod tournament;
pub mod trap_costumes;
pub mod traps;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicPtr, Ordering};

use serde::de::DeserializeOwned;
use sim::Home;

use crate::proto::Msg;

/// All parts of the tutorial. Bots passed it before ever meeting a real player.
pub const LESSONS: [i64; 16] = [1, 2, 3, 4, 6, 7, 8, 9, 12, 13, 15, 19, 23, 24, 25, 28];
/// What people report, by the game's numbers.
pub const REPORTS: [&str; 4] = ["@CHEAT_REPORT_UNBEATABLE_DUNGEON", "cheating in raids", "inappropriate name", "@CHEAT_REPORT_GUILD_NAME"];
pub const START_NAME: &str = "Thief";
pub const START_GOLD: i64 = 500;
pub const START_ORBS: i64 = 20;
pub const GOLD_MOST: i64 = 500_000; // there can be no more gold and tears than this (wiki); the "Greedy Thief" spell raises the gold limit
pub const ORBS_MOST: i64 = 1_000_000;
pub const TEARS_MOST: i64 = 200_000;
pub const LEVEL_MOST: i64 = 100;
pub const LEVEL_ORBS: i64 = 5; // for a new thief level (wiki)
pub const CRYSTAL_XP: i64 = 1;

/// XP to the next level. From the second to the ninth it was measured from videos (`docs/numbers.md`), after that we add the same as the
/// average there.
const XP: [i64; 9] = [20, 35, 63, 120, 190, 200, 235, 300, 355];
const XP_STEP: i64 = 50;
pub fn xp_needed(level: i64) -> Option<i64> {
    let known = XP.len() as i64;
    (1..=LEVEL_MOST).contains(&level).then(|| XP[(level.min(known) - 1) as usize] + XP_STEP * (level - known).max(0))
}

pub struct Rules {
    pub castle: castle::Castle,
    pub traps: Vec<traps::Trap>,
    pub thrones: Vec<throne::Throne>,
    pub missions: missions::Missions,
    pub leagues: league::Leagues,
    pub names: bots::Names,
    pub costumes: Vec<costumes::Costume>,
    pub lessons: dungeon::Lessons,
    pub levels: Vec<solo::Level>,
    /// Dungeons from the game, each with two trap sets.
    pub homes: Vec<Home>,
    pub maps: events::Maps,
    pub stickers: Vec<stickers::Sticker>,
    /// Game physics: the same numbers that are hardwired into the game itself. It treats missing ones as zeros, so we send all at once.
    pub physics: BTreeMap<u32, serde_json::Value>,
    /// The ready settings message for the phone.
    pub config: Msg,
}

static CURRENT: AtomicPtr<Rules> = AtomicPtr::new(std::ptr::null_mut());

/// The current rules. Old ones stay in memory after `load`, so the reference is good forever.
pub fn rules() -> &'static Rules {
    // SAFETY: the pointer is either null or obtained from Box::leak and never freed.
    unsafe { CURRENT.load(Ordering::Acquire).as_ref() }.expect("the rules are not loaded yet")
}

/// Reads `content`, and in place of any of its tables the owner's own one, if there is one. On error the previous rules remain.
pub fn load(content: &Path, own: &Path) -> Result<(), String> {
    fn read<T: DeserializeOwned>(folders: [&Path; 2], name: &str) -> Result<T, String> {
        let [path, own] = folders.map(|folder| folder.join(name).with_extension("json"));
        let path = if own.exists() { own } else { path };
        let text = std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
    }
    let mut rules = Rules {
        castle: read([content, own], "castle")?,
        traps: read([content, own], "traps")?,
        thrones: read([content, own], "thrones")?,
        missions: read([content, own], "missions")?,
        leagues: read([content, own], "leagues")?,
        names: read([content, own], "names")?,
        costumes: read([content, own], "costumes")?,
        lessons: read([content, own], "lessons")?,
        levels: read([content, own], "levels")?,
        homes: read([content, own], "homes")?,
        maps: read([content, own], "maps")?,
        stickers: read([content, own], "stickers")?,
        physics: read([content, own], "physics")?,
        config: Msg::default(),
    };
    if rules.levels.len() < solo::MAPS.len() * solo::ON_MAP || rules.homes.len() <= dungeon::ROOMS_REMEMBERED + 1 {
        return Err("there are not enough levels or dungeons in content".into());
    }
    rules.castle.check()?;
    if rules.lessons.second.is_empty() || !rules.lessons.second.iter().all(|second| rules.homes.iter().any(|home| home.number == *second)) {
        return Err("content/lessons.json: the second dungeons are not in homes.json".into());
    }
    if let Some(home) = rules.homes.iter().find(|home| home.sets.len() != totem::READY_SETS || home.sets.iter().any(Vec::is_empty)) {
        return Err(format!("dungeon {} in content lacks some trap sets", home.number));
    }
    if let Some(trap) = rules.homes.iter().flat_map(|home| home.sets.iter().flatten()).find_map(|plan| plan.dungeon.impossible()) {
        return Err(format!("a trap in content that the editor would not allow: {trap:?}"));
    }
    rules.config = config::build(&rules);
    CURRENT.store(Box::leak(Box::new(rules)), Ordering::Release);
    Ok(())
}
