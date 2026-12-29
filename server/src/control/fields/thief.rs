//! Who they are: name, level, character, shield, costumes, league.

use serde_json::Value;

use crate::account::{Account, Stock};
use crate::clock::{HOUR, now};
use crate::control::commands::Answer;
use crate::control::grouped;
use crate::game::{costumes as wardrobe, league as seasons, login, mines, throne as thrones};
use crate::rules::{self, costumes, league as leagues, solo as levels, throne};
use crate::world::World;
use super::*;

pub(super) fn name(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let good = login::rename(me, value.as_str().unwrap_or(""));
    if good { Ok(format!("name {}", me.name)) } else { Err("The name is empty".into()) }
}

pub(super) fn level(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    (me.level, me.xp) = (whole(value, "Level", 1, rules::LEVEL_MOST)?, 0);
    if me.is_bot() {
        me.works.clear();
        crate::bots::create::equip(me);
    }
    mines::start_new(me);
    Ok(format!("level {}", me.level))
}

/// Bot stamina in percent. Skill is never above the ceiling.
pub(super) fn mind(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let script = me.script.as_mut().ok_or("Only bots have skill")?;
    let share = |count: i64| count as f64 / 100.0;
    for (what, count) in counts(value, "Bot's stamina", 0, |what| MIND.iter().find(|(name, ..)| *name == what).map(|(_, _, most)| *most))? {
        match what.as_str() {
            "skill" => script.skill = share(count),
            "peak" => script.peak = share(count),
            "swing" => script.swing = share(count),
            _ => script.energy = Stock { left: share(count), at: now() },
        }
    }
    if script.skill > script.peak {
        return Err("Skill can't be above the ceiling".into());
    }
    Ok(format!("skill {:.0}% of {:.0}%", script.skill * 100.0, script.peak * 100.0))
}

pub(super) fn shield(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let hours = whole(value, "Shield, hours", 0, SHIELD_HOURS_MOST)?;
    me.shield = if hours > 0 { now() + hours as f64 * HOUR } else { 0.0 };
    Ok(if hours > 0 { format!("shield for {hours} h") } else { "shield removed".into() })
}

/// Step number, counting the levels of all regular thrones in a row from one, followed by the winners' thrones. There is only one king.
pub(super) fn throne_step(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    let own = throne::steps().count();
    let step = whole(value, "Throne", 1, (own + throne::HONOURS.len()) as i64)? as usize;
    me.honours.clear();
    match step.checked_sub(own + 1).map(|n| throne::HONOURS[n]) {
        Some(honour) => {
            if honour == throne::KING {
                thrones::pass_on(world, honour, &[]);
            }
            me.honours.insert(honour.into(), now());
        }
        None => thrones::reach(me, step),
    }
    Ok(format!("throne: step {step}"))
}

/// All the player's costumes. The regular one is always there.
pub(super) fn costume_list(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let mut own = vec![costumes::START.to_owned()];
    for id in value.as_array().ok_or("Costumes: a list is needed")? {
        let id = id.as_str().filter(|id| costumes::costume(id).is_some()).ok_or_else(|| format!("There is no costume {id}"))?;
        if !own.iter().any(|have| have == id) {
            own.push(id.into());
        }
    }
    if !own.contains(&me.costume) {
        me.costume = costumes::START.into();
    }
    me.costumes = own;
    Ok(format!("costumes {}", me.costumes.len()))
}

pub(super) fn costume(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let id = value.as_str().unwrap_or("");
    wardrobe::put_on(me, id);
    if me.costume == id { Ok("costume put on".into()) } else { Err("The player doesn't have this costume".into()) }
}

/// How many solo levels are completed in a row. New ones get three stars.
pub(super) fn solo(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let passed = whole(value, "Single levels", 0, levels::count())?;
    me.solo.retain(|number, _| *number <= passed);
    for number in 1..=passed {
        let level = me.solo.entry(number).or_default();
        level.stars = if level.stars > 0 { level.stars } else { 3 };
    }
    Ok(format!("single levels {passed}"))
}

pub(super) fn league(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    let (number, worth) = (whole(value, "League", 1, leagues::count())?, me.rating());
    let title = &leagues::league(number).title;
    if number == me.league_number() {
        return Ok(title.clone());
    }
    if let Some(goal) = me.league_goal(number).filter(|goal| worth >= *goal) {
        return Err(format!("{title}: thieves leave it with {}, and these gems are worth {}. Remove some gems or choose a higher league", grouped(goal), grouped(worth)));
    }
    seasons::transfer(world, me, number);
    Ok(title.clone())
}
