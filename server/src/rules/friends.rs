//! Friends: tokens and a gift for them. The game itself knows how many tokens are needed (10), the other numbers are made up.

use crate::clock::DAY;

pub const MOST: usize = 50; // friends and sent requests together
pub const EVERY: f64 = DAY; // each friend can be sent a token once a day
pub const TOKENS: i64 = 10; // a gift for this many received
pub const GIFT_ORBS: i64 = 10;
pub fn gift_gold(level: i64) -> i64 {
    500 * level
}
