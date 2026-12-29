//! Living Totem: dungeon after dungeon until you leave with the Runes or die.
//!
//! Rules and numbers are from videos (`docs/events.md`); only the first dungeons are visible there, the rest is made up.

use sim::Dungeon;

use super::{colour, grown};
use crate::luck;
use crate::rules::bazaar::Ware;
use crate::rules::dungeon;
use crate::rules::totem::REWARD_POTIONS;

pub const FLOORS: i64 = 25;
/// Health is the same for everyone and fresh in every dungeon.
pub const HEALTH: i64 = 150;
/// Take another dungeon and keep playing after a death: more expensive each time.
pub const SKIP: [i64; 4] = [5, 10, 15, 20];
pub const GO_ON: [i64; 5] = [5, 10, 20, 35, 50];
const TRAPS_MOST: i64 = 20;
const SPREAD: usize = 12; // how many dungeons of neighbouring difficulty we choose from, in both directions

pub fn price(prices: &[i64], times: i64) -> i64 {
    prices[(times.max(0) as usize).min(prices.len() - 1)]
}

/// Runes for three stars: 34 in the first dungeon, 37 in the second, 49-51 in the third, 72-79 in the fourth and fifth. Dungeons are counted
/// from zero.
pub fn runes(floor: i64) -> i64 {
    ((31.0 + 10.5 * floor as f64) * luck::uniform(0.92, 1.12)) as i64
}

/// Level of all traps. A level nine thief was seen with 9 to 14 in the first five dungeons.
pub fn traps(floor: i64, thief: i64) -> i64 {
    (thief + luck::between(floor / 3, floor + 1)).clamp(1, TRAPS_MOST)
}

/// Dungeon by order: the further, the harder.
pub fn place(floor: i64, thief: i64, last: &[Vec<String>]) -> Dungeon {
    let mut all: Vec<_> = dungeon::plans().map(|(_, _, plan)| plan).filter(|plan| !last.contains(&plan.dungeon.room)).collect();
    all.sort_by(|a, b| a.difficulty.total_cmp(&b.difficulty));
    let hardest = (0.4 + thief as f64 / 60.0).min(1.0);
    let middle = (all.len() as f64 * hardest * (floor + 1) as f64 / FLOORS as f64) as usize;
    let near = &all[middle.saturating_sub(SPREAD).min(all.len() - 1)..(middle + SPREAD).min(all.len())];
    luck::pick(near).expect("there are many layouts").dungeon.clone()
}

/// A random reward from the chest on top of the runes.
pub fn prize(floor: i64, thief: i64) -> Ware {
    let some = |base: f64| base * (1.0 + 0.15 * floor as f64) * luck::uniform(0.7, 1.3);
    let few = |base| (some(base).round() as i64).max(1);
    match luck::weighted(&[3.0, 2.0, 1.5, 1.5, 1.0, 1.0, 1.0]) {
        0 => Ware::Gold(grown((some(20.0)).round() * 100.0, thief)),
        1 => Ware::Picks(few(3.0)),
        2 => Ware::Tears(few(3.0)),
        3 => Ware::Emeralds(few(2.0)),
        4 => Ware::Orbs(few(1.5)),
        5 => Ware::Potion(REWARD_POTIONS[luck::below(REWARD_POTIONS.len())].into(), 1),
        _ => Ware::Gem { value: grown((some(10.0)).round() * 100.0, thief), colour: colour() },
    }
}
