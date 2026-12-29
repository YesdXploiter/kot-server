//! Events: start and finish.

use std::collections::BTreeSet;

use crate::clock::{HOUR, now};
use crate::game::{events, feast as feast_game, league, rare as rare_events, rush as rush_events, tournament};
use crate::rules::{league as leagues, events::Event, feast as feasts, rare::Rare, rush, tournament::contest_named};
use crate::server::Server;
use crate::world::{Quiet, World};
use super::*;

/// The season ends at the named table or at all tables these accounts sit at. Players see the result when they log in again.
pub(super) fn season(server: &Server, args: &Args) -> Answer {
    let mut world = server.world();
    let mut numbers: BTreeSet<u64> = args.whole("table", "Table", 1, i64::MAX)?.map(|number| number as u64).into_iter().collect();
    for who in args.texts("accounts") {
        numbers.extend(league::table_of(&world, &world.accounts[&find(&world, who)?]));
    }
    let (mut titles, mut people) = (vec![], vec![]);
    for number in &numbers {
        let table = world.tables.get_mut(number).ok_or("There is no such table")?;
        table.ends = now();
        titles.push(leagues::league(table.league).title.clone());
        people.extend(table.members.clone());
    }
    league::close_due(&mut world);
    people.retain(|id| world.accounts.get(id).is_some_and(|one| !one.is_bot()));
    for id in people {
        world.with(&id, |world, me| disconnect(world, me));
        world.kick(&id);
    }
    match titles.as_slice() {
        [] => Err("At which table?".into()),
        [title] => Ok(format!("{title}: the season is over")),
        titles => Ok(format!("The season is over, tables: {}", titles.len())),
    }
}

const HOURS_MOST: i64 = 720;

/// How the owner manages events of one kind.
struct Stage {
    /// Whether to start them automatically, by the calendar.
    quiet: fn(&mut Quiet) -> &mut bool,
    stop: fn(&mut World),
    turn: fn(&mut World),
    /// Starts the event with this name for this many hours. Returns what to reply, or nothing if there is no such event.
    start: fn(&mut World, &str, Option<i64>) -> Option<String>,
    stopped: &'static str,
    turned: &'static str,
}

/// `what` - event name, stop or calendar.
fn host(server: &Server, args: &Args, stage: Stage) -> Answer {
    let what = args.text("what").ok_or("Which event?")?;
    let hours = args.whole("hours", "Hours", 1, HOURS_MOST)?;
    let mut world = server.world();
    match what {
        "stop" => {
            *(stage.quiet)(&mut world.quiet) = true;
            (stage.stop)(&mut world);
            Ok(stage.stopped.into())
        }
        "calendar" => {
            *(stage.quiet)(&mut world.quiet) = false;
            (stage.turn)(&mut world);
            Ok(stage.turned.into())
        }
        id => (stage.start)(&mut world, id, hours).ok_or_else(|| "There is no such event".into()),
    }
}

/// The same, but the game learns of the event only at login, so everyone logs in again.
fn host_anew(server: &Server, args: &Args, stage: Stage) -> Answer {
    let text = host(server, args, stage)?;
    reconnect(&mut server.world());
    Ok(text)
}

/// Weekly event.
pub(super) fn fair(server: &Server, args: &Args) -> Answer {
    let start = |world: &mut World, id: &str, hours: Option<i64>| {
        let (event, hours) = (Event::named(id)?, hours.unwrap_or(72));
        events::start(world, event, hours as f64 * HOUR);
        Some(format!("event \"{}\" has started, hours: {hours}", event.spec().title))
    };
    host_anew(server, args, Stage { quiet: |quiet| &mut quiet.fair, stop: events::stop, turn: events::turn, start,
                                    stopped: "no events", turned: "events follow the calendar" })
}

pub(super) fn rare(server: &Server, args: &Args) -> Answer {
    let start = |world: &mut World, id: &str, hours: Option<i64>| {
        let rare = Rare::named(id)?;
        let hours = hours.unwrap_or(24 * rare.days());
        rare_events::start(world, rare, hours as f64 * HOUR);
        Some(format!("event \"{}\" has started, hours: {hours}", rare.title()))
    };
    host_anew(server, args, Stage { quiet: |quiet| &mut quiet.rare, stop: rare_events::stop, turn: rare_events::turn, start,
                                    stopped: "no rare events", turned: "rare events follow the calendar" })
}

pub(super) fn feast(server: &Server, args: &Args) -> Answer {
    let start = |world: &mut World, id: &str, hours: Option<i64>| {
        let feast = feasts::named(id)?;
        let hours = hours.unwrap_or(24 * feast.days);
        feast_game::start(world, feast, hours as f64 * HOUR);
        Some(format!("festival \"{}\" has started, hours: {hours}", feast.title))
    };
    host_anew(server, args, Stage { quiet: |quiet| &mut quiet.feast, stop: feast_game::stop, turn: feast_game::turn, start,
                                    stopped: "no festival", turned: "festivals follow the calendar" })
}

pub(super) fn weekend(server: &Server, args: &Args) -> Answer {
    let start = |world: &mut World, id: &str, hours: Option<i64>| {
        let spec = rush::named(id)?;
        let hours = hours.unwrap_or(spec.hours);
        rush_events::start(world, spec, hours as f64 * HOUR);
        Some(format!("event \"{}\" has started, hours: {hours}", spec.title))
    };
    host_anew(server, args, Stage { quiet: |quiet| &mut quiet.rush, stop: rush_events::stop, turn: rush_events::turn, start,
                                    stopped: "no weekend event", turned: "weekend events follow the calendar" })
}

pub(super) fn cup(server: &Server, args: &Args) -> Answer {
    let start = |world: &mut World, id: &str, hours: Option<i64>| {
        let (contest, hours) = (contest_named(id)?, hours.unwrap_or(66));
        tournament::start(world, contest, hours as f64 * HOUR);
        Some(format!("tournament \"{}\" has started, hours: {hours}", contest.title))
    };
    host(server, args, Stage { quiet: |quiet| &mut quiet.cup, stop: tournament::stop, turn: tournament::turn, start,
                               stopped: "no tournament", turned: "tournaments follow the calendar" })
}

/// All people log in again.
fn reconnect(world: &mut World) {
    for id in world.people_ids() {
        if world.accounts.get(&id).is_some_and(|one| world.online(one)) {
            world.with(&id, |world, me| disconnect(world, me));
            world.kick(&id);
        }
    }
}
