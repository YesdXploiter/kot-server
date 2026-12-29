//! Console: commands in the server window and in the panel. `set Thief gold=5000`, `raid Thief "Pale Owl" win`.

use std::io::{self, BufRead};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

use serde_json::{Map, Value};

use super::commands::{Answer, Args, COMMANDS, Run, find, run};
use super::grouped;
use crate::account::Account;
use crate::rules::league;
use crate::server::Server;
use crate::texts;
use crate::world::World;

const LIST_MOST: usize = 25;

/// Words separated by spaces; inside quotes, double or single, spaces are kept.
pub fn words(line: &str) -> Vec<String> {
    let (mut words, mut word, mut quote, mut started) = (vec![], String::new(), None, false);
    for sign in line.chars() {
        match sign {
            '"' | '\'' if quote.is_none_or(|open| open == sign) => (quote, started) = (quote.xor(Some(sign)), true),
            sign if sign.is_whitespace() && quote.is_none() => {
                if started {
                    words.push(std::mem::take(&mut word));
                }
                started = false;
            }
            sign => {
                word.push(sign);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

fn value(word: &str) -> Value {
    match word {
        "true" => true.into(),
        "false" => false.into(),
        _ if word.starts_with(['[', '{']) => serde_json::from_str(word).unwrap_or_else(|_| word.into()), // set Thief 'traps={"3":5}'
        _ => word.parse::<i64>().map_or_else(|_| word.into(), Value::from),
    }
}

pub fn execute(server: &Server, line: &str) -> Answer {
    let words = words(line);
    let Some((name, rest)) = words.split_first() else { return Err("Type a command, help shows the list".into()) };
    match name.as_str() {
        "help" => return Ok(help()),
        "list" => return Ok(list(&server.world(), &rest.join(" "))),
        "show" => return show(&server.world(), &rest.join(" ")),
        _ => {}
    }
    let command = COMMANDS.iter().find(|command| command.name == name).ok_or_else(|| format!("There is no command \"{name}\", help shows the list"))?;
    let mut fields = command.fields.to_vec();
    if !matches!(command.run, Run::Server(_)) {
        fields.insert(0, "account");
    }
    let mut args = Map::new();
    for word in rest {
        let named = word.split_once('=').filter(|(field, _)| fields.contains(field));
        let (field, text) = match named {
            Some((field, text)) => (field, text),
            None => (*fields.iter().find(|field| !args.contains_key(**field)).ok_or_else(|| format!("Unexpected word \"{word}\""))?, word.as_str()),
        };
        // Names and numbers are always text
        args.insert(field.into(), if matches!(field, "account" | "thief" | "who" | "name" | "title" | "text" | "theft") { text.into() } else { value(text) });
    }
    run(server, name, &Args(args))
}

fn help() -> String {
    let row = |name: &str, fields: String, about: &str| format!("{:<56}{about}", format!("{name} {fields}"));
    let mut rows = vec![row("list", "[name]".into(), "accounts"), row("show", "<who>".into(), "one account")];
    rows.extend(COMMANDS.iter().map(|command| {
        let who = if !matches!(command.run, Run::Server(_)) { "<who> " } else { "" };
        row(command.name, who.to_owned() + &command.fields.iter().map(|field| format!("[{field}]")).collect::<Vec<_>>().join(" "), command.about)
    }));
    rows.push("<who> is a number, a player ID or a name; put a name with a space in quotes. Fields go in order or like gold=5000.".into());
    rows.join("\n")
}

fn short(world: &World, one: &Account) -> String {
    format!("{:<8}{:<11}{:<22}{:<8}lv. {:<4}{:>12}  {}{}", one.id, one.code, one.name, if one.is_bot() { "bot" } else { "player" }, one.level,
            grouped(one.rating()), league::league(one.league_number()).title, if world.online(one) { ", in the game" } else { "" })
}

fn list(world: &World, wanted: &str) -> String {
    let wanted = wanted.to_lowercase();
    let mut found: Vec<&Account> = world.accounts.values().filter(|one| one.name.to_lowercase().contains(&wanted) || one.id == wanted || one.code.to_lowercase() == wanted).collect();
    found.sort_by_key(|one| (one.is_bot(), -one.rating()));
    let mut rows: Vec<String> = found.iter().take(LIST_MOST).map(|one| short(world, one)).collect();
    if found.len() > LIST_MOST {
        rows.push(format!("and {} more", found.len() - LIST_MOST));
    }
    if rows.is_empty() { "Nobody".into() } else { rows.join("\n") }
}

fn show(world: &World, who: &str) -> Answer {
    let one = &world.accounts[&find(world, who.trim_matches('"'))?];
    let gems: Vec<String> = one.gems.iter().map(|gem| format!("{}{}", grouped(gem.value), if gem.slot >= one.cell_count() { " (totem)" } else { "" })).collect();
    Ok(format!("{}\ngold {}, orbs {}, lock picks {}, dungeon {}\ngems: {}", short(world, one), grouped(one.gold), grouped(one.orbs),
               one.picks(), one.totem.level, if gems.is_empty() { "none".into() } else { gems.join(", ") }))
}

/// The window is closed or Ctrl+C is pressed: the server gets to write the world.
pub fn save_on_close(server: &Arc<Server>) {
    static SERVER: OnceLock<Arc<Server>> = OnceLock::new();
    fn stop() {
        if let Some(server) = SERVER.get() {
            server.stop();
        }
    }
    if SERVER.set(server.clone()).is_ok() {
        on_close(stop);
    }
}

#[cfg(windows)]
fn on_close(stop: fn()) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: extern "system" fn(u32) -> i32, add: i32) -> i32;
    }
    static STOP: OnceLock<fn()> = OnceLock::new();
    extern "system" fn close(_: u32) -> i32 {
        STOP.get().iter().for_each(|stop| stop());
        thread::sleep(Duration::from_secs(5)); // Windows waits no longer, and the program ends sooner once it has written everything
        1
    }
    let _ = STOP.set(stop);
    unsafe { SetConsoleCtrlHandler(close, 1) };
}

#[cfg(unix)]
fn on_close(stop: fn()) {
    unsafe extern "C" {
        fn signal(number: i32, handler: extern "C" fn(i32)) -> usize;
    }
    static STOP: OnceLock<fn()> = OnceLock::new();
    extern "C" fn close(_: i32) {
        STOP.get().iter().for_each(|stop| stop());
    }
    let _ = STOP.set(stop);
    [1, 2, 15].iter().for_each(|number| unsafe { _ = signal(*number, close) }); // the terminal is closed, Ctrl+C, kill
}

/// Reads commands from the server window. Returns when it is time to stop the server. If there is no window, the console just stays silent.
pub fn listen(server: &Arc<Server>) {
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let quiet = line.trim_start().split_whitespace().next().is_some_and(|name| COMMANDS.iter().any(|command| command.name == name));
        match execute(server, &line) {
            Ok(text) if !quiet => println!("{}", texts::english(&text)), // the command's reply has already been printed as an event
            Ok(_) => {}
            Err(text) => println!("{}", texts::english(&text)),
        }
        if server.stopping() {
            break;
        }
    }
}
