//! Lock Breaker Cards: for 30 days they multiply the pick limit and the rate at which picks accumulate. Multipliers and term are from the
//! original (`docs/numbers.md`, section 1). The price in orbs is made up: there the cards were sold for money.

use crate::clock::DAY;
use crate::msg;
use crate::proto::Msg;

pub struct Card {
    pub id: &'static str, // purchase number
    pub times: i64,
    pub orbs: i64,
    /// Card kind in the game, the picture depends on it.
    pub look: i64,
    pub title: &'static str,
}
pub const CARDS: [Card; 2] = [Card { id: "silver_card", times: 2, orbs: 250, look: 2, title: "@STRING_KEY_CARDS_CHEAP_TITLE" }, Card { id: "golden_card", times: 8, orbs: 1000, look: 1, title: "@STRING_KEY_CARDS_EXPENSIVE_TITLE" }];
pub const TERM: f64 = 30.0 * DAY;
/// Bonus kinds: limit and speed.
const BOOSTS: [i64; 2] = [16, 17];

pub fn card(id: &str) -> Option<&'static Card> {
    CARDS.iter().find(|card| card.id == id)
}

impl Card {
    pub fn boosts(&self) -> Vec<Msg> {
        BOOSTS.iter().map(|kind| msg! { 1 => *kind, 2 => self.times as f64, 3 => false }).collect()
    }
    /// The game reads the price from the text on the button.
    pub fn price(&self, orbs: i64) -> Msg {
        msg! { 1 => 1, 2 => self.id, 3 => orbs.to_string(), 4 => orbs }
    }
}

/// `price`: how much a card costs now.
pub fn config(price: impl Fn(i64) -> i64) -> Msg {
    msg! { 1 => true, 2 => CARDS.iter().map(|card| msg! { 1 => card.id, 2 => "", 3 => "", 4 => card.boosts(), 5 => (TERM * 1000.0) as i64, 6 => card.price(price(card.orbs)) }).collect::<Vec<_>>() }
}
