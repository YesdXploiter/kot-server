//! Vault Heist: floor after floor you pick a chest, until you leave with the loot or wake the guard.
//!
//! Floors, prices and loot were taken from videos (`docs/events.md`). Chances are nowhere to be found, they are made up.

use super::{AD, colour, grown};
use crate::luck;
use crate::rules::bazaar::Ware;
use crate::rules::hall::UNIQUES;
use crate::rules::totem::REWARD_POTIONS;

pub const ROOMS: i64 = 15;
/// Green floors, from zero: better loot and no guards.
pub const SPECIAL: [i64; 3] = [2, 10, 14];
/// Feed the guard: more expensive each next time.
pub const FEED: [i64; 5] = [15, 20, 25, 60, 100];
/// Open the hidden floor and double what was found.
pub const HIDDEN: i64 = 10;
pub const DOUBLE: i64 = AD;
/// The hidden floor comes up instead of an ordinary one, but not at the very start and not at the very end.
const HIDDEN_ROOMS: std::ops::RangeInclusive<i64> = 4..=10;
const HIDDEN_CHANCE: f64 = 0.2;
const DOUBLE_CHANCE: f64 = 0.2;
const CHESTS: usize = 4;

pub fn feed(times: usize) -> i64 {
    FEED[times.min(FEED.len() - 1)]
}

pub fn is_hidden(room: i64) -> bool {
    HIDDEN_ROOMS.contains(&room) && !SPECIAL.contains(&room) && luck::chance(HIDDEN_CHANCE)
}
/// Whether doubling the reward of this floor is offered.
pub fn is_doubled() -> bool {
    luck::chance(DOUBLE_CHANCE)
}

/// The chests of a floor: on an ordinary one the guard has taken one. Which one the thief gets is decided right away.
pub fn chests(room: i64, level: i64, hidden: bool) -> (Vec<Option<Ware>>, usize) {
    let better = hidden || SPECIAL.contains(&room);
    let mut chests: Vec<Option<Ware>> = (0..CHESTS).map(|n| (better || n > 0).then(|| prize(room, level, hidden))).collect();
    if SPECIAL.contains(&room) && luck::chance(0.7) {
        chests[0] = Some(Ware::Unique(luck::between(1, UNIQUES), 1));
    }
    luck::shuffle(&mut chests);
    (chests, luck::below(CHESTS))
}

fn prize(room: i64, level: i64, hidden: bool) -> Ware {
    let floor = room as f64;
    let any = |counts: &[i64]| *luck::pick(counts).expect("there are rewards");
    let twice = |chance: f64| if luck::chance(if hidden { 0.6 } else { chance }) { 2.0 } else { 1.0 };
    let round = |count: f64| (count / 500.0).round() * 500.0;
    match luck::weighted(&[4.0, 2.5, 1.0, 1.5, 1.5, 0.8, 1.5, 1.0]) {
        0 => Ware::Gem { value: grown(round(2000.0 + 38.0 * floor * floor) * twice(0.35), level), colour: colour() },
        1 => Ware::Orbs([3, 5, 8, 15][luck::weighted(&[if hidden { 0.0 } else { 5.0 }, 2.0, 2.0, 0.7])]),
        2 => Ware::Gold(if luck::chance(0.4) { grown(20_000.0, level) } else { grown(3000.0 + 1000.0 * floor, level) }),
        3 => Ware::Tears(any(&[3, 8, 12, 17, 20, 30])),
        4 => Ware::Picks(any(&[5, 10])),
        5 => Ware::Emeralds(any(if hidden { &[15] } else { &[3, 6, 10] })),
        6 => Ware::Potion(REWARD_POTIONS[luck::below(REWARD_POTIONS.len())].into(), 1),
        _ => Ware::Artifact(luck::between(1, 3), 1 + room / 10),
    }
}

/// The same, twice as much.
pub fn doubled(ware: &Ware) -> Ware {
    let mut twice = ware.clone();
    if let Some(count) = twice.count() {
        *count *= 2;
    }
    twice
}
