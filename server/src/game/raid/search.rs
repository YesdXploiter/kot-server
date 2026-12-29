//! Whom to rob: rivals and the dungeon as seen at the door.

use std::collections::BTreeSet;

use rand::Rng;
use sim::Dungeon;

use crate::account::{Account, Id, Met, Stone};
use crate::clock::now;
use crate::game::{guild, home, rare, ritual, skins, stickers, traps as workshop, trap_costumes, user};
use crate::luck;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::raid::*;
use crate::rules::{castle, dungeon, skins::Perk, spells::Effect, traps};
use crate::world::World;
use super::*;

/// How dissimilar two players are: 1 means ratings differ by a factor of two.
pub fn closeness(rating: i64, level: i64, other: (i64, i64)) -> f64 {
    ((rating + 300) as f64 / (other.0 + 300) as f64).log2().abs() + 0.3 * (level - other.1).abs() as f64
}

/// Whom to choose a rival from: similar in rating and level, not necessarily from one's own league.
pub(super) fn rivals_for(world: &World, me: &Account, skip: &[Id]) -> Vec<Id> {
    let mine = (me.rating(), me.level);
    let free = world.accounts.values().filter(|one| !skip.contains(&one.id) && world.refusal(one, me).is_none());
    let apart = |one: &Account| if one.level.min(me.level) > POOL { 0 } else { (one.level - me.level).abs() };
    let mut near: Vec<(bool, f64, &Account)> = free.map(|one| (apart(one) > LEVELS_APART, closeness(one.rating(), one.level, mine), one)).collect();
    near.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    near.truncate(NEAR);
    let (burning, calm): (Vec<_>, Vec<_>) = near.into_iter().map(|(.., one)| one).partition(|one| ritual::runs(one));
    let chosen = if calm.is_empty() || !burning.is_empty() && luck::chance(BURNING) { burning } else { calm };
    chosen.into_iter().map(|one| one.id.clone()).collect()
}

/// What a thief sees about the rival in front of the door. The chest addition does not change until the owner enters the game again.
pub fn look(house: &Account) -> Met {
    let own = chest_share(house.gold, house.level);
    let bonus = CHEST_LEVEL * house.level + luck::fixed(&house.id, house.seen.to_bits()).random_range(CHEST_BONUS.0..=CHEST_BONUS.1);
    let cells = house.cell_count();
    let burning = house.socket_gems().filter(|_| ritual::runs(house));
    let (dungeon, way) = home::current(house);
    let dungeon = dungeon::crystals(&dungeon, &way);
    // There are upgrades for traps that this dungeon does not have too: the client expects only those that are placed
    let stand: BTreeSet<i64> = dungeon.msgs(1).filter_map(|thing| thing.int(1)).filter(|kind| traps::is_trap(*kind)).collect();
    Met {
        id: house.id.clone(), name: house.name.clone(), level: house.level, at: now(), gold: own + bonus, own,
        gems: burning.map(|gem| Stone { socket: gem.slot - cells, value: gem.value, colour: gem.colour }).collect(),
        sockets: house.totem_spec().sockets, index: house.totem_spec().level - 1, chance: gem_risk(house), guard: if ritual::runs(house) { skins::perk(house, Perk::Ritual) } else { 0 }, door: house.castle_level(castle::LOCK), stickers: house.stickers.clone(), suits: house.trap_costumes.worn.clone(),
        dungeon: dungeon::pack(&dungeon), way,
        repair: workshop::running(house).filter(|(kind, _)| stand.contains(kind)).map(|(kind, trap)| (kind, trap.clone())).collect(),
        traps: stand.into_iter().map(|kind| (kind, house.traps.get(&kind).map_or(0, |trap| trap.done))).collect(),
        revenge: false,
    }
}

/// This dungeon through the thief's eyes: during Gem Fever it holds expensive gems.
pub fn face(me: &Account, house: &Account) -> Met {
    let mut met = look(house);
    rare::fever::enrich(me, &mut met);
    met
}

/// The dungeon as the thief runs it: traps being upgraded do not work.
pub fn guarded(met: &Met) -> Dungeon {
    let mut home = dungeon::parse(&dungeon::unpack(&met.dungeon));
    asleep(met).for_each(|number| home.objects[number as usize] = vec![dungeon::NOTHING]);
    home
}

/// Numbers of the traps being upgraded now.
pub(super) fn asleep(met: &Met) -> impl Iterator<Item = i64> {
    let home = dungeon::parse(&dungeon::unpack(&met.dungeon));
    (0..).zip(home.objects).filter(|(_, thing)| met.repair.contains_key(&i64::from(thing[0]))).map(|(number, _)| number)
}

/// The chance to steal a gem with three stars: the "Gem Defense Chance" upgrade and the defender's spell lower it.
fn gem_risk(house: &Account) -> f64 {
    let spell = house.power(Effect::Defence).map_or(0.0, |power| power.bonus);
    (STEAL_CHANCE - (house.castle_value(castle::DEFENCE) + skins::perk(house, Perk::Defence)) as f64 / 100.0 - spell).max(0.0)
}

/// The rival's dungeon on thief `me`'s screen.
pub fn met_message(world: &World, me: &Account, met: &Met) -> Msg {
    let repair = |kind| met.repair.get(&kind).map(|trap| user::timer(now() - trap.started.unwrap_or(0.0), trap.length, 3600.0));
    let mut place = dungeon::Place {
        id: &met.id, name: &met.name, level: met.level, gold: met.gold, door: met.door, dungeon: dungeon::unpack(&met.dungeon),
        gems: met.shown().iter().map(|stone| dungeon::gem(stone.socket, stone.value, stone.colour, false)).collect(),
        sockets: met.sockets, index: met.index, chance: met.chance + skill(me) as f64 / 100.0, traps: met.traps.iter().map(|(kind, level)| msg! { 1 => *kind, 2 => Maybe(repair(*kind)), 3 => *level }).collect(),
    }.message();
    place.set(14, Maybe(guild::banner_of(world, &met.id)));
    place.set(23, stickers::door(&met.stickers));
    place.set(24, trap_costumes::door(&met.suits));
    place
}

/// Remembers the rival. "Skip" costs gold.
pub fn meet(world: &World, me: &mut Account, id: &str, price: i64) {
    let Some(met) = world.accounts.get(id).map(|house| face(me, house)) else { return };
    me.recent.retain(|seen| *seen != met.id);
    me.recent.push(met.id.clone());
    me.recent.drain(..me.recent.len().saturating_sub(RECENT));
    me.rival = Some(met);
    me.add_gold(-price);
}

/// The found rival, if they can still be attacked.
pub(super) fn found<'a>(world: &World, me: &'a Account) -> Option<&'a Met> {
    let met = me.rival.as_ref()?;
    world.accounts.get(&met.id).filter(|house| world.refusal(house, me).is_none()).map(|_| met)
}
