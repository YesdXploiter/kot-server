//! Home: traps, tower, skins, stickers, cells.

use serde_json::Value;

use crate::account::{Account, TrapState};
use crate::clock::{DAY, now};
use crate::control::commands::Answer;
use crate::designer;
use crate::game::{cards, castle, home as house, quests as daily_quests, random_traps as dice, skins as looks, trap_costumes as finery, traps as workshop};
use crate::rules::{cards::CARDS, castle as castles, dungeon, random_traps, skins, stickers, totem as totems, trap_costumes::suit, traps as kinds};
use crate::world::World;
use super::*;

/// Upgrade levels counting from one, as the player sees them. A running upgrade of the same kind is interrupted.
pub(super) fn upgrades(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let levels = counts(value, "Castle", 1, |id| castles::upgrade(id).map(castles::Upgrade::levels))?;
    me.settle_stocks();
    for (id, level) in levels {
        me.works.retain(|work| work.name != id);
        me.castle.insert(id, level - 1);
    }
    me.castle.retain(|_, level| *level > 0);
    match castles::all().find(|one| me.castle_level(&one.id) > 0 && !castle::is_open(me, one)) {
        Some(one) if !daily_quests::opened(me) && castles::branch_of(&one.id) == castles::Branch::Tree => Err("The Tree of Tears is still closed: the mission about the thief's level opens it".into()),
        Some(one) => Err(format!("\"{}\" is still closed: first upgrade the one before it to level {}", one.title, castles::GATE)),
        None => Ok("castle changed".into()),
    }
}

pub(super) fn traps(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let own = workshop::kinds(me);
    let most = |kind: &str| kinds::trap(kind.parse().ok().filter(|kind| own.contains(kind))?).map(|trap| trap.damage.len() as i64);
    for (kind, level) in counts(value, "Traps", 1, most)? {
        me.traps.insert(kind.parse().expect("the kind is checked"), TrapState { done: level - 1, ..TrapState::default() });
    }
    Ok("traps changed".into())
}

/// For how many more days the Architect is hired.
pub(super) fn architect(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let days = whole(value, "Architect, days", 0, TERM_MOST)?;
    me.architect = if days > 0 { now() + days as f64 * DAY } else { 0.0 };
    Ok(if days > 0 { format!("Architect for {days} d") } else { "no Architect".into() })
}

/// For how many more days the "Lock Breaker Card" is active.
pub(super) fn card(me: &mut Account, number: usize, title: &str, value: &Value) -> Answer {
    let days = whole(value, title, 0, TERM_MOST)?;
    cards::set(me, CARDS[number].id, days as f64 * DAY);
    Ok(if days > 0 { format!("{title} for {days} d") } else { format!("{title} removed") })
}

/// Dungeon by number from the common list. Totem and gems move along with the owner.
pub(super) fn home(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let number = whole(value, "Dungeon", 1, i64::MAX)?;
    if workshop::running(me).next().is_some() {
        return Err("Wait until the trap upgrade ends".into());
    }
    house::settle_in(me, dungeon::place(number as usize).ok_or("There is no such dungeon")?);
    designer::notify(me);
    Ok(format!("dungeon {number}"))
}

/// Trap set: one of the two ready-made ones or the random one. Random ones are placed in the home right away.
pub(super) fn trap_set(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let set = whole(value, "Trap set", 1, totems::TRAP_SETS.len() as i64)?;
    if !house::sets(me.totem.level).contains(&set) {
        return Err("The first dungeon has only one set".into());
    }
    if workshop::running(me).next().is_some() {
        return Err("Wait until the trap upgrade ends".into());
    }
    let fresh = !me.trap_sets.contains(&set);
    house::take_set(me, set);
    if fresh && set == random_traps::SET && !dice::build(me) {
        return Err("The random traps could not be placed, try again".into());
    }
    Ok(format!("trap set {set}"))
}

pub(super) fn slots(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.stickers.slots = whole(value, "Sticker places", 1, stickers::SLOTS_MOST)?;
    me.stickers.stuck.truncate(me.stickers.slots as usize);
    Ok(format!("sticker places {}", me.stickers.slots))
}

/// How many stickers of each kind there are. Excess ones are removed from the door.
pub(super) fn sticker_counts(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.stickers.own.extend(counts(value, "Stickers", 0, |id| stickers::sticker(id).map(|_| THINGS_MOST))?);
    let mut left = me.stickers.own.clone();
    me.stickers.stuck.retain(|one| left.get_mut(&one.id).is_some_and(|count| { *count -= 1; *count >= 0 }));
    me.stickers.own.retain(|_, count| *count > 0);
    Ok("stickers changed".into())
}

/// Bought and gifted dungeon skins. Those unlocked with level are there even without this list.
pub(super) fn skin_list(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let mut own: Vec<String> = vec![];
    for id in value.as_array().ok_or("Skins: a list is needed")? {
        let id = id.as_str().filter(|id| skins::skin(id).is_some()).ok_or_else(|| format!("There is no skin {id}"))?;
        if !own.iter().any(|have| have == id) {
            own.push(id.into());
        }
    }
    me.skins = own;
    if !skins::skin(&me.skin).is_some_and(|one| looks::owns(me, one)) {
        me.skin = skins::START.into();
    }
    Ok("dungeon skins changed".into())
}

pub(super) fn skin(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let one = value.as_str().and_then(skins::skin).ok_or("There is no such skin")?;
    if looks::wear(me, one.id) { Ok(format!("dungeon skin \"{}\"", one.title)) } else { Err(format!("The player doesn't have the skin \"{}\"", one.title)) }
}

/// Improved skin doors: 1 has it, 0 does not.
pub(super) fn doors(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    for (id, have) in counts(value, "Doors", 0, |id| skins::skin(id).filter(|one| one.door.is_some()).map(|_| 1))? {
        me.doors.retain(|own| *own != id);
        if have > 0 {
            me.doors.push(id);
        }
    }
    Ok("upgraded doors changed".into())
}

/// Trap outfits: 0 none, 1 owned, 2 worn.
pub(super) fn trap_suits(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    for (id, state) in counts(value, "Trap costumes", 0, |id| suit(id).map(|_| 2))? {
        let mine = &mut me.trap_costumes;
        mine.own.retain(|own| *own != id);
        mine.worn.retain(|_, worn| *worn != id);
        if state > 0 {
            mine.own.push(id.clone());
        }
        if state > 1 {
            finery::wear(me, &id);
        }
    }
    Ok("trap costumes changed".into())
}
