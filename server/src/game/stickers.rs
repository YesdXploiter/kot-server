//! Door stickers: door cells, rotation, buying stickers and places for them.

use super::answer;
use crate::account::{Account, Stickers, Stuck};
use crate::guild::Cost;
use crate::msg;
use crate::proto::Msg;
use crate::rules::stickers::{self as spec, slot_price, sticker};
use crate::world::World;

// What to do with a sticker
const PUT: i64 = 1;
const TURN: i64 = 2;
const TAKE_OFF: i64 = 3;
const BUY: i64 = 4;
const BUY_SLOT: i64 = 5;
const DONE: i64 = 1;
const FAILED: i64 = 2;
// Parcels
const STICKER: i64 = 73;
const SLOT: i64 = 74;

/// Puts on a new sticker or moves an already placed one from place `from`.
pub fn put(me: &mut Account, id: &str, from: Option<(i64, i64)>, to: (i64, i64)) -> bool {
    if let Some(from) = from {
        return me.stickers.stuck.iter_mut().find(|one| one.id == id && one.at == from).map(|one| one.at = to).is_some();
    }
    let fits = me.stickers.free(id) > 0 && me.stickers.stuck.len() < me.stickers.slots as usize && me.stickers.stuck.iter().all(|one| one.at != to);
    if fits {
        me.stickers.stuck.push(Stuck { id: id.into(), at: to, turn: 0.0 });
    }
    fits
}

pub fn turn(me: &mut Account, id: &str, at: (i64, i64), turn: f64) -> bool {
    me.stickers.stuck.iter_mut().find(|one| one.id == id && one.at == at).map(|one| one.turn = turn).is_some()
}

pub fn buy(me: &mut Account, id: &str) -> bool {
    let bought = sticker(id).is_some_and(|one| me.pay(one.price));
    if bought {
        *me.stickers.own.entry(id.into()).or_default() += 1;
    }
    bought
}

pub fn buy_slot(me: &mut Account) -> bool {
    let bought = slot_price(me.stickers.slots).is_some_and(|price| me.pay_orbs(price));
    me.stickers.slots += i64::from(bought);
    bought
}

// --- requests --------------------------------------------------------------------------------------------------------
pub fn orbs(price: i64) -> Msg {
    price_of(Cost::Orbs(price))
}

/// 2 how much, 3 of what.
fn price_of(cost: Cost) -> Msg {
    let (count, money) = match cost {
        Cost::Gold(gold) => (gold, 1),
        Cost::Orbs(orbs) => (orbs, 2),
        Cost::Tears(tears) => (tears, 3),
        Cost::Emeralds(emeralds) => (emeralds, 4),
        Cost::Artifact(..) => unreachable!("stickers are not sold for items"),
    };
    msg! { 1 => 1, 2 => count, 3 => money }
}

/// 1 own stickers except those on the door, 2 how many can be put on, 3 placed ones, 4 price of the next place.
pub fn message(me: &Account) -> Msg {
    let own = me.stickers.own.keys().map(|id| msg! { 1 => id, 2 => me.stickers.free(id) }).collect::<Vec<_>>();
    let stuck = me.stickers.stuck.iter().map(|one| msg! { 1 => one.at.0, 2 => one.at.1, 3 => one.turn, 4 => &one.id }).collect::<Vec<_>>();
    msg! { 1 => own, 2 => me.stickers.slots, 3 => stuck, 4 => orbs(slot_price(me.stickers.slots).unwrap_or(0)) }
}

/// Another's door: the same fields, but in a different order.
pub fn door(stickers: &Stickers) -> Msg {
    msg! { 1 => stickers.stuck.iter().map(|one| msg! { 1 => one.at.0, 2 => one.at.1, 3 => &one.id, 4 => one.turn }).collect::<Vec<_>>(), 2 => stickers.slots }
}

/// 1 what to do, 4 sticker, 2 and 3 where it is now (absent if taken from the set), 8 and 6 where to put it, 5 rotation. The client deducts the
/// money itself, and shows the purchase when it receives a parcel: 73 sticker, 74 place. Reply: 1 did it work, 2 how many places, 6 parcels.
pub fn change(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(124);
    let (kind, id) = (order.int(1).unwrap_or(PUT), order.text(4));
    let place = |x, y| Some((order.int(x)?, order.int(y)?));
    let here = place(2, 3);
    let stuck = me.stickers.stuck.iter().position(|one| one.id == id && Some(one.at) == here);
    let done = match (kind, stuck) {
        (PUT, _) => place(8, 6).is_some_and(|to| put(me, id, here, to)),
        (TURN, _) => here.is_some_and(|at| turn(me, id, at, order.real(5).unwrap_or(0.0))),
        (TAKE_OFF, Some(n)) => me.stickers.stuck.remove(n).id == id,
        (BUY, _) => buy(me, id),
        (BUY_SLOT, _) => buy_slot(me),
        _ => false,
    };
    let bought = [(BUY, STICKER), (BUY_SLOT, SLOT)].into_iter().filter(|(what, _)| done && *what == kind);
    let parcels: Vec<Msg> = bought.map(|(_, note)| msg! { 1 => format!("sticker-{}", me.orbs), 2 => note }).collect(); // the number is new every time: there are fewer orbs after a purchase
    msg! { answer::STICKERS => msg! { 1 => if done { DONE } else { FAILED }, 2 => me.stickers.slots, 6 => parcels } }
}

/// Setting 181: 1 stickers {1 id, 2 tab, 3 how to get, 4 price, 5 name, 6 order}, 2 price of a place, 4 and 5 how many places at first and in
/// total.
pub fn config(all: &[spec::Sticker]) -> Msg {
    let list = all.iter().enumerate().map(|(n, one)| msg! { 1 => &one.id, 2 => one.kind.tab(), 3 => HOW, 4 => price_of(one.price), 5 => &one.title, 6 => n });
    msg! { 1 => list.collect::<Vec<_>>(), 2 => orbs(slot_price(spec::SLOTS).unwrap_or(0)), 4 => spec::SLOTS, 5 => spec::SLOTS_MOST }
}
const HOW: &str = "@STICKERS_HOW_TO_GET_BUY_ONLY";
