//! Tower and Tree upgrades. Each branch builds one at a time, and with the Architect the Tower builds two.

use super::{architect, quests, rush, spells, user};
use crate::account::{Account, What, Work};
use crate::clock::now;
use crate::msg;
use crate::proto::Msg;
use crate::rules::castle::{Branch, GATE, MERCHANT, Upgrade, all, branch_of, upgrade as spec};
use crate::rules::spells::Effect;
use crate::rules::rules;
use crate::rules::rush::Cut;
use crate::world::World;

// Upgrade states
const CLOSED: i64 = 1;
const OPEN: i64 = 3;

/// What is being built in this branch.
pub fn works(me: &Account, branch: Branch) -> impl Iterator<Item = &Work> {
    me.works.iter().filter(move |work| branch_of(&work.name) == branch)
}

/// Whether there is someone to take this on.
fn is_free(me: &Account, one: &Upgrade) -> bool {
    let branch = branch_of(&one.id);
    let hands = if branch == Branch::Tower { architect::hands(me) } else { 1 };
    works(me, branch).count() < hands && works(me, branch).all(|work| work.name != one.id)
}

/// The first three in a branch are available at once, the next one when the previous one is raised to level four. The Tree opens later than the
/// Tower.
pub fn is_open(me: &Account, one: &Upgrade) -> bool {
    let branch = branch_of(&one.id);
    let grown = one.parent.is_empty() || one.parent == rules().castle.branch(branch)[0].id || me.castle_level(&one.parent) + 1 >= GATE;
    grown && (branch == Branch::Tower || quests::opened(me))
}

/// Price of the next level: gold with the merchant's discount, or tears. The game computes it the same way and also rounds up.
pub fn price(me: &Account, one: &Upgrade) -> Option<i64> {
    let full = *one.price.get(me.castle_level(&one.id) as usize + 1)?;
    Some(if branch_of(&one.id) == Branch::Tower { (full * (100 - me.castle_value(MERCHANT)) + 99) / 100 } else { full })
}

/// Whether it can be started right now.
pub fn affordable(me: &Account, one: &Upgrade) -> bool {
    let money = if branch_of(&one.id) == Branch::Tower { me.gold } else { me.tears };
    is_free(me, one) && is_open(me, one) && price(me, one).is_some_and(|price| price <= money)
}

pub fn begin(me: &mut Account, id: &str, free: bool) {
    let Some(one) = spec(id).filter(|one| is_free(me, one) && is_open(me, one)) else { return };
    let Some(price) = price(me, one).map(|price| if free { 0 } else { price }) else { return };
    let paid = if branch_of(id) == Branch::Tower { me.pay_gold(price) } else { me.pay_tears(price) };
    if paid {
        let length = architect::quicker(me, one.seconds[me.castle_level(id) as usize + 1] as f64);
        let length = spells::shorten(me, Effect::Upgrades, length);
        me.works.push(Work { name: id.into(), started: now(), length });
        me.count("upgrades", 1);
    }
}

pub fn hurry(me: &mut Account, id: &str, free: bool) {
    let Some(n) = me.works.iter().position(|work| work.name == id) else { return };
    let left = me.works[n].started + me.works[n].length - now();
    if me.pay_orbs(if free { 0 } else { rush::speed_up_price(me, Cut::Work, left) }) {
        me.works[n].started -= left;
        settle(me);
    }
}

/// A finished upgrade raises the level at once, and the player gets a parcel with congratulations.
pub fn settle(me: &mut Account) {
    for work in me.works.extract_if(.., |work| work.started + work.length <= now()).collect::<Vec<_>>() {
        me.settle_stocks();
        let level = me.castle.entry(work.name.clone()).or_default();
        *level += 1;
        let id = format!("castle-{}-{level}", work.name);
        me.parcel(id, What::Castle { castle: work.name });
    }
}

/// The tutorial asks for the first upgrade of a branch and its speed-up for free; after that such a request cannot be trusted.
fn is_first(me: &Account, branch: Branch) -> bool {
    rules().castle.branch(branch).iter().all(|one| me.castle_level(&one.id) == 0)
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 name, 2 level counting from zero, 3 whether open.
pub fn list(me: &Account) -> Vec<Msg> {
    all().map(|one| msg! { 1 => &one.id, 2 => me.castle_level(&one.id), 3 => if is_open(me, one) { OPEN } else { CLOSED } }).collect()
}

pub fn running(me: &Account) -> Vec<Msg> {
    me.works.iter().map(|work| msg! { 1 => &work.name, 2 => user::timer(now() - work.started, work.length, 3600.0) }).collect()
}

pub fn upgrade(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(33);
    begin(me, order.text(1), order.flag(2) && is_first(me, branch_of(order.text(1))));
    user::fresh(world, me)
}

pub fn speed_up(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let id = ask.sub(51).text(2);
    hurry(me, id, ask.sub(51).flag(1) && is_first(me, branch_of(id)));
    user::fresh(world, me)
}
