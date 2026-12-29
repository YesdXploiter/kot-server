//! Server owner commands. A new command is a line in `COMMANDS` and a function that returns a reply for a human.
//! Errors are for a human too.

mod access;
mod clans;
mod fairs;
mod letters;
mod news;
mod raids;
mod server;

use serde_json::{Map, Value};

use super::fields::{self, whole};
use crate::account::{Account, Id};
use crate::bots;
use crate::clock::now;
use crate::game::{league, raid};
use crate::luck;
use crate::server::Server;
use crate::world::World;
use access::*;
use clans::*;
use fairs::*;
use news::*;
use server::*;

pub use letters::*;
pub use raids::*;

pub type Answer = Result<String, String>;

pub enum Run {
    /// With an account: in the console it is written first, by number or name.
    Account(fn(&mut World, &mut Account, &Args) -> Answer),
    /// The same, but edits the record: the player is disconnected afterwards so that the game learns of the edit.
    Edit(fn(&mut World, &mut Account, &Args) -> Answer),
    Server(fn(&Server, &Args) -> Answer),
}

pub struct Command {
    pub name: &'static str,
    /// Command fields. In the console they are written in order or as `field=value`.
    pub fields: &'static [&'static str],
    pub about: &'static str,
    pub run: Run,
}

const fn account(name: &'static str, fields: &'static [&'static str], about: &'static str,
                 run: fn(&mut World, &mut Account, &Args) -> Answer) -> Command {
    Command { name, fields, about, run: Run::Account(run) }
}

const fn change(name: &'static str, fields: &'static [&'static str], about: &'static str,
                run: fn(&mut World, &mut Account, &Args) -> Answer) -> Command {
    Command { name, fields, about, run: Run::Edit(run) }
}

const fn server(name: &'static str, fields: &'static [&'static str], about: &'static str, run: fn(&Server, &Args) -> Answer) -> Command {
    Command { name, fields, about, run: Run::Server(run) }
}

pub const COMMANDS: [Command; 41] = [
    change("set", &fields::NAMES, "change anything: gold=5000 level=7 'castle={\"upgrade_lock\":3}'", |world, me, args| {
        let mut set = args.0.clone();
        set.remove("account");
        fields::change(world, me, &set)
    }),
    account("kick", &[], "kick out of the game", kick),
    account("release", &[], "unfreeze: the player can log in again, everything stays as the player has it", release),
    account("ban", &["on"], "true - forbid logging in, false - allow", ban),
    account("forgive", &[], "forget the reports about the player", forgive),
    account("graduate", &[], "mark the tutorial as completed", graduate),
    account("friend", &["who"], "make friends", friend),
    account("unfriend", &["who"], "end a friendship or remove a request", unfriend),
    change("guild", &["guild"], "put into a guild; it is created if there is none; without a name - remove from the guild", enlist),
    change("role", &["role"], "role in the guild: leader, officer or member", role),
    change("fights", &["on"], "true - takes part in the current guild battle, false - a newcomer who waits for the next one", fights),
    account("give_back", &["theft"], "return a stolen gem", give_back),
    account("letter", &LETTER, "a letter into the game, gold and orbs can be attached", letter),
    account("raid", &["thief", "outcome", "gem", "deaths", "minutes", "tries", "potions"],
            "send a bot to raid: outcome win or fail, gem take or leave, potions separated by spaces or none; the bot decides what is left out", raid_command),
    account("cancel", &[], "cancel an order to raid", cancel),
    account("design", &["difficulty", "traps"], "find a trap layout of this difficulty, from 2 to 8; traps - numbers of the traps that must be there, separated by spaces", design),
    account("design_drop", &[], "forget the layout that was found or stop looking", design_drop),
    change("design_use", &[], "put the layout that was found into the dungeon, the player gets a letter", design_use),
    account("stop", &[], "break off the raid on this dungeon", stop),
    account("peace", &["on"], "true - bots don't attack on their own, false - they do", peace),
    server("letters", &LETTER, "a letter to all players", letters),
    server("news", &["title", "text", "picture", "width", "height", "button", "link"], "a news item for all players: picture - JPEG or PNG in base64", news),
    server("code", &["code", "gold", "orbs", "picks", "tears", "emeralds", "gem", "most"], "a promo code to enter in the game's settings: gem - rating of the gem, most - how many players can use it", code),
    server("code_delete", &["code"], "remove a promo code", code_delete),
    server("news_delete", &["news"], "remove a news item", news_delete),
    server("season", &["table", "accounts"], "end the league season: at this table or for these accounts and everyone who sits with them", season),
    server("guild_set", &["guild", "name", "level", "xp", "least", "arena", "badge"], "change a guild", guild_set),
    server("disband", &["guild"], "disband a guild", disband),
    server("battle", &[], "end the guild battle", battle),
    server("fair", &["what", "hours"], "big event: tower, joe, realm, maze, vault - start it for this many hours, stop - end it and start no more, calendar - follow the calendar", fair),
    server("rare", &["what", "hours"], "rare event: craze (Guild Craziness), fever (Gold Fever), festival, red, blue, green, yellow, purple (Color Festival) - start it for this many hours, stop or calendar", rare),
    server("feast", &["what", "hours"], "postcard festival: winter, love, birthday, summer - start it for this many hours, stop or calendar", feast),
    server("rush", &["what", "hours"], "weekend event: sale (discounts), respins (cheaper theft roulette), rituals (cheaper rituals), stars (fewer stars needed), bazaar (special goods), cards (cheaper cards), mine (gold mine twice as fast), tickets (more event tickets), maze (richer Maze), costumes (costumes on the wheel) - start it for this many hours, stop or calendar", weekend),
    server("cup", &["what", "hours"], "tournament: gold, stones, red, stars... - start it for this many hours, stop or calendar", cup),
    server("close", &["minutes"], "close the server for maintenance, 0 - open it", close),
    server("prolong", &["minutes"], "make the maintenance longer, with a minus sign - shorter", prolong),
    server("delete", &["account"], "delete an account forever", delete),
    server("bots", &["count"], "add this many bots", bots),
    server("save", &[], "write everything to disk", save),
    server("reload", &[], "read the tables in content again", reload),
    server("quit", &[], "save everything and stop the server", quit),
];

pub struct Args(pub Map<String, Value>);

impl Args {
    fn whole(&self, name: &str, title: &str, least: i64, most: i64) -> Result<Option<i64>, String> {
        self.0.get(name).filter(|value| !value.is_null()).map(|value| whole(value, title, least, most)).transpose()
    }
    fn flag(&self, name: &str) -> bool {
        self.0.get(name).is_some_and(|on| on.as_bool().unwrap_or(on.as_i64() == Some(1)))
    }
    fn text(&self, name: &str) -> Option<&str> {
        self.0.get(name)?.as_str().filter(|text| !text.is_empty())
    }
    fn texts(&self, name: &str) -> Vec<&str> {
        self.0.get(name).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect()
    }
}

/// Account by number, "Player ID" or name.
pub fn find(world: &World, who: &str) -> Result<Id, String> {
    if world.accounts.contains_key(who) {
        return Ok(who.into());
    }
    if let Some(one) = who.strip_prefix('#').and_then(|code| world.by_code(code)) {
        return Ok(one.id.clone());
    }
    let same: Vec<&Account> = world.accounts.values().filter(|one| one.name.to_lowercase() == who.to_lowercase()).collect();
    match same[..] {
        [one] => Ok(one.id.clone()),
        [] => Err(format!("There is no account \"{who}\"")),
        _ => Err(format!("There are several accounts \"{who}\": {}", same.iter().map(|one| one.id.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// Runs a command and writes the outcome to the events.
pub fn run(server: &Server, name: &str, args: &Args) -> Answer {
    let command = COMMANDS.iter().find(|command| command.name == name).ok_or("There is no such command")?;
    if let Some(extra) = args.0.keys().find(|key| *key != "account" && name != "set" && !command.fields.contains(&key.as_str())) {
        return Err(format!("Unknown field \"{extra}\""));
    }
    let (whom, text) = match command.run {
        Run::Server(action) => (None, action(server, args)?),
        Run::Account(action) | Run::Edit(action) => {
            let mut world = server.world();
            let id = find(&world, args.text("account").ok_or("Whose account is it?")?)?;
            let text = world.with(&id, |world, me| {
                if me.league.is_none() {
                    league::settle(world, me);
                }
                let (name, edits) = (me.name.clone(), matches!(command.run, Run::Edit(_)));
                if let Some(why) = raiding(world, me).filter(|_| edits) {
                    return Err(format!("{why}: wait until the raid ends or kick the player out"));
                }
                let mut text = action(world, me, args)?;
                if edits {
                    text += disconnect(world, me);
                }
                Ok(format!("{name}: {text}"))
            }).ok_or("The account is gone")??;
            server.store.save_deed(&mut world).map_err(|error| error.to_string())?;
            (Some(id), text)
        }
    };
    server.world().tell(whom.as_deref(), text.clone());
    Ok(text)
}

/// What the account is busy with, if an edit would get in the way of it.
pub fn raiding(world: &World, me: &Account) -> Option<&'static str> {
    // A bot-on-bot raid is resolved at once, after that the home is merely locked. The others get their loot at the end
    let holds = |one: &Account| one.siege.as_ref().is_some_and(|siege| siege.thief == me.id && siege.until > now() && (siege.run.is_some() || !me.is_bot()));
    (raid::is_busy(me) || world.accounts.values().any(holds)).then_some("A raid is on")
}

/// Disconnects the player. The raid is interrupted, and the game will do nothing until it logs in again and sees everything as it is.
pub fn disconnect(world: &mut World, me: &mut Account) -> &'static str {
    let online = world.online(me);
    raid::leave(world, me);
    (me.raid, me.relogin, me.edited) = (None, true, true);
    if online && me.is_bot() {
        bots::send_away(world, me, luck::uniform(20.0, 120.0));
    }
    if online { ". The player is disconnected" } else { "" }
}
