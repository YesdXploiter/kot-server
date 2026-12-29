//! Catacombs: a run through a chain of rooms from checkpoint to checkpoint, until the saw catches up.
//!
//! Skulls, chests, healing and prices are from `docs/events.md`. It has no damage or chances: trap strength, saw speed and skull shares were
//! tuned, and chest chances give as many dice as came out in two full runs from videos.

use serde::Deserialize;

use super::{AD, grown};
use crate::luck;
use crate::rules::bazaar::Ware;
use crate::rules::hall::UNIQUES;
use crate::rules::rules;
use crate::rules::totem::REWARD_POTIONS;

pub const MARKS: i64 = 21;
/// Health is the same for everyone. This share is restored past a checkpoint, and the other is lost for quitting in the middle of a run.
pub const HEALTH: i64 = 150;
pub const HEAL: f64 = 0.8;
pub const ESCAPE: f64 = 0.1;
/// This many skulls of one colour in a chest, and this many ms of thinking past a checkpoint.
pub const SKULLS: i64 = 5;
pub const PAUSE: i64 = 10_000;

/// A room from `content/maps.json`: traps and places where a skull can lie.
#[derive(Deserialize)]
pub struct Room {
    pub room: Vec<String>,
    pub traps: Vec<Vec<i32>>,
    pub spots: Vec<[i64; 2]>,
}

/// Revive: in the game the first time is for an ad.
pub fn revive(times: i64) -> i64 {
    if times == 0 { AD } else { 5 + 5 * times }
}

pub fn traps(mark: i64) -> i64 {
    1 + mark
}

/// Rooms up to the next checkpoint: the further, the more of them and the harder. Indices in the table.
pub fn section(mark: i64) -> Vec<usize> {
    let all = rules().maps.rooms.len();
    let place = |share: f64| (all as f64 * (0.8 * mark as f64 / MARKS as f64 + share)) as usize;
    let near: Vec<usize> = (place(0.0)..place(0.2).min(all)).collect();
    luck::sample(&near, (3 + mark / 8) as usize)
}

/// Skulls of a room: place and colour. Rare ones come up more often near the end.
pub fn skulls(room: &Room, mark: i64) -> Vec<([i64; 2], i64)> {
    let mark = mark as f64;
    let kinds = [10.0, 3.0 + 0.2 * mark, 0.5 + 0.12 * mark, 0.2 + 0.1 * mark];
    luck::sample(&room.spots, 4).into_iter().map(|spot| (spot, 1 + luck::weighted(&kinds) as i64)).collect()
}

/// Saw speed in metres per second, by checkpoint, and in how many seconds it accelerates. A metre is a hundred points, a thief runs about two.
pub const SAW: [(i64, f64); 5] = [(0, 0.5), (5, 0.6), (10, 0.7), (15, 0.8), (18, 0.9)];
pub const SAW_WAKES: f64 = 3.0;

/// What is in a chest of this colour, from one: dice and, if there are none, an item.
pub fn open(kind: i64, thief: i64) -> (i64, Option<Ware>) {
    let any = |counts: &[i64]| *luck::pick(counts).expect("there are bones");
    let bones: (f64, &[i64]) = match kind {
        1 => (0.35, &[2, 3]),
        2 => (0.3, &[4, 6, 8]),
        3 => (0.15, &[10, 30, 50]),
        _ => (0.7, &[80, 130]),
    };
    if luck::chance(bones.0) {
        return (any(bones.1), None);
    }
    let potion = || Ware::Potion(REWARD_POTIONS[luck::below(REWARD_POTIONS.len())].into(), 1);
    let ware = match (kind, luck::below(5)) {
        (1, 0..=1) => Ware::Gold(grown(1400.0, thief)),
        (1, 2) => Ware::Tears(3),
        (1, 3) => Ware::Emeralds(3),
        (1, _) => Ware::Picks(4),
        (2, 0) => Ware::Gold(grown(1400.0, thief)),
        (2, 1) => Ware::Tears(12),
        (2, 2) => Ware::Orbs(1),
        (2 | 3, 3) => potion(),
        (2, _) | (3, 2) => Ware::Artifact(3, 1),
        (3, 0) => Ware::Emeralds(30),
        (3, 1) => Ware::Orbs(2),
        (3, _) => Ware::Unique(luck::between(1, UNIQUES), 1),
        _ => Ware::Orbs(luck::between(5, 8)),
    };
    (0, Some(ware))
}
