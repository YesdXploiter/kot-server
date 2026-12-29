//! Blessing of Thieves. In the original players asked for it themselves and watched an ad, or bought a bundle that lets it come without one. We
//! have no ads, and it comes on its own to everyone who has passed the tutorial; until then the god icons are dim, as for a newcomer in the
//! original.

use super::answer;
use crate::account::{Account, What};
use crate::clock::now;
use crate::msg;
use crate::proto::Msg;
use crate::rules::{blessings::{self as spec, GODS, God, MOST, PRICE}, missions};
use crate::world::World;

const HURRY: i64 = 3; // and 1 - show, 2 - after an ad
const ACTIVE: i64 = 1;
const RESTING: i64 = 2;
const WAITING: i64 = 3; // the "RECEIVE" button, grey without an ad
const COSTUME: i64 = 9; // reward kind

/// How long since the god helped.
fn passed(me: &Account, god: God) -> f64 {
    me.blessings.get(&(god as i64)).map_or(f64::INFINITY, |blessing| now() - blessing.at)
}

fn level(me: &Account, god: God) -> i64 {
    spec::level(me.blessings.get(&(god as i64)).map_or(0, |blessing| blessing.got)).0
}

/// The god's help right now, percent.
pub fn percent(me: &Account, god: God) -> i64 {
    let level = level(me, god);
    if passed(me, god) < spec::lasts(level) { spec::percent(level) } else { 0 }
}

fn bless(me: &mut Account, god: God) {
    let blessing = me.blessings.entry(god as i64).or_default();
    blessing.at = now();
    blessing.got = (blessing.got + 1).min(MOST);
    let (id, full) = (spec::costume(god), blessing.got == MOST);
    if full && !me.costumes.iter().any(|one| one == id) && !me.parcels.iter().any(|note| note.id == id) {
        me.parcel(id, What::Costume { costume: id.into() });
    }
}

/// Everyone who has rested helps: the player has opened the map and is about to raid.
pub fn receive(me: &mut Account) {
    if !me.learned(missions::TOLD) {
        return;
    }
    for god in GODS {
        if passed(me, god) >= spec::rests(level(me, god)) {
            bless(me, god);
        }
    }
}

/// Help again without waiting.
pub fn hurry(me: &mut Account, god: i64) -> bool {
    let Some(god) = GODS.into_iter().find(|one| *one as i64 == god) else { return false };
    let level = level(me, god);
    let done = (spec::lasts(level)..spec::rests(level)).contains(&passed(me, god)) && me.pay_orbs(PRICE);
    if done {
        bless(me, god);
    }
    done
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 enabled, 2 price, 3 gods {1 who, 2: 1 helping, 2 resting, 3 waiting; 3 help {2 how much, 3 whether it is percent}, 4 in how many ms will
/// help again, 5 how much longer it lasts, 6 done and 7 needed for the level, 8 level, 9 reward for the last one, 10 it is already the last, 12
/// how long it lasts in all}.
pub fn message(me: &Account) -> Msg {
    let gods = GODS.into_iter().map(|god| {
        let got = me.blessings.get(&(god as i64)).map_or(0, |blessing| blessing.got);
        let (level, have, need) = spec::level(got);
        let (lasts, rests) = (spec::lasts(level), spec::rests(level));
        let passed = passed(me, god).min(rests);
        let state = if passed < lasts { ACTIVE } else if me.learned(missions::TOLD) { RESTING } else { WAITING };
        let ms = |seconds: f64| (seconds.max(0.0) * 1000.0) as i64;
        msg! {
            1 => god as i64, 2 => state, 3 => msg! { 1 => god as i64, 2 => spec::percent(level) as f64, 3 => true },
            4 => ms(rests - passed), 5 => ms(lasts - passed), 6 => have, 7 => need, 8 => level, 9 => msg! { 1 => COSTUME, 2 => 1, 9 => spec::costume(god) },
            10 => got == MOST, 12 => ms(lasts),
        }
    });
    msg! { 1 => true, 2 => PRICE, 3 => gods.collect::<Vec<_>>(), 4 => true }
}

pub fn ask(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let (order, notes) = (ask.sub(153), me.parcels.len());
    if order.int(1) == Some(HURRY) {
        hurry(me, order.int(2).unwrap_or(0));
    }
    receive(me);
    msg! { answer::BLESSINGS => message(me), answer::FRESH => crate::proto::Maybe((me.parcels.len() > notes).then_some(true)) }
}
