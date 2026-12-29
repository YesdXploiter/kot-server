//! Solo levels and gem mines on the maps.

use serde::Deserialize;
use sim::Dungeon;

use super::dungeon::{self, CRYSTAL, DOOR, SAW, TOTEM};
use super::{raid, rules};
use crate::luck;
use crate::msg;
use crate::proto::{Msg, Value};

/// Map themes in order: desert, meadows, ghost town, forest, lava, ice, castle (wiki).
pub const MAPS: [i64; 7] = [1, 2, 3, 4, 5, 6, 7];
pub const ON_MAP: usize = 16; // exactly this many places on a map; otherwise it will not be built

#[derive(Deserialize)]
pub struct Level {
    pub room: Vec<String>,
    pub door: Vec<i32>,
    pub totem: Vec<i32>,
    pub saws: Vec<Vec<i32>>,
    pub traps: Vec<Vec<i32>>,
    pub crystals: Vec<Vec<i32>>,
    /// Ghost's route.
    pub way: Vec<i32>,
}

impl Level {
    pub fn dungeon(&self) -> Dungeon {
        let named = |kind: i64, spot: &Vec<i32>| [vec![kind as i32], spot.clone()].concat();
        let mut objects = vec![named(DOOR, &self.door), named(TOTEM, &self.totem)];
        objects.extend(self.saws.iter().map(|saw| named(SAW, saw)));
        objects.extend(self.traps.iter().cloned());
        objects.extend(self.crystals.iter().map(|spot| named(CRYSTAL, spot)));
        Dungeon { room: self.room.clone(), objects, way: vec![] }
    }
}

pub fn count() -> i64 {
    rules().levels.len() as i64
}

pub fn level(number: i64) -> &'static Level {
    &rules().levels[number as usize - 1]
}

/// How much gold in total can be taken from a level for this many stars.
pub fn gold(number: i64, stars: i64) -> i64 {
    ((500 + 150 * (number - 1)) as f64 * raid::star_share(stars)) as i64
}

/// The answer about a level's dungeon: the chest holds the gold not yet taken, crystals collected earlier are absent.
pub fn place(number: i64, stars: i64, taken: &[i64]) -> Msg {
    let (home, look) = (level(number).dungeon(), (number as usize - 1) / ON_MAP);
    let traps = dungeon::trap_levels(&home.objects, |_| look as i64);
    let mut room = dungeon::message(&home).with(3, MAPS[look]);
    if let Some(Value::List(things)) = room.0.get_mut(&1) {
        things.retain(|thing| !matches!(thing, Value::Msg(thing) if taken.contains(&thing.int(4).unwrap_or(-1))));
    }
    msg! { 1 => number.to_string(), 2 => gold(number, 3) - gold(number, stars), 4 => 0, 5 => room, 6 => false,
           7 => format!("@LEVEL_X({number})"), 10 => 1, 20 => traps, 21 => 0, 22 => 0, 25 => false }
}

/// Mine: which map it is on, the thief level it unlocks at, how many hours it mines and the gem rating from and to (wiki).
pub struct Mine {
    pub number: i64,
    pub level: i64,
    pub hours: f64,
    pub least: f64,
    pub most: f64,
}
const fn mine_row(number: i64, level: i64, hours: f64, least: f64, most: f64) -> Mine {
    Mine { number, level, hours, least, most }
}
pub const MINES: [Mine; 7] = [
    mine_row(1, 2, 1.5, 100.0, 150.0), mine_row(2, 3, 3.5, 300.0, 400.0), mine_row(3, 4, 7.0, 500.0, 780.0),
    mine_row(4, 5, 12.0, 1005.0, 1495.0), mine_row(5, 6, 24.0, 2020.0, 2495.0), mine_row(6, 7, 36.0, 3085.0, 3455.0),
    mine_row(7, 8, 38.0, 3890.0, 4865.0),
];

pub fn mine(number: i64) -> Option<&'static Mine> {
    MINES.iter().find(|mine| mine.number == number)
}

impl Mine {
    /// Gem rating and colour are known in advance: the game shows them when speeding up. The lower bound grows with thief level.
    pub fn gem(&self, level: i64) -> (i64, i64) {
        let least = self.least + (self.most - self.least) * (0.1 * (level - self.level).max(0) as f64).min(0.9);
        (luck::uniform(least, self.most).round() as i64, luck::between(1, 5))
    }
}
