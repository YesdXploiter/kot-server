//! Thief thrones and artifacts for them.

use super::{answer, events, ok, rush, user};
use crate::account::{Account, Id, Spun, What};
use crate::clock::now;
use crate::msg;
use crate::proto::Msg;
use crate::rules::hall::ORBS_PER_EMERALD;
use crate::rules::throne::{ARTIFACTS, CODES, GOLD_PER_ORB, KING, Step, artifact_price, first, steps};
use crate::rules::{rules, totem};
use crate::rules::events::Event;
use crate::rules::rush::Cut;
use crate::world::World;

/// Whose tickets are bought, by purchase kinds from the third on.
const TICKETS: [Event; 5] = [Event::Tower, Event::Vault, Event::Maze, Event::Joe, Event::Realm];

/// The last throne and its level from zero. The winner's throne is better than any own one, and everyone has the very first one.
pub fn last(me: &Account) -> (&'static str, i64) {
    let level = |id: &str| me.honours.get(id).map(|_| 0).or(me.thrones.get(id).copied());
    rules().thrones.iter().rev().find_map(|throne| Some((throne.id.as_str(), level(&throne.id)?))).unwrap_or((&first().id, 0))
}

pub fn step(me: &Account) -> &'static Step {
    let (id, level) = last(me);
    let throne = rules().thrones.iter().find(|throne| throne.id == id).unwrap_or(first());
    &throne.levels[(level as usize).min(throne.levels.len() - 1)]
}

pub fn health(me: &Account) -> i64 {
    step(me).health
}

/// The first `count` steps are already passed.
pub fn reach(me: &mut Account, count: usize) {
    me.thrones = steps().take(count.max(1)).map(|(id, level, _)| (id.to_owned(), level)).collect();
}

/// One button for everything: upgrades the last throne, and if it cannot get any better, creates the next one.
pub fn create(me: &mut Account, free: bool) {
    let owned = |id: &str| me.thrones.get(id).copied().unwrap_or(if id == first().id { 0 } else { -1 });
    let Some((id, level, next)) = steps().find(|(id, level, _)| *level > owned(id)) else { return };
    let enough = next.artifacts.iter().all(|(kind, count)| me.artifacts.get(kind).copied().unwrap_or(0) >= *count);
    if !free && (!enough || !me.pay_gold(next.price)) {
        return;
    }
    if !free {
        next.artifacts.iter().for_each(|(kind, count)| *me.artifacts.entry(*kind).or_default() -= count);
    }
    me.thrones.entry(first().id.clone()).or_default();
    me.thrones.insert(id.into(), level);
    me.parcel(format!("{id}-{level}"), What::Throne { throne: id.into() });
}

/// The winner's throne passes to the new holders, and the previous ones lose it.
pub fn pass_on(world: &mut World, throne: &str, winners: &[Id]) {
    let changed: Vec<Id> = world.accounts.values().filter(|one| one.honours.contains_key(throne) != winners.contains(&one.id)).map(|one| one.id.clone()).collect();
    for id in changed {
        let one = world.edit(&id).expect("there is an account");
        if one.honours.remove(throne).is_none() {
            honour(one, throne);
        }
    }
}

pub fn honour(me: &mut Account, throne: &str) {
    if me.honours.insert(throne.into(), now()).is_none() && throne != KING {
        me.parcel(format!("{throne}-{}", now() as i64), What::Throne { throne: throne.into() });
    }
}

/// The current King of Kings.
pub fn king(world: &World) -> Option<&Account> {
    world.accounts.values().find(|one| one.honours.contains_key(KING))
}

/// Buys the missing gold, emeralds and artifacts for orbs. `false`: not enough orbs.
pub fn buy(me: &mut Account, gold: i64, emeralds: i64, artifacts: &[(i64, i64)]) -> bool {
    let price: i64 = artifacts.iter().map(|(kind, count)| artifact_price(*kind).unwrap_or(0) * count).sum();
    let paid = me.pay_orbs((gold + GOLD_PER_ORB - 1) / GOLD_PER_ORB + emeralds * ORBS_PER_EMERALD + rush::price(me, Cut::Item, price));
    if paid {
        me.add_gold(gold);
        me.emeralds += emeralds;
        artifacts.iter().for_each(|(kind, count)| *me.artifacts.entry(*kind).or_default() += count);
    }
    paid
}

/// The artifact wheel once more for orbs: the new artifact replaces the one that came up.
pub fn spin_again(me: &mut Account) {
    let Some(old) = me.artifact.clone() else { return };
    if me.pay_orbs(totem::spin_price(old.spins)) {
        me.artifact = Some(Spun { kind: totem::spin_artifact(me.totem.level), spins: old.spins + 1, ..old });
    }
}

/// Gives what the wheel stopped on.
pub fn keep(me: &mut Account) {
    if let Some(spun) = me.artifact.take() {
        *me.artifacts.entry(spun.kind).or_default() += spun.count;
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// Before an expensive purchase the client buys what is missing: 1 kind (1 money, 2 artifact), 2 how much, 3 which money (1 gold, 4 emeralds),
/// 4 which artifact; 3-7 big event tickets. It deducts its orbs itself.
pub fn buy_missing(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let (mut gold, mut emeralds, mut artifacts) = (0, 0, vec![]);
    for thing in ask.sub(24).msgs(1) {
        let count = thing.int(2).unwrap_or(0);
        match (thing.int(1), thing.int(3), thing.int(4)) {
            _ if !(1..=i64::from(i32::MAX)).contains(&count) => return ok(),
            (Some(kind @ 3..=7), ..) => drop(events::buy(me, TICKETS[kind as usize - 3], count)),
            (Some(1), Some(1), _) => gold += count,
            (Some(1), Some(4), _) => emeralds += count,
            (Some(2), _, Some(kind)) if ARTIFACTS.contains(&kind) => artifacts.push((kind, count)),
            _ => return ok(),
        }
    }
    buy(me, gold, emeralds, &artifacts);
    ok()
}

/// A magic item from the shop. On the reply the client shows anew everything the thief has.
pub fn buy_artifact(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let kind = ARTIFACTS.into_iter().zip(CODES).find(|(_, code)| *code == ask.sub(48).text(1)).map(|(kind, _)| kind);
    let sold = kind.is_some_and(|kind| buy(me, 0, 0, &[(kind, 1)]));
    msg! { answer::STORE => msg! { 1 => sold, 2 => user::info(world, me) } }
}

/// The tutorial asks for the very first throne for free.
pub fn craft(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    create(me, ask.sub(59).flag(1) && me.thrones.is_empty());
    user::fresh(world, me)
}

/// The wheel always waits for a reply: if there is nothing to spin for, let it stop on the same.
pub fn spin(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    spin_again(me);
    msg! { answer::ARTIFACT => msg! { 1 => me.artifact.as_ref().map_or(1, |spun| spun.kind) } }
}

/// The wheel was closed: only now does the item counter grow.
pub fn close_wheel(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    keep(me);
    user::fresh(world, me)
}
