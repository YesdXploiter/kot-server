//! Edit from the panel: everything the server owner changed on the card is saved at once.
//!
//! The panel sends the edit along with the marks (`marks`) it saw when the edit was started. Right before writing, the server
//! compares them with the current ones. Nothing related has changed - the edit is written, and the player is disconnected and logs in with it.
//! Something has changed - the account is frozen: the player cannot log in or change anything until the server owner decides whose
//! record is right. If there is no decision within `HOLD` seconds, everything stays as the player has it.
//!
//! An edit that only adds things reaches a player who is online as a gift (`gifts`): no need to disconnect or compare anything.

use serde_json::{Map, Value, json};

use super::commands::{Args, disconnect, find, post, raiding};
use super::fields::{FIELDS, change};
use super::gifts::gifts;
use crate::account::Account;
use crate::clock::now;
use crate::rules::dungeon;
use crate::server::Server;
use crate::world::World;

pub const HOLD: f64 = 5.0 * 60.0;

pub enum Outcome {
    Saved(String),
    /// Cannot be saved like this: the error is in the edit itself.
    Wrong(String),
    /// A raid is in progress. It can be interrupted by sending `interrupt`.
    Busy(&'static str),
    /// These parts of the account changed while they were being edited.
    Conflict(Vec<&'static str>),
}

/// Marks of the account's parts. Time by itself does not change them.
pub fn marks(one: &Account) -> Map<String, Value> {
    let parts = [
        ("gold", json!(one.gold)), ("orbs", json!(one.orbs)), ("emeralds", json!(one.emeralds)), ("tears", json!(one.tears)), ("quests", json!([one.quests, one.maze])), ("daily", json!(one.daily)), ("hall", json!(one.hall)), ("picks", json!([one.lock_picks.left, one.lock_picks.at, one.spare_picks as f64])),
        ("home", json!(dungeon::number(&one.home))), ("gems", json!([one.gems, one.cells, one.totem])), ("ritual", json!(one.ritual)), ("shield", json!(one.shield)),
        ("name", json!(one.name)), ("level", json!([one.level, one.xp])), ("league", json!(one.league_number())),
        // Skill slowly grows on its own, stamina drains: this is not someone else's edit
        ("spells", json!(one.spells)), ("mind", json!(one.script.as_ref().map(|script| [script.peak, script.swing]))), ("stickers", json!(one.stickers)), ("artifacts", json!(one.artifacts)), ("potions", json!(one.potions)),
        ("tokens", json!(one.tokens)), ("glory", json!(one.glory)), ("throne", json!([json!(one.thrones), json!(one.honours)])), ("castle", json!([json!(one.castle), json!(one.works)])), ("trap_set", json!([json!(one.trap_set), json!(one.slots)])), ("traps", json!(one.traps)), ("architect", json!(one.architect)), ("cards", json!(one.cards)),
        ("costumes", json!([one.costumes, one.costume])), ("skins", json!([one.skins, one.skin])), ("trap_costumes", json!(one.trap_costumes)), ("doors", json!(one.doors)), ("party", json!(one.party)), ("bazaar", json!(one.bazaar)), ("stars", json!(one.stars.had)), ("suns", json!(one.suns)), ("blessings", json!(one.blessings)), ("spinner", json!(one.spinner)), ("runner", json!(one.runner)), ("pass", json!(one.pass)), ("contracts", json!(one.contracts)), ("fair", json!(one.fair)), ("guest", json!(one.guest)), ("cup", json!(one.cup)), ("solo", json!(one.solo.iter().map(|(n, level)| (n, level.stars)).collect::<Vec<_>>())),
    ];
    parts.into_iter().map(|(name, value)| (name.into(), value.to_string().into())).collect() // as text: fractional numbers arrive without loss
}

/// `account`, `set` - new values of fields from `fields::FIELDS`, `marks` - the marks, `interrupt` - interrupt a raid if one is in progress.
pub fn save(server: &Server, args: &Args) -> Outcome {
    let object = |name: &str| args.0.get(name).and_then(Value::as_object).cloned().unwrap_or_default();
    let (set, seen) = (object("set"), object("marks"));
    let mut world = server.world();
    let who = args.0.get("account").and_then(Value::as_str).unwrap_or("");
    let id = match find(&world, who) {
        Ok(id) => id,
        Err(why) => return Outcome::Wrong(why),
    };
    let interrupt = args.0.get("interrupt").and_then(Value::as_bool).unwrap_or(false);
    let outcome = world.with(&id, |world, me| {
        if let Some(gifts) = gifts(me, &set).filter(|_| world.online(me)) {
            // The edit is checked on a copy, and the player gets the things when the gift is opened
            return match change(world, &mut me.clone(), &set) {
                Ok(text) => {
                    gifts.into_iter().for_each(|gift| post(me, gift));
                    Outcome::Saved(format!("{}: gift, {text}", me.name))
                }
                Err(why) => Outcome::Wrong(why),
            };
        }
        if let Some(why) = raiding(world, me).filter(|_| !interrupt) {
            return Outcome::Busy(why);
        }
        let real = marks(me);
        let mut related: Vec<&'static str> = FIELDS.iter().filter(|field| set.contains_key(field.name)).flat_map(|field| field.parts).copied().collect();
        related.sort_unstable();
        related.dedup();
        related.retain(|part| seen.get(*part) != real.get(*part));
        if !related.is_empty() {
            disconnect(world, me);
            me.frozen = now() + HOLD;
            return Outcome::Conflict(related);
        }
        let name = me.name.clone();
        match change(world, me, &set) {
            Ok(text) => {
                me.frozen = 0.0;
                Outcome::Saved(format!("{name}: {text}{}", disconnect(world, me)))
            }
            Err(why) => Outcome::Wrong(why),
        }
    }).expect("the account is found");
    match &outcome {
        Outcome::Saved(text) => world.tell(Some(&id), text.clone()),
        Outcome::Conflict(_) => {
            let text = format!("{}: the player changed something during the edit, the account is frozen", world.accounts[&id].name);
            world.tell(Some(&id), text);
        }
        _ => {}
    }
    match server.store.save_deed(&mut world) {
        Ok(()) => outcome,
        Err(error) => Outcome::Wrong(format!("Not written to disk: {error}")),
    }
}

/// Time is up and there is no decision: the player owns their record again.
pub fn thaw(world: &mut World) {
    let over: Vec<_> = world.accounts.values().filter(|one| one.frozen > 0.0 && !one.is_frozen()).map(|one| one.id.clone()).collect();
    for id in over {
        let one = world.edit(&id).expect("there is an account");
        one.frozen = 0.0;
        let text = format!("{}: no decision for {} minutes, everything stays as the player had it", one.name, HOLD as i64 / 60);
        world.tell(Some(&id), text);
    }
}
