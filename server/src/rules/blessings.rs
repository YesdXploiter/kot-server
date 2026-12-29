//! Blessing of Thieves: each of three gods helps in raids, and the more often they have helped, the stronger.
//!
//! The gods, their help and the costume given for maxing out are from the game itself. Levels, percentages and duration are from videos
//! (`docs/numbers.md`): the first, third and last levels are visible there, the ones between are calculated. Rest and price are made up.

/// Numbers in the protocol.
#[derive(Clone, Copy, PartialEq)]
pub enum God {
    /// Spherus: chance to steal a gem.
    Chance = 1,
    /// Invincius: gold.
    Gold = 2,
    /// Totemius: rating of stolen gems.
    Rating = 3,
}
pub const GODS: [God; 3] = [God::Chance, God::Gold, God::Rating];

const LEVELS: i64 = 24;
/// How long the help lasts: five minutes at the first levels, twenty-five at the last.
pub fn lasts(level: i64) -> f64 {
    60.0 * (level + 1).max(5) as f64
}
/// How long a god rests after helping.
const PAUSE: f64 = 1500.0;
/// How long after the start they will help again.
pub fn rests(level: i64) -> f64 {
    lasts(level) + PAUSE
}
/// Help right away, orbs.
pub const PRICE: i64 = 10;
/// How many times a god must help to rise from this level: two from the first, three from the third.
const fn need(level: i64) -> i64 {
    2 + level / 3
}
/// That many times, and the god is at the last level.
pub const MOST: i64 = {
    let (mut level, mut all) = (1, 0);
    while level < LEVELS {
        all += need(level);
        level += 1;
    }
    all
};

/// The level of one who has helped `got` times, and how much is done and needed until the next.
pub fn level(got: i64) -> (i64, i64, i64) {
    let mut left = got;
    for level in 1..LEVELS {
        if left < need(level) {
            return (level, left, need(level));
        }
        left -= need(level);
    }
    (LEVELS, need(LEVELS - 1), need(LEVELS - 1))
}

/// The help at this level, percent, the same for all gods.
pub fn percent(level: i64) -> i64 {
    6 + level
}

pub fn title(god: God) -> &'static str {
    match god {
        God::Chance => "@CHARACTER_ORBEUSEUS_LEAGUE",
        God::Gold => "@CHARACTER_INVINSIUS_LEAGUE",
        God::Rating => "@CHARACTER_TOTEMIUS_LEAGUE",
    }
}

/// The costume for the last level.
pub fn costume(god: God) -> &'static str {
    match god {
        God::Chance => "orbeusus",
        God::Gold => "invinsius",
        God::Rating => "totemius",
    }
}
