//! Wardrobe and the "Style-O-Thief" machine.

use super::{ok, user};
use crate::account::{Account, What};
use crate::proto::Msg;
use crate::rules::costumes::{self as spec, Way};
use crate::rules::throne::ARTIFACTS;
use crate::world::World;

pub fn put_on(me: &mut Account, id: &str) {
    if me.costumes.iter().any(|own| own == id) {
        me.costume = id.into();
    }
}

pub fn purchase(me: &mut Account, id: &str) {
    let price = spec::costume(id).and_then(spec::Costume::price);
    if let Some(price) = price.filter(|_| !me.costumes.iter().any(|own| own == id)) {
        if me.pay_orbs(price) {
            me.costumes.push(id.into());
        }
    }
}

/// A new costume. Orbs instead of a duplicate.
pub fn gain(me: &mut Account, id: &str) {
    if me.costumes.iter().any(|own| own == id) {
        me.orbs += spec::costume(id).map_or(0, |one| spec::REFUNDS[one.rank]);
    } else {
        me.costumes.push(id.into());
    }
}

/// Gives the costume due for this. No duplicates.
pub fn award(me: &mut Account, way: &Way) {
    let Some(prize) = spec::prize_for(way) else { return };
    let id = format!("prize-{}", prize.id);
    if !me.costumes.contains(&prize.id) && !me.parcels.iter().any(|note| note.id == id) {
        me.parcel(id, What::Costume { costume: prize.id.clone() });
    }
}

/// The same without a parcel: the reward has already been shown.
pub fn grant(me: &mut Account, way: &Way) {
    if let Some(prize) = spec::prize_for(way).filter(|prize| !me.costumes.contains(&prize.id)) {
        me.costumes.push(prize.id.clone());
    }
}

/// The game has named its platform. Its costume is given once and not before the thief has learned about the wardrobe.
pub fn arrive(me: &mut Account, platform: &str) {
    if !platform.is_empty() && me.platform != platform && me.learned(spec::LESSON) {
        me.platform = platform.into();
        award(me, &Way::Platform(platform.into()));
    }
}

/// One item into the machine.
pub fn put_in(me: &mut Account, kind: i64) {
    let loaded = me.machine.get(&kind).copied().unwrap_or(0);
    if ARTIFACTS.contains(&kind) && loaded < spec::MACHINE_MOST && me.artifacts.get(&kind).is_some_and(|count| *count > 0) {
        me.machine.insert(kind, loaded + 1);
        *me.artifacts.entry(kind).or_default() -= 1;
    }
}

fn take_out(me: &mut Account, kind: i64, count: i64) {
    let count = count.min(me.machine.get(&kind).copied().unwrap_or(0));
    if count > 0 {
        *me.machine.entry(kind).or_default() -= count;
        *me.artifacts.entry(kind).or_default() += count;
        me.machine.retain(|_, left| *left > 0);
    }
}

/// The lever. The costume arrives as a parcel and becomes owned when it is opened.
pub fn pull_lever(me: &mut Account, lesson: bool) {
    let mut loaded = me.machine.clone();
    if lesson {
        loaded.insert(1, spec::LESSON_LEAVES);
    }
    if spec::fill(&loaded) < spec::least_fill() {
        return;
    }
    if lesson {
        me.tutorial.push(spec::LESSON);
    }
    me.machine.clear();
    me.machine_runs += 1;
    me.parcel(format!("costume-{}", me.machine_runs), What::Costume { costume: spec::prize(&loaded) });
}

// --- requests --------------------------------------------------------------------------------------------------------
pub fn select(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    put_on(me, ask.sub(84).text(1));
    user::fresh(world, me)
}

pub fn buy(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    purchase(me, ask.sub(83).text(1));
    user::fresh(world, me)
}

/// The game has already moved the item on its side, it needs no reply.
pub fn load_machine(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    put_in(me, ask.sub(82).int(1).unwrap_or(0));
    ok()
}

pub fn unload_machine(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    take_out(me, ask.sub(85).int(1).unwrap_or(0), 1);
    ok()
}

/// The machine was closed without pulling the lever.
pub fn empty_machine(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    ARTIFACTS.iter().for_each(|kind| take_out(me, *kind, spec::MACHINE_MOST));
    ok()
}

/// In the lesson the game gifts the leaves itself: it does not report them one by one, only sets a mark at the lever. The lesson is counted
/// as passed right there: without this the game will not show the new costume and gets stuck, and the leaves could be received twice.
pub fn run_machine(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    pull_lever(me, ask.sub(86).flag(1) && !me.learned(spec::LESSON));
    user::fresh(world, me)
}
