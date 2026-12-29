//! Rare events: which one is running and who takes part in it. The events themselves are in the neighbouring files.

pub mod craze;
pub mod festival;
pub mod fever;

use crate::account::Account;
use crate::clock::now;
use crate::fair::Guest;
use crate::msg;
use crate::proto::Msg;
use crate::rules::events::LEVEL;
use crate::rules::rare::{Rare, current};
use crate::world::{Slot, World};

/// Starts an event by the calendar and finishes a past one.
pub fn turn(world: &mut World) {
    let due = current(now()).filter(|_| !world.quiet.rare).map(|(rare, starts, ends)| (rare.id(), starts, ends));
    Slot::turn(&mut world.rare, due);
    craze::turn(world);
}

/// An unscheduled event. Whatever is running ends at once.
pub fn start(world: &mut World, rare: Rare, seconds: f64) {
    stop(world);
    world.rare = Some(Slot::now(rare.id(), seconds));
    craze::turn(world);
}
pub fn stop(world: &mut World) {
    if let Some(rare) = world.rare.as_mut().filter(|rare| !rare.closed) {
        rare.ends = now();
        turn(world);
    }
}

/// What is running for this thief now.
pub fn running(me: &Account) -> Option<Rare> {
    me.guest.rare.filter(|_| me.guest.ends > now())
}

/// Joins an event that is already running.
pub fn settle(world: &mut World, me: &mut Account) {
    let Some(slot) = world.rare.as_ref().filter(|_| me.level >= LEVEL) else { return };
    if me.guest.starts != slot.starts && !slot.closed {
        me.guest = Guest { starts: slot.starts, rare: Rare::named(&slot.what), ..Guest::default() };
    }
    if me.guest.starts == slot.starts {
        me.guest.ends = slot.ends; // the server owner may have ended it earlier
    }
    if me.guest.rare == Some(Rare::Craze) {
        craze::settle(world, me);
    }
}

fn ms(seconds: f64) -> i64 {
    (seconds.max(0.0) * 1000.0) as i64
}

/// Settings of the running event. The client will learn about the next one when it logs in: without a record of it in the account it crashes.
pub fn config(world: &World, me: Option<&Account>) -> Msg {
    let Some((slot, rare)) = world.rare.as_ref().filter(|slot| slot.ends > now()).and_then(|slot| Some((slot, Rare::named(&slot.what)?))) else { return Msg::default() };
    let when = msg! { 1 => me.is_some_and(|me| me.level >= LEVEL), 2 => msg! { 1 => 0, 2 => ms(slot.ends - now()) } };
    match rare {
        Rare::Craze => msg! { 10 => craze::config(when) },
        Rare::Fever => msg! { 3 => fever::config(when, me) },
        Rare::Festival(colour) => msg! { 8 => festival::config(when, colour) },
    }
}

/// Event state in the player record.
pub fn profile(world: &World, me: &Account) -> Msg {
    match running(me) {
        Some(Rare::Craze) => msg! { 10 => craze::profile(world, me) },
        Some(Rare::Fever) => msg! { 5 => fever::profile(me) },
        Some(Rare::Festival(_)) => msg! { 9 => festival::profile(me) },
        None => Msg::default(),
    }
}
