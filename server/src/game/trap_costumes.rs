//! Trap costumes: a tab in the trap upgrade window, the game shows it from thief level 10.

use std::collections::BTreeMap;

use super::user;
use crate::account::Account;
use crate::msg;
use crate::proto::Msg;
use crate::rules::trap_costumes::{PRICE, all, suit};
use crate::world::World;

// What to do with a costume
const WEAR: i64 = 1;
const BUY: i64 = 2;

pub fn buy(me: &mut Account, id: &str) -> bool {
    let done = suit(id).is_some() && !me.trap_costumes.own.iter().any(|own| own == id) && me.pay_orbs(PRICE);
    if done {
        me.trap_costumes.own.push(id.into());
    }
    done
}

pub fn wear(me: &mut Account, id: &str) -> bool {
    let Some(one) = suit(id).filter(|one| me.trap_costumes.own.contains(&one.id)) else { return false };
    me.trap_costumes.worn.insert(one.trap, one.id);
    true
}

/// Other players' traps: 1 costume, 2 trap kind.
pub fn door(worn: &BTreeMap<i64, String>) -> Vec<Msg> {
    worn.iter().map(|(trap, id)| msg! { 1 => id, 2 => *trap }).collect()
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 id, 2 name, 3 purchase window text, 4 trap kind, 5 price, 7 bought, 8 worn.
pub fn list(me: &Account) -> Vec<Msg> {
    let mine = &me.trap_costumes;
    all().map(|one| msg! {
        1 => &one.id, 2 => one.title, 3 => "@TRAP_COSTUMES_PURCHASE_CONFIRMATION", 4 => one.trap, 5 => msg! { 1 => 1, 4 => PRICE },
        7 => mine.own.contains(&one.id), 8 => mine.worn.get(&one.trap) == Some(&one.id)
    }).collect()
}

/// 1 what to do, 2 costume, 3 trap kind. "No" arrives as a costume we don't have: then the current one is taken off.
pub fn change(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(140);
    match order.int(1) {
        Some(WEAR) if suit(order.text(2)).is_none() => drop(me.trap_costumes.worn.remove(&order.int(3).unwrap_or(1))),
        Some(WEAR) => drop(wear(me, order.text(2))),
        Some(BUY) => drop(buy(me, order.text(2))),
        _ => {}
    }
    user::fresh(world, me)
}
