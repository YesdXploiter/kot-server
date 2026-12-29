//! Traps: damage, prices and upgrade times by level from zero.

use serde::Deserialize;

use super::rules;
use crate::guild::Cost;

const TEARS: i64 = 100; // for the first such level, each next one costs ten more (wiki)

#[derive(Deserialize)]
pub struct Trap {
    pub kind: i64,
    pub title: String,
    pub damage: Vec<i64>,
    /// Levels paid for with gold. Further ones are paid with tears.
    pub gold: Vec<i64>,
    pub seconds: Vec<i64>,
}

impl Trap {
    /// How much a level costs, from zero.
    pub fn price(&self, level: usize) -> Option<Cost> {
        let paid = |gold: &i64| Cost::Gold(*gold);
        self.gold.get(level).map(paid).or_else(|| (level < self.damage.len()).then(|| Cost::Tears(TEARS + 10 * (level - self.gold.len()) as i64)))
    }
}

pub fn trap(kind: i64) -> Option<&'static Trap> {
    rules().traps.iter().find(|trap| trap.kind == kind)
}

pub fn is_trap(kind: i64) -> bool {
    trap(kind).is_some()
}

pub fn damage(kind: i64, level: i64) -> i64 {
    trap(kind).and_then(|trap| trap.damage.get(level.max(0) as usize).or(trap.damage.last())).copied().unwrap_or(0)
}
