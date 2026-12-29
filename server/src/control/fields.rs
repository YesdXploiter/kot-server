//! What can be changed in an account. There is one table both for edits from the panel and for the `set` command.

mod contests;
mod home;
mod stock;
mod thief;
mod totem;

use serde_json::{Map, Value};

use super::commands::Answer;
use super::grouped;
use crate::account::{Account, Target};
use crate::game::raid;
use crate::rules::hall::Sphere;
use crate::world::World;
use contests::*;
use home::*;
use thief::*;
use totem::*;

pub use stock::*;

/// Lock picks, artifacts and potions of one kind. One "Chanced Bundle" gives up to a thousand lock picks.
pub const THINGS_MOST: i64 = 99_999;
pub const VAULT_MOST: i64 = 1_000_000_000;

/// Event and tournament points.
pub const POINTS_MOST: i64 = 1_000_000_000;
const SHIELD_HOURS_MOST: i64 = 7 * 24;

/// For how many days the Architect and "Lock Breaker Cards" can be switched on.
pub const TERM_MOST: i64 = 365;
pub const TOTEM_MOST: i64 = 100;
pub const GLORY_MOST: i64 = 999_999;
pub const RESTORED_MOST: i64 = 99;
pub const RACE_PAUSE_MOST: i64 = 24 * 60;

/// Bot stamina: name and limit in percent.
pub const MIND: [(&str, &str, i64); 4] = [("skill", "Skill", 100), ("peak", "Skill ceiling", 100), ("swing", "Spread", 50), ("energy", "Stamina", 100)];
pub const SPHERES: [(&str, &str, Sphere); 2] = [("common", "Sphere of Bounty", Sphere::Common), ("perfect", "Perfect Sphere", Sphere::Perfect)];

pub struct Field {
    pub name: &'static str,
    /// Parts of the account (`marks`) the edit depends on.
    pub parts: &'static [&'static str],
    /// Returns what came of it. An empty reply - there was nothing to do.
    set: fn(&mut World, &mut Account, &Value) -> Answer,
}

const fn field(name: &'static str, parts: &'static [&'static str], set: fn(&mut World, &mut Account, &Value) -> Answer) -> Field {
    Field { name, parts, set }
}

/// Applied in order, first what the rest depends on. League is last: it touches other records too, so by
/// then the whole edit has already been checked.
pub const FIELDS: [Field; 69] = [
    field("name", &["name"], name),
    field("level", &["level"], level),
    field("mind", &["mind"], mind),
    field("gold", &["gold"], gold),
    field("orbs", &["orbs"], orbs),
    field("picks", &["picks"], picks),
    field("emeralds", &["emeralds"], emeralds),
    field("tears", &["tears"], tears),
    field("key", &["quests"], key),
    field("quests", &["quests"], quests),
    field("days", &["daily"], days),
    field("weeks", &["daily"], weeks),
    field("artifacts", &["artifacts"], artifacts),
    field("potions", &["potions"], potions),
    field("tokens", &["tokens"], tokens),
    field("glory", &["glory"], glory),
    field("shield", &["shield"], shield),
    field("throne", &["throne"], throne_step),
    field("castle", &["castle"], upgrades),
    field("traps", &["traps"], traps),
    field("architect", &["architect"], architect),
    field("silver_card", &["cards"], |_, me, value| card(me, 0, "Silver Card", value)),
    field("golden_card", &["cards"], |_, me, value| card(me, 1, "Golden Card", value)),
    field("costumes", &["costumes"], costume_list),
    field("costume", &["costumes"], costume),
    field("solo", &["solo"], solo),
    field("ritual", &["gems", "ritual"], end_ritual),
    field("cells", &["gems", "ritual"], cells),
    field("home", &["home"], home),
    field("totem", &["gems", "ritual"], totem),
    field("trap_set", &["trap_set"], trap_set), // after the dungeon and the totem: a new place starts with the first set
    field("teeth", &["gems", "ritual"], teeth),
    field("restored", &["gems", "ritual"], restored),
    field("gems", &["gems", "ritual"], gems),
    field("ritual", &["gems", "ritual"], start_ritual),
    field("vault", &["hall"], vault),
    field("spheres", &["hall"], spheres),
    field("uniques", &["hall"], uniques),
    field("spells", &["spells"], spells),
    field("boosts", &["spells"], boosts),
    field("slots", &["stickers"], slots),
    field("stickers", &["stickers"], sticker_counts),
    field("skins", &["skins"], skin_list),
    field("skin", &["skins"], skin),
    field("doors", &["doors"], doors),
    field("coins", &["party"], coins),
    field("postcards", &["party"], postcards),
    field("trap_costumes", &["trap_costumes"], trap_suits),
    field("bazaar", &["bazaar"], new_goods),
    field("stars", &["stars"], stars),
    field("suns", &["suns"], suns),
    field("strong", &["suns"], strong_suns),
    field("secret", &["gems", "ritual", "suns"], secret_step),
    field("blessings", &["blessings"], blessings),
    field("spins", &["spinner"], spins),
    field("race", &["runner"], race),
    field("pause", &["runner"], race_pause),
    field("premium", &["pass"], premium),
    field("boost", &["pass"], boost),
    field("missions", &["pass"], missions),
    field("pass", &["pass"], pass_stars),
    field("contracts", &["contracts"], contract_list),
    field("fame", &["contracts"], fame),
    field("tickets", &["fair"], tickets_left),
    field("points", &["fair"], points),
    field("booster", &["fair"], booster),
    field("sticks", &["guest"], sticks),
    field("score", &["cup"], score),
    field("league", &["league", "gems"], league),
];

pub const NAMES: [&str; FIELDS.len()] = {
    let (mut names, mut n) = ([""; FIELDS.len()], 0);
    while n < names.len() {
        names[n] = FIELDS[n].name;
        n += 1;
    }
    names
};

/// Writes the whole edit or nothing.
pub fn change(world: &mut World, me: &mut Account, set: &Map<String, Value>) -> Answer {
    if set.is_empty() {
        return Err("Nothing to change".into());
    }
    if let Some(extra) = set.keys().find(|name| !NAMES.contains(&name.as_str())) {
        return Err(if extra == "rating" { "Rating is the sum of the gems: change the gems".into() } else { format!("Unknown field \"{extra}\"") });
    }
    check_robbed(world, me)?;
    let before = me.clone();
    let mut done = vec![];
    for (field, value) in FIELDS.iter().filter_map(|field| Some((field, set.get(field.name)?))) {
        match (field.set)(world, me, value) {
            Ok(text) => done.push(text),
            Err(why) => {
                *me = before;
                return Err(why);
            }
        }
    }
    forget_rehearsals(world, me);
    done.retain(|text| !text.is_empty());
    if me.rating() != before.rating() {
        done.push(format!("rating {}", grouped(me.rating())));
    }
    if me.league_goal(me.league_number()).is_some_and(|goal| me.rating() >= goal) {
        done.push("the rating is enough for the next league, the thief moves up soon".into());
    }
    Ok(done.join(", "))
}

pub fn check_robbed(world: &World, me: &Account) -> Result<(), String> {
    let robbed = |one: &Account| raid::is_busy(one) && matches!(&one.raid, Some(raid) if matches!(&raid.target, Target::Rival(met) if met.id == me.id));
    if world.people().any(robbed) { Err("A player is raiding this dungeon right now: wait until the raid ends".into()) } else { Ok(()) }
}

/// This bot's runs through other homes were played by its former self: with different skill, throne and health.
fn forget_rehearsals(world: &mut World, me: &Account) {
    for ready in world.prepared.values_mut() {
        ready.runs.remove(&me.id);
    }
    for id in world.people_ids() {
        if world.accounts[&id].order.as_ref().is_some_and(|order| order.thief == me.id) {
            let order = world.edit(&id).and_then(|one| one.order.as_mut()).expect("there is an order");
            (order.ready, order.round) = (None, 0);
        }
    }
}

pub fn whole(value: &Value, title: &str, least: i64, most: i64) -> Result<i64, String> {
    value.as_i64().filter(|value| (least..=most).contains(value))
        .ok_or_else(|| format!("{title}: a whole number from {} to {} is needed", grouped(least), grouped(most)))
}

/// `{what: how many}`; whatever is not here is left unchanged. `most` - limit for each, `None` - there is no such thing.
fn counts(value: &Value, title: &str, least: i64, most: impl Fn(&str) -> Option<i64>) -> Result<Vec<(String, i64)>, String> {
    value.as_object().ok_or_else(|| format!("{title}: {{what: how many}} is needed"))?.iter().map(|(what, count)| {
        let most = most(what).ok_or_else(|| format!("{title}: there is no \"{what}\""))?;
        Ok((what.clone(), whole(count, title, least, most)?))
    }).collect()
}
