//! "Lock Breaker Cards": while a card is active, more lock picks fit and they accumulate faster.

use super::rush;
use crate::account::Account;
use crate::clock::now;
use crate::msg;
use crate::proto::Msg;
use crate::rules::cards::{CARDS, Card, TERM, card};
use crate::rules::rush::Cut;

pub fn price(me: &Account, card: &Card) -> i64 {
    rush::price(me, Cut::Card, card.orbs)
}

/// Buys a card. While it is active, the game does not offer a second one like it.
pub fn buy(me: &mut Account, id: &str) -> bool {
    let sold = !me.cards.contains_key(id) && card(id).is_some_and(|card| me.pay_orbs(price(me, card)));
    if sold {
        set(me, id, TERM);
    }
    sold
}

/// The card is active for this many seconds, counting from this moment.
pub fn set(me: &mut Account, id: &str, lasts: f64) {
    me.settle_stocks();
    me.cards.insert(id.into(), now() + lasts);
    settle(me);
}

/// Removes expired cards. What was accumulated with them above the usual limit stays.
pub fn settle(me: &mut Account) {
    let over = |me: &Account| me.cards.iter().filter(|(_, until)| **until <= now()).min_by(|one, other| one.1.total_cmp(other.1)).map(|(id, until)| (id.clone(), *until));
    while let Some((id, until)) = over(me) {
        me.settle_picks(until, |me| {
            me.cards.remove(&id);
        });
    }
}

/// 1 number, 2 whether active, 3 bonuses, 4 how many ms are left, 5 price, 6 kind, 7 name, 8 for how long it is sold.
pub fn message(me: &Account) -> Msg {
    let cards = CARDS.iter().map(|card| {
        let left = me.cards.get(card.id).map_or(0.0, |until| (until - now()).max(0.0));
        msg! { 1 => card.id, 2 => left > 0.0, 3 => card.boosts(), 4 => (left * 1000.0) as i64, 5 => card.price(price(me, card)), 6 => card.look, 7 => card.title, 8 => (TERM * 1000.0) as i64 }
    });
    msg! { 1 => cards.collect::<Vec<_>>() }
}
