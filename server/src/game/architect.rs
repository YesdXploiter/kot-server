//! Talented Architect: while hired, two traps and two Tower skills are upgraded at once.

use super::{castle, costumes, traps, user};
use crate::account::Account;
use crate::clock::now;
use crate::msg;
use crate::proto::Msg;
use crate::rules::architect::{FASTER, HANDS, ORBS, TERM};
use crate::rules::castle::Branch;
use crate::rules::costumes::Way;

pub fn hired(me: &Account) -> bool {
    me.architect > now()
}

/// How many upgrades of one kind run at once.
pub fn hands(me: &Account) -> usize {
    if hired(me) { HANDS } else { 1 }
}

/// How many seconds an upgrade started now will take.
pub fn quicker(me: &Account, seconds: f64) -> f64 {
    if hired(me) { seconds / (1.0 + FASTER) } else { seconds }
}

/// Hires or extends. It can be extended when less than the full term is left: the game does not offer it earlier.
pub fn hire(me: &mut Account) -> bool {
    let left = (me.architect - now()).max(0.0);
    let hired = left < TERM && me.pay_orbs(ORBS);
    if hired {
        me.architect = now() + left + TERM;
        costumes::award(me, &Way::Architect);
    }
    hired
}

/// 1 term, 2 and 3 - how many traps and Tower skills are being upgraded now.
pub fn message(me: &Account) -> Msg {
    let left = (me.architect - now()).max(0.0);
    let whole = left.max(TERM);
    msg! { 1 => user::timer(whole - left, whole, 3600.0), 2 => traps::running(me).count(), 3 => castle::works(me, Branch::Tower).count() }
}
