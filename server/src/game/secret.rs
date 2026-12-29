//! The secret slot: a second gem per ritual. It is grown with Suns while the ritual runs, and it cannot be stolen.

use super::{answer, guild, ritual, user};
use crate::account::{Account, Gem, Secret};
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::guild::Bonus;
use crate::rules::secret::{self as spec, STEPS};
use crate::world::World;

const OPEN: i64 = 1;
const POWER: i64 = 2; // and 3 is only show
const FOR_SUPER_SUNS: i64 = 8; // currency

pub fn has_slot(me: &Account) -> bool {
    spec::has_slot(&me.totem_spec())
}

pub fn open(me: &mut Account) {
    if has_slot(me) && !me.suns.open {
        me.suns.open = me.pay_orbs(spec::OPENING);
    }
}

/// The gem growing in the slot: after the first step its rating and colour do not change, even if the gem in the ritual is replaced.
fn growing(me: &Account, bonus: i64) -> Option<Secret> {
    let started = me.ritual.as_ref().and_then(|ritual| ritual.secret.clone());
    started.or_else(|| ritual::reward(me, bonus).map(|(gem, _)| Secret { step: 0, value: spec::best(gem.value), colour: gem.colour }))
}

/// The ritual is over: the gem from the slot. Without Suns it is empty.
pub fn harvest(me: &Account, bonus: i64) -> Option<Gem> {
    let secret = growing(me, bonus).filter(|_| me.suns.open && has_slot(me))?;
    Some(Gem { slot: 0, value: spec::assured(secret.value, secret.step), colour: secret.colour }).filter(|gem| gem.value > 0)
}

/// An attempt for Suns or a full gem for a Supersun.
pub fn power(me: &mut Account, strong: bool, bonus: i64) -> bool {
    let runs = ritual::runs(me) && ritual::left(me).is_some_and(|left| left > 0.0);
    let Some(secret) = growing(me, bonus).filter(|secret| runs && me.suns.open && has_slot(me) && secret.step < STEPS) else { return false };
    let (purse, price) = if strong { (&mut me.suns.strong, 1) } else { (&mut me.suns.common, spec::price(secret.value, secret.step)) };
    if *purse < price {
        return false;
    }
    *purse -= price;
    grow(me, if strong { STEPS } else { spec::attempt(secret.step) }, bonus);
    true
}

/// Brings the gem up to this step; zero: the slot is empty again.
pub fn grow(me: &mut Account, step: i64, bonus: i64) {
    let secret = growing(me, bonus).filter(|_| step > 0).map(|secret| Secret { step, ..secret });
    if let Some(ritual) = &mut me.ritual {
        ritual.secret = secret;
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// Request: 1 what to do, 2 whether with a Supersun. Reply: 1 open, 2 is a gem growing, 3 chance as a word (`rules/secret.rs`),
/// 4 Suns per attempt, 5 price in Supersuns, 6 best gem, 7 player, 8 guaranteed rating, 9 bar in percent, 10 does the totem have the slot.
pub fn change(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let (order, bonus) = (ask.sub(134), guild::percent(world, &me.id, Bonus::Ritual));
    match order.int(1) {
        Some(OPEN) => open(me),
        Some(POWER) => drop(power(me, order.flag(2), bonus)),
        _ => {}
    }
    let secret = growing(me, bonus);
    let (step, value) = secret.as_ref().map_or((0, 0), |secret| (secret.step, secret.value));
    let best = secret.map(|secret| user::gem(&Gem { slot: 0, value: secret.value, colour: secret.colour }, false));
    msg! { answer::SECRET => msg! {
        1 => me.suns.open, 2 => step > 0, 3 => spec::word(step), 4 => spec::price(value, step), 5 => msg! { 1 => 1, 2 => 1, 3 => FOR_SUPER_SUNS }, 6 => Maybe(best),
        7 => user::info(world, me), 8 => spec::assured(value, step), 9 => 100 * step / STEPS, 10 => has_slot(me),
    } }
}
