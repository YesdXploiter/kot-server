//! Who is let into the game.

use crate::account::Account;
use crate::bots;
use crate::game::login;
use crate::luck;
use crate::rules::LESSONS;
use crate::server::Server;
use crate::world::World;
use super::*;

pub(super) fn kick(world: &mut World, me: &mut Account, _: &Args) -> Answer {
    if !world.online(me) {
        return Err("Nobody to kick: not in the game now".into());
    }
    disconnect(world, me);
    world.kick(&me.id);
    Ok("disconnected from the game".into())
}

pub(super) fn release(world: &mut World, me: &mut Account, _: &Args) -> Answer {
    if !me.is_frozen() {
        return Err("The account is not frozen".into());
    }
    me.frozen = 0.0;
    bots::send_away(world, me, luck::uniform(20.0, 120.0));
    Ok("everything stays as the player had it, logging in works again".into())
}

pub(super) fn ban(world: &mut World, me: &mut Account, args: &Args) -> Answer {
    me.banned = args.flag("on");
    if me.banned {
        disconnect(world, me);
        world.kick(&me.id);
    } else {
        bots::send_away(world, me, luck::uniform(20.0, 120.0));
    }
    Ok(if me.banned { "logging in is forbidden" } else { "logging in is allowed" }.into())
}

pub(super) fn forgive(_: &mut World, me: &mut Account, _: &Args) -> Answer {
    me.reports.clear();
    Ok("reports are forgotten".into())
}

pub(super) fn graduate(world: &mut World, me: &mut Account, _: &Args) -> Answer {
    let left: Vec<i64> = LESSONS.into_iter().filter(|lesson| !me.learned(*lesson)).collect();
    me.tutorial.extend(left);
    Ok(format!("tutorial completed{}", disconnect(world, me)))
}

pub(super) fn delete(server: &Server, args: &Args) -> Answer {
    let mut world = server.world();
    let id = find(&world, args.text("account").ok_or("Whose account is it?")?)?;
    world.kick(&id);
    let one = login::delete(&mut world, &id).ok_or("The account is gone")?;
    if one.is_bot() {
        world.crowd = world.crowd.min(world.bots().count()); // no one will come in this one's place
    }
    server.store.save_all(&mut world).map_err(|error| error.to_string())?;
    Ok(format!("{}: account {id} is deleted", one.name))
}
