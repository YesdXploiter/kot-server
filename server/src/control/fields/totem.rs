//! Totem: gems, teeth and ritual.

use serde_json::Value;

use crate::account::{Account, Gem, Totem};
use crate::control::commands::Answer;
use crate::game::{gems as storage, ritual as rituals};
use crate::rules::totem as totems;
use crate::world::World;
use super::*;

pub(super) fn cells(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let cells = whole(value, "Storage cells bought", 0, totems::CELL_PRICES.len() as i64)?;
    if me.gems.iter().any(|gem| (totems::STORAGE + cells..me.cell_count()).contains(&gem.slot)) {
        return Err("Remove the gems from the last cells first".into());
    }
    storage::set_cells(me, cells);
    Ok(format!("cells {}", me.cell_count()))
}

/// Which totem in order: sockets, teeth and ritual rewards depend on it.
pub(super) fn totem(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let level = whole(value, "Totem", 1, TOTEM_MOST)?;
    if me.ritual.is_some() {
        return Err("Finish or break off the ritual first".into());
    }
    if level != me.totem.level {
        me.totem = Totem::new(level);
    }
    // There may be fewer sockets now: the extra gems go to storage
    let end = me.cell_count() + me.totem_spec().sockets;
    while let Some(n) = me.gems.iter().position(|gem| gem.slot >= end) {
        me.gems[n].slot = me.free_cell().ok_or("The gems from the totem don't fit into the storage")?;
    }
    Ok(format!("totem {level}"))
}

/// How many totem teeth are broken.
pub(super) fn teeth(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let all = me.totem_spec().teeth;
    let broken = whole(value, "Broken teeth", 0, if me.ritual.is_some() { all - 1 } else { all })?;
    me.totem.broken.clear();
    for _ in 0..broken {
        me.totem.broken.push(totems::next_tooth(all, &me.totem.broken));
    }
    Ok(format!("broken teeth {broken} of {all}"))
}

/// How many times the totem has already been restored: the next price depends on it.
pub(super) fn restored(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.totem.restored = whole(value, "Totem restorations", 0, RESTORED_MOST)?;
    Ok(format!("totem restorations {}", me.totem.restored))
}

/// Gems as they should become: [{slot, value, colour}].
pub(super) fn gems(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let cells = me.cell_count();
    let places = 0..cells + me.totem_spec().sockets;
    let mut gems: Vec<Gem> = vec![];
    for one in value.as_array().ok_or("Gems: a list is needed")? {
        let number = |name: &str| one.get(name).and_then(Value::as_i64);
        let (Some(slot), Some(value), Some(colour)) = (number("slot"), number("value"), number("colour")) else {
            return Err("Gem: a place, a rating and a colour are needed".into());
        };
        if !places.contains(&slot) || gems.iter().any(|gem| gem.slot == slot) {
            return Err("Two gems in one place or there is no such place".into());
        }
        if !(1..=totems::GEM_MOST).contains(&value) || !(1..=totems::COLOURS.len() as i64).contains(&colour) {
            return Err("Gem: wrong rating or colour".into());
        }
        gems.push(Gem { slot, value, colour });
    }
    // The order stays as before, new ones at the end: the colour of the ritual reward depends on it
    gems.sort_by_key(|gem| me.gems.iter().position(|old| old.slot == gem.slot).unwrap_or(usize::MAX));
    let burning = |gems: &[Gem]| {
        let mut found: Vec<Gem> = gems.iter().filter(|gem| gem.slot >= cells).cloned().collect();
        found.sort_by_key(|gem| gem.slot);
        found
    };
    if rituals::runs(me) && burning(&gems) != burning(&me.gems) {
        return Err("The gems are burning in a ritual: finish it or break it off first".into());
    }
    me.gems = gems;
    Ok(format!("gems {}", me.gems.len()))
}

/// `finish` - complete it at once and for free, `drop` - interrupt, the gems stay in the totem.
pub(super) fn end_ritual(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    if rituals::ready(me).is_some() {
        return Err("The ritual is over: the gem only has to be taken in the game".into());
    }
    match value.as_str() {
        Some("start") => Ok(String::new()),
        Some("finish" | "drop") if me.ritual.is_none() => Err("There is no ritual".into()),
        Some("finish") if me.socket_gems().next().is_none() => Err("There are no gems in the totem: nothing to finish".into()),
        Some("finish") => {
            rituals::finish_now(me);
            Ok("ritual finished, the gem waits in the totem".into())
        }
        Some("drop") => {
            me.ritual = None;
            Ok("ritual broken off, the gems stay in the totem".into())
        }
        _ => Err("Ritual: start, finish or drop".into()),
    }
}

pub(super) fn start_ritual(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    if value.as_str() != Some("start") {
        return Ok(String::new());
    }
    if let Some(why) = rituals::obstacle(me) {
        return Err(why.into());
    }
    rituals::begin(me);
    Ok("ritual started".into())
}
