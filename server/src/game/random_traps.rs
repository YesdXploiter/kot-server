//! The "random traps" set of one's own dungeon. The rules are in `rules/random_traps.rs`.

use sim::TRAPS_IN_HOUSE;

use super::{answer, error, home, traps, user};
use crate::account::{Account, Slot};
use crate::luck;
use crate::msg;
use crate::proto::Msg;
use crate::rules::random_traps::{PRICES, SET, roll};
use crate::rules::totem::READY_SETS;
use crate::world::World;

/// The first three traps come up even before the purchase: the client opens the window of a bought set at once without asking anything,
/// and crashes without traps.
pub fn prepare(me: &mut Account) {
    if me.slots.is_empty() && home::sets(me.totem.level).contains(&SET) {
        me.slots = roll(&[], home::untouched(me, 1)).into_iter().map(|kind| Slot { kind, held: false }).collect();
    }
}

/// The set is bought, but until the traps are placed, the home has what it had before.
pub fn open(me: &mut Account) {
    prepare(me);
    let (home, run) = home::plan(me, me.trap_set);
    me.layouts.insert(SET, home::layout(&home, run));
    me.drafts.remove(&SET);
}

/// Held ones stay, the rest come up anew.
pub fn spin(me: &mut Account, held: &[i64]) -> bool {
    if !me.trap_sets.contains(&SET) || me.slots.len() != TRAPS_IN_HOUSE {
        return false;
    }
    let mut slots = me.slots.clone();
    (0..).zip(&mut slots).for_each(|(n, slot)| slot.held = held.contains(&n));
    let kept: Vec<i64> = slots.iter().filter(|slot| slot.held).map(|slot| slot.kind).collect();
    if !PRICES.get(kept.len()).is_some_and(|price| me.pay_orbs(*price)) {
        return false;
    }
    let mut fresh = roll(&kept, home::untouched(me, 1)).into_iter();
    for slot in slots.iter_mut().filter(|slot| !slot.held) {
        slot.kind = fresh.next().expect("all places are drawn");
    }
    me.slots = slots;
    true
}

/// Places the traps that came up into the home so that the owner's route survives and each one hinders thieves. Placing them better is up to
/// the owner.
pub fn build(me: &mut Account) -> bool {
    if me.trap_set != SET || me.slots.is_empty() || traps::running(me).next().is_some() {
        return false;
    }
    let kinds: Vec<i32> = me.slots.iter().map(|slot| slot.kind as i32).collect();
    // These traps may not fit onto the route of one ready-made home, then we try the second: they share the room
    let made = (1..=READY_SETS as i64).find_map(|set| sim::furnish_well(home::untouched(me, set), &kinds, luck::below(usize::MAX) as u64));
    let Some(home) = made else { return false };
    home::arrange(me, &home, None);
    true
}

/// 1 slots {1 kind, 2 held}.
pub fn message(me: &Account) -> Msg {
    msg! { 1 => me.slots.iter().map(|slot| msg! { 1 => slot.kind, 2 => slot.held }).collect::<Vec<_>>() }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 dungeon number, 2 which slots to hold, from zero.
pub fn ask_spin(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    if spin(me, &ask.sub(107).ints(2)) { msg! { answer::SLOTS => message(me) } } else { error("cannot roll") }
}

/// The "Use traps" button.
pub fn ask_build(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    if build(me) { user::fresh(world, me) } else { error("cannot use these traps") }
}
