//! Talented Architect: for a while lets two upgrades run at once and speeds them up. The bonus is the one set in the game itself,
//! the term and price are made up: in the original it was sold for money.

use crate::clock::DAY;
use crate::msg;
use crate::proto::Msg;

pub const ID: &str = "architect"; // purchase number
pub const TERM: f64 = 30.0 * DAY;
pub const ORBS: i64 = 300;
pub const HANDS: usize = 2; // how many upgrades of one sort run at once
pub const FASTER: f64 = 0.05;
const SPEED: i64 = 13; // bonus kind

/// The game reads the price from the text on the button. The gift is a costume for the first purchase.
pub fn config(gift: &str) -> Msg {
    let price = || msg! { 1 => 1, 2 => ID, 3 => format!("{ORBS}"), 4 => ORBS };
    msg! { 1 => (TERM * 1000.0) as i64, 2 => gift, 3 => price(), 5 => price(), 6 => vec![msg! { 1 => SPEED, 2 => FASTER, 3 => true }] }
}
