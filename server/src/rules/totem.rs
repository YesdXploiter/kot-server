//! Totem, ritual and gems.

use super::random_traps;
use crate::guild::Cost;
use crate::luck;
use crate::proto::Msg;

pub const RED: i64 = 1;
pub const BLUE: i64 = 2;
pub const GREEN: i64 = 3;
pub const YELLOW: i64 = 4;
pub const PURPLE: i64 = 5;
pub const COLOURS: [&str; 5] = ["red", "blue", "green", "yellow", "purple"];

pub const STORAGE: i64 = 9; // storage cells at once
pub const CELL_PRICES: [i64; 3] = [250, 250, 250]; // orbs for the locked ones (wiki)
pub const SELL_RATE: f64 = 2.0; // gold per unit of rating (wiki)
pub const GEM_MOST: i64 = 50_000_000; // three times the goal of the last league; numbers in the protocol are 32-bit
/// From which rating a gem gets the next shape.
pub const SHAPES: [i64; 9] = [300, 1000, 3000, 10000, 30000, 100_000, 300_000, 1_000_000, 2_147_483_647];

/// The largest gem shape the first totems accept, any after that. The first three are known, the rest are made up.
const LARGEST: [i64; 7] = [3, 3, 4, 5, 6, 7, 8];
/// Up to which thief level which gem rating is still good for a ritual (publisher's Q&A).
pub const WORTH_BY_LEVEL: [(i64, i64); 7] = [(5, 50_000), (10, 100_000), (15, 150_000), (20, 200_000), (25, 250_000), (30, 300_000), (100, 999_999)];

pub const FIRST_RITUAL: i64 = 30 * 60;
/// Teeth of the third totem and all further ones (screenshot from the wiki). The game draws no more than eight.
const TEETH: i64 = 7;
const MINUTES: [i64; 15] = [4, 30, 60, 90, 120, 180, 240, 300, 360, 420, 480, 540, 600, 660, 720];
/// Sockets of the first totems, three after that. They have this many eyes on the raid result screen: an extra gem crashes the game.
const SOCKETS: [i64; 3] = [1, 2, 2];
const BONUS: [f64; 3] = [2.0, 1.5, 1.2]; // how many times a ritual increases the sum of the gems, 1 after that (wiki)
pub const FREE_SPEED_UPS: i64 = 2; // the tutorial speeds up the first two rituals for free
pub const ORBS_PER_HOUR: i64 = 9;
pub const TOTEMS: i64 = MINUTES.len() as i64;

/// Potions: gem colour number - one potion (wiki). The game shows the name and description when a potion is drunk.
pub const POTIONS: [(i64, &str); 5] = [(1, DISARM_POTION), (2, GANG_POTION), (3, SLOW_POTION), (4, GOLD_POTION), (5, GHOST_POTION)];
/// The same potions in rewards and in the shop: there they are numbered from one in this order.
pub const REWARD_POTIONS: [&str; 5] = [GOLD_POTION, DISARM_POTION, GHOST_POTION, SLOW_POTION, GANG_POTION];
pub const GOLD_POTION: &str = "boost_gold";
pub const DISARM_POTION: &str = "boost_disable_trap";
pub const GANG_POTION: &str = "boost_clones";
pub const SLOW_POTION: &str = "boost_slowmo";
pub const GHOST_POTION: &str = "boost_master_replay";
pub const POTION_TEXTS: [(&str, &str, &str); 5] = [
    (GOLD_POTION, "@BOOST_GOLD", "@BOOST_GOLD_DESC"),
    (DISARM_POTION, "@BOOST_DISABLE_TRAP", "@BOOST_DISABLE_TRAP_DESC"),
    (GHOST_POTION, "@BOOST_MASTER_REPLAY", "@BOOST_MASTER_REPLAY_DESC"),
    (SLOW_POTION, "@BOOST_SLOWMO", "@BOOST_SLOWMO_DESC"),
    (GANG_POTION, "@BOOST_CLONES", "@BOOST_CLONES_DESC"),
];
pub const POTION_PRICE: i64 = 7;
pub const POTIONS_PER_RAID: usize = 3;

/// The totem of the dungeon with this number (from one). Past the last one described they are all the same.
pub struct Totem {
    pub level: i64,
    pub minutes: i64,
    /// Each finished ritual breaks one tooth; with no teeth it is time to move.
    pub teeth: i64,
    /// Sockets for gems. A ritual starts only when all are filled.
    pub sockets: i64,
    pub bonus: f64,
    /// The largest gem shape that fits here.
    pub largest: i64,
}

impl Totem {
    /// Whether a gem is good for a ritual of a thief of this level.
    pub fn takes(&self, worth: i64, level: i64) -> bool {
        shape(worth) <= self.largest && WORTH_BY_LEVEL.iter().find(|(last, _)| level <= *last).is_none_or(|(_, most)| worth <= *most)
    }
}

/// Shape of a gem with this rating, from one.
fn shape(worth: i64) -> i64 {
    1 + SHAPES.iter().filter(|limit| worth >= **limit).count() as i64
}

pub fn totem(level: i64) -> Totem {
    let level = level.clamp(1, TOTEMS);
    let n = level as usize - 1;
    Totem { level, minutes: MINUTES[n], teeth: (1 + 2 * level).min(TEETH), sockets: SOCKETS.get(n).copied().unwrap_or(3), bonus: BONUS.get(n).copied().unwrap_or(1.0),
            largest: LARGEST.get(n).copied().unwrap_or(SHAPES.len() as i64) }
}

/// Teeth break from the middle to the edges: middle, right, left (as in the original).
pub fn next_tooth(teeth: i64, broken: &[i64]) -> i64 {
    (0..teeth).filter(|n| !broken.contains(n)).min_by_key(|n| ((n - teeth / 2).abs(), -n)).unwrap_or(0)
}

/// Orbs for giving the totem all its teeth back and staying: each next time in the same dungeon costs twice as much (wiki).
pub const RESTORE_PRICES: [i64; 8] = [250, 500, 1000, 2000, 4000, 8000, 16000, 32000];
pub fn restore_price(done: i64) -> i64 {
    RESTORE_PRICES[(done.max(0) as usize).min(RESTORE_PRICES.len() - 1)]
}

pub fn potion_of(colour: i64) -> Option<&'static str> {
    POTIONS.iter().find(|(number, _)| *number == colour).map(|(_, name)| *name)
}

pub fn speed_up_price(seconds: f64, hour: i64) -> i64 {
    (hour as f64 * seconds.max(0.0) / 3600.0).ceil() as i64
}

/// Respin prices: of both the gem wheel and the artifact wheel (wiki).
pub const SPIN_PRICES: [i64; 11] = [5, 10, 20, 40, 80, 160, 320, 640, 1080, 2160, 4320];
pub fn spin_price(done: i64) -> i64 {
    SPIN_PRICES[(done.max(0) as usize).min(SPIN_PRICES.len() - 1)]
}

/// A wheel miss during one's own ritual: what percent of the other's gem goes to it after this many respins (wiki).
pub const MISS_SHARES: [i64; 10] = [5, 10, 20, 40, 55, 65, 72, 75, 78, 81];
pub fn miss_worth(value: i64, respins: i64) -> i64 {
    value * MISS_SHARES[(respins.max(0) as usize).min(MISS_SHARES.len() - 1)] / 100
}

/// Weight of each artifact kind on the wheel (wiki).
pub fn artifact_odds(level: i64) -> &'static [f64] {
    match totem(level) {
        totem if level <= 3 || totem.level <= 3 => &[0.45, 0.35, 0.20],
        totem if totem.minutes < 480 => &[0.40, 0.35, 0.20, 0.05],
        _ => &[0.35, 0.35, 0.20, 0.10],
    }
}

pub fn spin_artifact(level: i64) -> i64 {
    1 + luck::weighted(artifact_odds(level)) as i64
}

/// Seeing another dungeon instead of the offered one, in orbs.
pub const SKIP: i64 = 20;

/// When moving, a trap set is chosen: simple, master or random.
pub const TRAP_SETS: [i64; 3] = [1, 2, random_traps::SET];
/// How many homes an account stores: one per ready-made set.
pub const READY_SETS: usize = TRAP_SETS.len() - 1;
/// Prices of the ready-made sets, the simple one in gold and the master one in orbs, by dungeon number. The first five pairs and the last one
/// are from the original (`docs/numbers.md`), but only the thief level is known there, and we matched the dungeons. The rest are in between.
const SIMPLE_SET: [i64; TOTEMS as usize] = [2_500, 5_000, 7_500, 10_000, 12_500, 20_000, 30_000, 40_000, 50_000, 65_000, 80_000, 95_000, 95_000, 95_000, 95_000];
const MASTER_SET: [i64; TOTEMS as usize] = [40, 60, 80, 100, 120, 130, 140, 150, 150, 150, 150, 150, 150, 150, 150];
/// Set prices in the dungeon with this number: the game looks them up by set number, so the place before the first stays empty.
pub fn set_prices(level: i64) -> Vec<Msg> {
    std::iter::once(Msg::default()).chain(TRAP_SETS.map(|set| set_price(level, set).resources())).collect()
}
/// Price of a trap set in the dungeon with this number.
pub fn set_price(level: i64, set: i64) -> Cost {
    let n = (level.clamp(1, TOTEMS) - 1) as usize;
    match set {
        random_traps::SET => Cost::Emeralds(random_traps::OPENING),
        1 => Cost::Gold(SIMPLE_SET[n]),
        _ => Cost::Orbs(MASTER_SET[n]),
    }
}
