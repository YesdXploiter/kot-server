//! The daily wheel of fortune. The client itself picks the sector, by the chances from the server: that is how its protocol works.

use super::{answer, bazaar, ok, user};
use crate::account::Account;
use crate::clock::now;
use crate::msg;
use crate::proto::Msg;
use crate::rules::bazaar::Ware;
use crate::rules::spinner::{self as spec, EVERY, LEVEL, PRICES};
use crate::world::World;

const WAITS: i64 = 2;
const READY: i64 = 3;
const FOR_ORBS: i64 = 2; // price kind, and 1 is for money
const COLOURS: [&str; 5] = ["#7B5BD6", "#F2B33D", "#E0503C", "#4FA3E0", "#59B36A"];

/// How many attempts have already been spent today.
pub fn spent(me: &Account) -> usize {
    if now() - me.spinner.at < EVERY { me.spinner.spent } else { 0 }
}

/// The price of the next attempt. `None`: that is all for today.
pub fn price(me: &Account) -> Option<i64> {
    PRICES.get(spent(me)).copied().filter(|_| me.level >= LEVEL)
}

/// Pays for an attempt. A paid one waits until the wheel is spun.
pub fn pay(me: &mut Account) -> bool {
    let Some(price) = price(me) else { return false };
    me.spinner.paid = me.spinner.paid || price == 0 || me.pay_orbs(price);
    me.spinner.paid
}

/// Spends a paid attempt and gives this sector's prize.
pub fn take(me: &mut Account, place: usize) -> Option<Ware> {
    if !is_paid(me) {
        return None;
    }
    let prize = spec::wheel(me.level).into_iter().nth(place)?.prize;
    let spent = spent(me);
    me.spinner.at = if spent == 0 { now() } else { me.spinner.at };
    (me.spinner.spent, me.spinner.paid) = (spent + 1, false);
    bazaar::give(me, &prize);
    Some(prize)
}

fn is_paid(me: &Account) -> bool {
    price(me).is_some_and(|price| price == 0 || me.spinner.paid)
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 state, 2 in how many ms new attempts come, 4 how many are left, 6 wheel {1 attempt number, 2 free, 3 name, 4 sectors {1 which, 2 chance,
/// 3 colour, 4 prize}, 5 price {1 kind, 4 how much}}, 7, 10 and 11 the client sends back with the sector that came up, 9 free.
pub fn message(me: &Account) -> Option<Msg> {
    if me.level < LEVEL {
        return None;
    }
    let (spent, price, free) = (spent(me), price(me), is_paid(me));
    let sectors = spec::wheel(me.level).iter().enumerate().map(|(n, sector)| {
        msg! { 1 => n.to_string(), 2 => sector.chance as f64, 3 => COLOURS[n % COLOURS.len()], 4 => bazaar::reward(&sector.prize) }
    }).collect::<Vec<_>>();
    let cost = msg! { 1 => FOR_ORBS, 2 => "", 3 => "", 4 => price.unwrap_or(0) };
    let left = ((me.spinner.at + EVERY - now()).max(0.0) * 1000.0) as i64;
    Some(msg! {
        1 => if price.is_some() { READY } else { WAITS }, 2 => left, 4 => PRICES.len() - spent,
        6 => msg! { 1 => spent + 1, 2 => free, 3 => "daily", 4 => sectors, 5 => cost }, 7 => "", 8 => left, 9 => free, 10 => "", 11 => "",
    })
}

pub fn show(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    msg! { answer::SPINNER => crate::proto::Maybe(message(me)) }
}

/// An attempt for orbs: the client spins the wheel right after the reply.
pub fn buy(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    if pay(me) { ok() } else { msg! { answer::OK => Msg::default(), answer::FRESH => true } }
}

/// The client shows the prize window itself, and after it draws the wheel from the player record.
pub fn claim(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    if let Ok(place) = ask.sub(156).text(3).parse() {
        take(me, place);
    }
    user::fresh(world, me)
}
