//! Guilds.

use crate::account::{Account, Id};
use crate::clock::now;
use crate::game::guild;
use crate::guild::Role;
use crate::rules::guild as guilds;
use crate::server::Server;
use crate::world::World;
use super::*;

pub(super) fn enlist(world: &mut World, me: &mut Account, args: &Args) -> Answer {
    let Some(name) = args.text("guild") else {
        guild::leave(world, me);
        return Ok("without a guild".into());
    };
    guild::enlist(world, me, name)?;
    Ok(format!("in the guild \"{name}\""))
}

pub(super) fn role(world: &mut World, me: &mut Account, args: &Args) -> Answer {
    if world.guild_of(&me.id).is_none() {
        return Err("Not in a guild".into());
    }
    let (role, title) = match args.text("role") {
        Some("leader") => (Role::Leader, "leader"),
        Some("officer") => (Role::Officer, "officer"),
        Some("member") => (Role::Member, "member"),
        _ => return Err("Role: leader, officer or member".into()),
    };
    if role != Role::Leader && world.guild_of(&me.id).and_then(|(_, guild)| guild.leader()).is_some_and(|leader| leader.id == me.id) {
        return Err("Appoint another leader first".into());
    }
    guild::set_role(world, me, role);
    Ok(format!("now {title} in the guild"))
}

/// The gain is counted from the rating they joined with.
pub(super) fn fights(world: &mut World, me: &mut Account, args: &Args) -> Answer {
    let member = world.my_guild(&me.id).and_then(|guild| guild.member_mut(&me.id)).ok_or("Not in a guild")?;
    member.fresh = !args.flag("on");
    Ok(if member.fresh { "waits for the next battle" } else { "takes part in the battle" }.into())
}

/// Players learn of a guild edit when they log in again.
fn disconnect_members(world: &mut World, name: &str) {
    let people = world.people_ids();
    let ids: Vec<Id> = world.guilds.get(name).map_or(vec![], |guild| people.into_iter().filter(|id| guild.member(id).is_some()).collect());
    for id in ids {
        world.with(&id, |world, me| disconnect(world, me));
        world.kick(&id);
    }
}

fn guild_name(world: &World, args: &Args) -> Result<String, String> {
    let name = args.text("guild").ok_or("Which guild?")?;
    world.guilds.contains_key(name).then(|| name.to_owned()).ok_or_else(|| format!("There is no guild \"{name}\""))
}

pub(super) fn guild_set(server: &Server, args: &Args) -> Answer {
    let mut world = server.world();
    let old = guild_name(&world, args)?;
    let mut one = world.guilds[&old].clone();
    one.level = args.whole("level", "Level", 1, guilds::LEVEL_MOST)?.unwrap_or(one.level);
    one.xp = args.whole("xp", "Experience", 0, guilds::xp_needed(one.level) - 1)?.unwrap_or(one.xp.min(guilds::xp_needed(one.level) - 1));
    one.least = args.whole("least", "Required rating", 0, i64::from(i32::MAX))?.unwrap_or(one.least);
    one.arena = args.whole("arena", "Arena", 1, guilds::CROWN)?.unwrap_or(one.arena);
    one.badge = args.whole("badge", "Crest", 0, *guilds::BADGES.last().expect("there are crests"))?.unwrap_or(one.badge);
    if !guilds::BADGES.contains(&one.badge) {
        return Err("The game has no such crest".into());
    }
    if one.members.len() as i64 > guilds::seats(one.level) {
        return Err("A guild of this level can't hold so many members".into());
    }
    let name = args.text("name").unwrap_or(&old).to_owned();
    if name != old && name.to_lowercase() != old.to_lowercase() && !guild::name_fits(&world, &name) {
        return Err("This name is taken or not allowed".into());
    }
    world.guilds.remove(&old);
    world.guilds.insert(name.clone(), one);
    world.guilds.values_mut().filter(|guild| guild.rival.as_ref() == Some(&old)).for_each(|guild| guild.rival = Some(name.clone()));
    disconnect_members(&mut world, &name);
    Ok(format!("The guild \"{name}\" is saved"))
}

pub(super) fn disband(server: &Server, args: &Args) -> Answer {
    let mut world = server.world();
    let name = guild_name(&world, args)?;
    disconnect_members(&mut world, &name);
    for member in world.guilds.remove(&name).expect("there is a guild").members {
        world.edit(&member.id).into_iter().for_each(|one| one.glory = 0);
    }
    Ok(format!("The guild \"{name}\" is disbanded"))
}

/// Rewards are handed out now, and the next battle starts right away.
pub(super) fn battle(server: &Server, _: &Args) -> Answer {
    let mut world = server.world();
    let round = world.round.as_mut().ok_or("There are no guilds yet")?;
    round.ends = now();
    let number = round.number;
    guild::close_due(&mut world);
    for name in world.guilds.keys().cloned().collect::<Vec<_>>() {
        disconnect_members(&mut world, &name);
    }
    Ok(format!("Guild battle {number} is over"))
}
