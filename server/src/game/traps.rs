//! Trap upgrades. There is one builder, two with the Architect; all traps of a kind are upgraded at once.

use super::{architect, home, rush, spells, user};
use crate::account::{Account, TrapState, What};
use crate::clock::now;
use crate::msg;
use crate::proto::Msg;
use crate::rules::dungeon::SAW;
use crate::rules::random_traps::SET as RANDOM;
use crate::rules::rush::Cut;
use crate::rules::spells::Effect;
use crate::rules::{rules, traps as spec};
use crate::world::World;

/// Traps that are being upgraded now.
pub fn running(me: &Account) -> impl Iterator<Item = (i64, &TrapState)> {
    me.traps.iter().filter(|(_, trap)| trap.started.is_some()).map(|(kind, trap)| (*kind, trap))
}

/// Kinds the player has: placed in their dungeon (in any of the sets), dropped at random or upgraded before.
pub fn kinds(me: &Account) -> Vec<i64> {
    let stands = |kind| me.trap_sets.contains(&RANDOM) && me.slots.iter().any(|slot| slot.kind == kind)
        || home::sets(me.totem.level).iter().any(|set| home::untouched(me, *set).objects.iter().any(|thing| i64::from(thing[0]) == kind));
    rules().traps.iter().map(|trap| trap.kind).filter(|kind| *kind == SAW || me.traps.contains_key(kind) || stands(*kind)).collect()
}

/// New trap kinds appear for an owner of this level.
pub fn get(me: &mut Account, kinds: impl IntoIterator<Item = i64>, done: i64) {
    for kind in kinds.into_iter().filter(|kind| spec::is_trap(*kind)) {
        me.traps.entry(kind).or_insert(TrapState { done, ..TrapState::default() });
    }
}

pub fn begin(me: &mut Account, kind: i64, free: bool) {
    if running(me).count() >= architect::hands(me) || running(me).any(|(busy, _)| busy == kind) || !kinds(me).contains(&kind) {
        return;
    }
    let (trap, done) = (spec::trap(kind).expect("the kind is known"), me.traps.get(&kind).map_or(0, |trap| trap.done));
    let Some(price) = trap.price(done as usize + 1) else { return };
    if free || me.pay(price) {
        let length = architect::quicker(me, trap.seconds[done as usize + 1] as f64);
        let length = spells::shorten(me, Effect::Traps, length);
        me.traps.insert(kind, TrapState { done, started: Some(now()), length });
        me.count("upgrades", 1);
    }
}

pub fn hurry(me: &mut Account, kind: i64, free: bool) {
    let Some((started, trap)) = me.traps.get(&kind).and_then(|trap| Some((trap.started?, trap.clone()))) else { return };
    let left = started + trap.length - now();
    if me.pay_orbs(if free { 0 } else { rush::speed_up_price(me, Cut::Work, left) }) {
        me.traps.insert(kind, TrapState { started: Some(now() - trap.length), ..trap });
        settle(me);
    }
}

/// A finished upgrade raises the level at once, and the player gets a parcel with congratulations.
pub fn settle(me: &mut Account) {
    let ready: Vec<(i64, i64)> = running(me).filter(|(_, trap)| trap.started.unwrap_or(0.0) + trap.length <= now()).map(|(kind, trap)| (kind, trap.done + 1)).collect();
    for (kind, done) in ready {
        me.traps.insert(kind, TrapState { done, ..TrapState::default() });
        me.parcel(format!("trap{kind}-{done}"), What::Trap { trap: kind });
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 kind, 2 time of the running upgrade, 3 how many times upgraded.
pub fn list(me: &Account) -> Vec<Msg> {
    kinds(me).into_iter().map(|kind| {
        let trap = me.traps.get(&kind).cloned().unwrap_or_default();
        let mut row = msg! { 1 => kind, 3 => trap.done };
        if let Some(started) = trap.started {
            row.set(2, user::timer(now() - started, trap.length, 3600.0));
        }
        row
    }).collect()
}

/// The tutorial asks to start and speed up the very first upgrade for free; after that such a request must not be trusted.
fn lesson(me: &Account, asked: bool) -> bool {
    asked && me.traps.values().all(|trap| trap.done == 0)
}

pub fn upgrade(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(55);
    begin(me, order.int(1).unwrap_or(1), lesson(me, order.flag(2)));
    user::fresh(world, me)
}

pub fn speed_up(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(56);
    // When the builders are busy, the game asks to speed up without naming the trap, and shows the price for the one that finishes first
    let ends = |trap: &TrapState| trap.started.unwrap_or(0.0) + trap.length;
    let soonest = running(me).min_by(|one, other| ends(one.1).total_cmp(&ends(other.1))).map(|(kind, _)| kind);
    if let Some(kind) = order.int(1).or(soonest) {
        hurry(me, kind, lesson(me, order.flag(2)));
    }
    user::fresh(world, me)
}
