//! Weekend events: which one is running and what it changes for the thief.

use super::{bazaar, stars};
use crate::account::Account;
use crate::clock::now;
use crate::proto::Msg;
use crate::rules::rush::{Cut, MORE, Rush, Spec, current, named};
use crate::rules::totem;
use crate::world::{News, Slot, World};

// --- when-------------------------------------------------------------------------------------------------------------
pub fn turn(world: &mut World) {
    let due = current(now()).filter(|_| !world.quiet.rush).map(|(spec, starts, ends)| (spec.id, starts, ends));
    Slot::turn(&mut world.rush, due);
}
pub fn start(world: &mut World, spec: &Spec, seconds: f64) {
    world.rush = Some(Slot::now(spec.id, seconds));
}
pub fn stop(world: &mut World) {
    if let Some(slot) = world.rush.as_mut().filter(|slot| !slot.closed) {
        (slot.ends, slot.closed) = (now(), true);
    }
}

fn alive(slot: &Option<Slot>) -> Option<(&'static Spec, &Slot)> {
    slot.as_ref().filter(|slot| slot.ends > now()).and_then(|slot| Some((named(&slot.what)?, slot)))
}

/// The thief also knows about what has already ended: a mine could have been accumulating without them.
pub fn settle(world: &World, me: &mut Account) {
    let begins = world.rush.as_ref().map(|slot| slot.starts) != me.rush.as_ref().map(|slot| slot.starts);
    if me.rush != world.rush {
        me.rush.clone_from(&world.rush);
    }
    match alive(&me.rush).filter(|_| begins) {
        Some((Spec { rush: Rush::Bazaar, .. }, _)) => bazaar::refill(me),
        Some((Spec { rush: Rush::Stars, .. }, _)) => stars::wait(me),
        _ => {}
    }
}

// --- what changes ----------------------------------------------------------------------------------------------------
pub fn runs(me: &Account, rush: Rush) -> bool {
    alive(&me.rush).is_some_and(|(spec, _)| spec.rush == rush)
}
/// How many times more than usual.
pub fn times(me: &Account, rush: Rush) -> i64 {
    if runs(me, rush) { MORE } else { 1 }
}
/// The price with the discount.
pub fn price(me: &Account, cut: Cut, orbs: i64) -> i64 {
    alive(&me.rush).map_or(orbs, |(spec, _)| spec.rush.price(cut, orbs))
}
/// A wheel respin after a raid. The client shows the magic item wheel without a discount.
pub fn spin_price(me: &Account, done: i64) -> i64 {
    price(me, Cut::Spin, totem::spin_price(done))
}
pub fn speed_up_price(me: &Account, cut: Cut, seconds: f64) -> i64 {
    totem::speed_up_price(seconds, price(me, cut, totem::ORBS_PER_HOUR))
}

// --- requests --------------------------------------------------------------------------------------------------------
pub fn config(world: &World) -> Msg {
    alive(&world.rush).map_or(Msg::default(), |(spec, slot)| spec.rush.config(slot.ends - now()))
}

/// The news item that hangs while the event runs.
pub fn news(world: &World) -> Option<News> {
    alive(&world.rush).map(|(spec, slot)| News { id: slot.starts as i64, at: slot.starts, title: spec.title.into(), text: spec.text.into(), picture: None, button: None })
}
