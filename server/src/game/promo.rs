//! Promo codes: the server owner makes them up, and a player enters them in the game settings, each one only once.

use super::{answer, user};
use crate::account::{Account, What};
use crate::msg;
use crate::proto::Msg;
use crate::world::World;

/// Outcome in the client's window: a reward, "already activated" and "we cannot find this code".
const DONE: i64 = 1;
const USED: i64 = 2;
const UNKNOWN: i64 = 3;

/// What a code looks like to us: case and surrounding spaces do not matter.
pub fn clean(code: &str) -> String {
    code.trim().to_uppercase()
}

/// Activates a code. The client reports an expired one as not found.
fn activate(world: &mut World, me: &mut Account, code: &str) -> i64 {
    let code = clean(code);
    let Some(promo) = world.codes.iter_mut().find(|promo| promo.code == code) else { return UNKNOWN };
    if promo.used.contains(&me.id) {
        return USED;
    }
    if promo.most.is_some_and(|most| promo.used.len() >= most) {
        return UNKNOWN;
    }
    promo.used.push(me.id.clone());
    me.parcel(format!("promo-{code}"), What::Promo { promo: promo.wares.clone() });
    DONE
}

/// Field 119: 1 code. Reply: 2 parcel, which also opens the reward window, 3 outcome.
pub fn ask(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let result = activate(world, me, ask.sub(119).text(1));
    let parcels: Vec<Msg> = me.parcels.iter().filter(|note| result == DONE && matches!(note.what, What::Promo { .. })).map(user::parcel).collect();
    msg! { answer::PROMO => msg! { 2 => parcels, 3 => result } }
}
