//! The vault heist. What is in the chests is decided beforehand: the client does not say which one was picked.

use super::{open, ticket};
use crate::account::{Account, What};
use crate::clock::now;
use crate::fair::{Step, Vault};
use crate::game::{answer, bazaar};
use crate::luck;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::bazaar::Ware;
use crate::rules::events::vault::{DOUBLE, FEED, HIDDEN, ROOMS, SPECIAL, chests, doubled, feed, is_doubled, is_hidden};
use crate::rules::events::{Event, MOST};
use crate::world::World;

const NOTHING: i64 = 1; // reward kind "nothing": this is how the client draws a guard
const ORBS: i64 = 2; // the "for orbs" way

/// Goes down to the next floor. Sometimes a hidden one is there instead of the usual: the chest contents are visible at once, and they are
/// opened for orbs or passed by.
fn enter(me: &mut Account, room: i64) {
    me.fair.vault.get_or_insert_default().room = room;
    fill(me, if is_hidden(room) { Step::Offer } else { Step::Room });
}

fn fill(me: &mut Account, step: Step) {
    let level = me.level;
    let vault = me.fair.vault.as_mut().expect("a heist is on");
    (vault.chests, vault.aim) = chests(vault.room, level, step == Step::Offer);
    (vault.step, vault.twice) = (step, step == Step::Room && is_doubled());
}

pub fn begin(me: &mut Account) -> bool {
    let free = me.fair.vault.as_ref().is_none_or(|vault| vault.step == Step::Out);
    let done = open(me, Event::Vault) && free && ticket(me);
    if done {
        me.fair.vault = None;
        enter(me, 0);
    }
    done
}

/// Opens a chest. There is no chest behind the guard: from there one can only run or feed it.
pub fn take(me: &mut Account, twice: bool) {
    let Some(vault) = me.fair.vault.as_mut().filter(|vault| matches!(vault.step, Step::Room | Step::Hidden)) else { return };
    let Some(ware) = vault.chests[vault.aim].clone() else {
        vault.step = Step::Guard;
        return;
    };
    let twice = twice && vault.twice && me.pay_orbs(DOUBLE);
    let vault = me.fair.vault.as_mut().expect("a heist is on");
    super::put(&mut vault.bag, if twice { doubled(&ware) } else { ware });
    let room = vault.room + 1;
    if room < ROOMS { enter(me, room) } else { leave(me) }
}

/// A fed guard leaves, and the thief picks from the remaining chests.
pub fn feed_guard(me: &mut Account) -> bool {
    let Some(fed) = me.fair.vault.as_ref().filter(|vault| vault.step == Step::Guard).map(|vault| vault.fed) else { return false };
    let done = me.pay_orbs(feed(fed));
    if let Some(vault) = me.fair.vault.as_mut().filter(|_| done) {
        vault.chests.retain(Option::is_some);
        (vault.step, vault.fed, vault.aim) = (Step::Room, fed + 1, luck::below(vault.chests.len()));
    }
    done
}

/// Hidden floor: open it for orbs or pass by.
pub fn hidden(me: &mut Account, open: bool) -> bool {
    let done = me.fair.vault.as_ref().is_some_and(|vault| vault.step == Step::Offer) && (!open || me.pay_orbs(HIDDEN));
    match me.fair.vault.as_mut().filter(|_| done) {
        Some(vault) if open => vault.step = Step::Hidden,
        Some(_) => fill(me, Step::Room),
        None => {}
    }
    done
}

/// Leave with everything collected. There is no leaving like this from the guard.
pub fn leave(me: &mut Account) {
    if let Some(vault) = me.fair.vault.take_if(|vault| vault.step != Step::Guard) {
        if !vault.bag.is_empty() {
            me.parcel(format!("vault-{}", now()), What::Loot { loot: vault.bag, event: Event::Vault, points: 0 });
        }
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 when it runs, 2 entry price, 3 possible bomb counts, 4 feeding prices (the client crashes without them), 5 number of floors, 6 greens,
/// 7 gift bombs, 9 price of a missing one, 10 growth factor of a doubled one, 11 hidden floor price, 12 doubling price, 13 doubling for an ad,
/// 14 bombs for an ad.
pub fn config(when: Msg) -> Msg {
    let spec = Event::Vault.spec();
    msg! {
        1 => when, 2 => spec.price, 3 => MOST, 4 => FEED.to_vec(), 5 => ROOMS, 6 => SPECIAL.to_vec(), 7 => spec.gift, 8 => 0, 9 => spec.orbs, 10 => 2, 11 => HIDDEN, 12 => DOUBLE, 13 => false, 14 => 0,
    }
}

/// 1 bombs, 2 current run, 3 is the daily gift waiting, 4 window kind (normal), 5 over, 8 bombs for an ad.
pub fn profile(me: &Account) -> Msg {
    let out = Vault { room: -1, ..Vault::default() };
    let vault = me.fair.vault.as_ref().unwrap_or(&out);
    let chest = |ware: &Option<Ware>| msg! { 1 => ware.as_ref().map_or_else(|| msg! { 1 => NOTHING }, bazaar::reward), 2 => vault.twice && ware.is_some() };
    let run = msg! {
        1 => vault.step as i64, 2 => vault.room, 3 => vault.chests.iter().map(chest).collect::<Vec<_>>(), 4 => vault.aim, 5 => vault.fed,
        6 => bazaar::rewards(&vault.bag), 7 => false,
    };
    msg! { 1 => me.fair.tickets, 2 => run, 3 => super::gift(me).is_some(), 4 => 1, 5 => false, 8 => false }
}

/// Field 111: 1 what to do, 2 how the player pays (1 ad, 2 orbs, 3 nothing). The client deducts orbs itself, but not the entry bombs.
/// Reply: 1 the whole event state, 2 parcels.
pub fn turn(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(111);
    match order.int(1) {
        Some(1) => drop(begin(me)),
        Some(2) => take(me, order.int(2) == Some(ORBS)),
        Some(3) => drop(feed_guard(me)),
        Some(5) => leave(me),
        Some(6) => me.fair.vault = None,
        Some(8) => drop(hidden(me, true)),
        Some(9) => drop(hidden(me, false)),
        _ => {}
    }
    msg! { answer::VAULT => msg! { 1 => profile(me), 2 => super::parcels(me, Event::Vault) }, answer::FRESH => Maybe((order.int(1) == Some(5)).then_some(true)) }
}
