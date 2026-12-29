//! Ordered raids and trap layout.

use serde_json::Value;

use crate::account::{Account, GemWish, Wish};
use crate::bots::{compose::DEATHS_MOST, orders};
use crate::clock::now;
use crate::control::fields;
use crate::designer;
use crate::game::raid;
use crate::rules::{castle, raid::THEFT_LESSON, totem};
use crate::world::World;
use super::*;

/// The home cannot be kept closed to its owner for longer, minutes.
pub const SIEGE_MOST: i64 = 60;

pub(super) fn raid_command(world: &mut World, me: &mut Account, args: &Args) -> Answer {
    let won = match args.text("outcome") {
        None => None,
        Some("win") => Some(true),
        Some("fail") => Some(false),
        _ => return Err("Outcome: win or fail".into()),
    };
    let gem = match args.text("gem") {
        None => GemWish::Luck,
        Some("take") => GemWish::Take,
        Some("leave") => GemWish::Leave,
        _ => return Err("Gem: take or leave".into()),
    };
    let won = match (won, gem) {
        (Some(false), GemWish::Take | GemWish::Leave) => return Err("A thief who died won't get to the gem".into()),
        (_, GemWish::Take | GemWish::Leave) => Some(true),
        (won, GemWish::Luck) => won,
    };
    let thief = args.text("thief").map(|who| if who == me.id { Ok(me.id.clone()) } else { find(world, who) }).transpose()?;
    if me.is_bot() && thief.as_ref() == Some(&me.id) {
        return Err("A bot can't rob its own dungeon".into());
    }
    if thief.as_ref().is_some_and(|id| world.accounts.get(id).is_none_or(|one| !one.is_bot())) {
        return Err("Only a bot can be sent".into());
    }
    if me.is_closed() || thief.as_ref().is_some_and(|id| world.accounts[id].is_closed()) {
        return Err("The account is frozen or closed".into());
    }
    if !me.learned(THEFT_LESSON) {
        return Err("The tutorial is not over yet: thieves don't come before the lesson about theft".into());
    }
    if me.siege.as_ref().is_some_and(|siege| siege.until > now()) {
        return Err("The dungeon is already being raided".into());
    }
    raid::finish_siege(world, me, false);
    let potions = match args.0.get("potions") {
        None | Some(Value::Null) => None,
        Some(value) => Some(potions(value)?),
    };
    let wish = Wish {
        won, gem, potions, deaths: args.whole("deaths", "Deaths", 0, DEATHS_MOST as i64)?.map(|deaths| deaths as usize),
        tries: args.whole("tries", "Lock attempts", 1, castle::lock_holes(me.castle_level(castle::LOCK)))?,
        seconds: args.whole("minutes", "Minutes", 1, SIEGE_MOST)?.map(|minutes| minutes as f64 * 60.0),
    };
    let thief = orders::order(world, me, thief, wish)?;
    Ok(format!("{} {}", world.accounts[&thief].name, if me.is_bot() { "starts a raid" } else { "is getting ready for a raid" }))
}

/// Potions as a list or separated by spaces, as in the console. Empty - the thief goes without potions.
pub(super) fn potions(value: &Value) -> Result<Vec<String>, String> {
    let names: Vec<String> = match value {
        Value::Array(list) => list.iter().filter_map(|name| name.as_str().map(str::to_owned)).collect(),
        _ => value.as_str().unwrap_or("").split_whitespace().filter(|name| *name != "none").map(str::to_owned).collect(),
    };
    if let Some(name) = names.iter().find(|name| !totem::POTIONS.iter().any(|(_, potion)| potion == name)) {
        return Err(format!("There is no potion {name}"));
    }
    if names.len() > totem::POTIONS_PER_RAID {
        return Err(format!("No more than {} potions per raid", totem::POTIONS_PER_RAID));
    }
    Ok(names)
}

/// The server does the search itself, in its own thread: the answer is awaited in the player's card.
pub(super) fn design(world: &mut World, me: &mut Account, args: &Args) -> Answer {
    let difficulty = match args.0.get("difficulty") {
        Some(Value::String(text)) => text.replace(',', ".").parse().ok(),
        value => value.and_then(Value::as_f64),
    };
    let difficulty = difficulty.filter(|value| sim::POSSIBLE.contains(value)).ok_or("Difficulty: a number from 2 to 8")?;
    let kinds: Vec<i32> = args.text("traps").unwrap_or("").split_whitespace().map(|kind| kind.parse().map_err(|_| "Traps: numbers separated by spaces")).collect::<Result<_, _>>()?;
    designer::order(world, me, sim::Brief { difficulty, kinds })?;
    Ok("looking for a trap layout".into())
}

pub(super) fn design_drop(world: &mut World, me: &mut Account, _: &Args) -> Answer {
    world.designs.remove(&me.id).ok_or("Nothing to look for")?;
    Ok("the search for traps is cancelled".into())
}

pub(super) fn design_use(world: &mut World, me: &mut Account, _: &Args) -> Answer {
    fields::check_robbed(world, me)?;
    Ok(format!("the traps stand in a new way, difficulty {}", designer::apply(world, me)?).replace('.', ","))
}

pub(super) fn cancel(_: &mut World, me: &mut Account, _: &Args) -> Answer {
    me.order.take().map(|_| "order cancelled".into()).ok_or_else(|| "Nothing to cancel".into())
}

/// The thief leaves with nothing, this does not go into the log.
pub(super) fn stop(world: &mut World, me: &mut Account, _: &Args) -> Answer {
    let siege = me.siege.take().ok_or("Nobody is raiding the dungeon")?;
    if siege.run.is_none() {
        raid::throw_out(world, &siege.thief, &me.id);
        if me.is_bot() && world.accounts.get(&siege.thief).is_some_and(Account::is_bot) {
            return Ok("the dungeon is open, but the thief already has the loot".into()); // bot raids on each other are resolved at once
        }
    }
    Ok("the thief left with nothing, the dungeon is open".into())
}

/// This does not affect the server owner's orders.
pub(super) fn peace(_: &mut World, me: &mut Account, args: &Args) -> Answer {
    me.peace = args.flag("on");
    Ok(if me.peace { "bots no longer attack on their own" } else { "bots attack on their own again" }.into())
}
