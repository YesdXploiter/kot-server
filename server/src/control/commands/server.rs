//! The server as a whole.

use crate::account::Account;
use crate::bots::create;
use crate::rules;
use crate::server::Server;
use super::*;

/// All people see "Servers are down for maintenance" with a countdown. Time in the world stands still: bots, rituals, shields and
/// seasons wait for the reopening.
pub(super) fn close(server: &Server, args: &Args) -> Answer {
    let minutes = args.whole("minutes", "Minutes", 0, 24 * 60)?.ok_or("For how many minutes?")?;
    let mut world = server.world();
    if minutes > 0 { world.close(minutes as f64 * 60.0) } else { world.open() }
    for id in world.people_ids().into_iter().filter(|_| minutes > 0) {
        world.with(&id, |world, me| disconnect(world, me));
        world.kick(&id);
    }
    Ok(if minutes > 0 { format!("The server is closed for {minutes} min") } else { "The server is open".into() })
}

pub(super) fn prolong(server: &Server, args: &Args) -> Answer {
    let minutes = args.whole("minutes", "Minutes", -24 * 60, 24 * 60)?.ok_or("For how many minutes?")?;
    let mut world = server.world();
    let left = world.closed_for().ok_or("The server is already open")? + minutes as f64 * 60.0;
    if left <= 0.0 {
        world.open();
        return Ok("The server is open".into());
    }
    world.close(left);
    Ok(format!("The server opens in {} min", (left / 60.0).ceil()))
}

pub(super) fn bots(server: &Server, args: &Args) -> Answer {
    let count = args.whole("count", "Bots", 1, 50)?.ok_or("How many bots should be added?")? as usize;
    let mut world = server.world();
    let mut near: Vec<i64> = world.people().map(Account::league_number).collect();
    near.push(1);
    create::add(&mut world, count, &near);
    world.crowd = world.crowd.max(world.bots().count());
    Ok(format!("Bots now: {}", world.bots().count()))
}

pub(super) fn save(server: &Server, _: &Args) -> Answer {
    server.save().map(|()| "Everything is written to disk".into()).map_err(|error| error.to_string())
}

pub(super) fn reload(server: &Server, _: &Args) -> Answer {
    let mut world = server.world(); // rules do not change in the middle of someone else's task
    rules::load(&server.content, &server.own.join("content"))?;
    create::renew_homes(&mut world);
    Ok("The tables are read again. A phone sees the new ones the next time the game starts".into())
}

pub(super) fn quit(server: &Server, _: &Args) -> Answer {
    server.stop();
    Ok("Stopping".into())
}
