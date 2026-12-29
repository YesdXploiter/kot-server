//! Membership: join, leave, appoint.

use crate::account::{Account, What};
use crate::clock::now;
use crate::guild::{Battle, Craze, Guild, Line, Member, Role, Said};
use crate::luck;
use crate::rules::guild as spec;
use crate::world::World;
use super::*;

/// A new member of a guild that already has this many thieves. In one's first guild ever, one joins as a full member right away.
pub fn newcomer(one: &Account, role: Role, others: usize) -> Member {
    let fresh = others >= spec::FEW && one.counts.contains_key("guilds");
    Member { id: one.id.clone(), role, rating: one.rating(), stones: stones(one), gave: 0, fresh, battles: 0, given: 0,
             cards: (1..=spec::RARITIES).map(|rarity| (rarity == 1).then(|| spec::card(rarity))).collect(), since: now() }
}

pub(super) fn say(guild: &mut Guild, said: Said, by: Option<&Account>, text: String, battle: Option<Battle>) {
    let (id, name, level) = by.map_or_else(Default::default, |one| (one.id.clone(), one.name.clone(), one.level));
    guild.chat.push(Line { at: now(), said, by: id, name, level, text, battle, best: vec![] });
    guild.chat.drain(..guild.chat.len().saturating_sub(spec::LINES_MOST));
}

/// Whether this thief may join this guild.
pub fn fits(me: &Account, guild: &Guild) -> bool {
    opened(me) && refusal(me, Some(guild)).is_none()
}

/// Why a thief is not accepted.
pub(super) fn refusal(me: &Account, guild: Option<&Guild>) -> Option<i64> {
    match guild {
        None => Some(NO_GUILD),
        Some(guild) if me.rating() < guild.least => Some(WEAK),
        Some(guild) if guild.members.len() as i64 >= spec::seats(guild.level) => Some(FULL),
        _ => None,
    }
}

fn admit(guild: &mut Guild, me: &Account) {
    guild.members.push(newcomer(me, Role::Member, guild.members.len()));
    say(guild, Said::Joined, Some(me), String::new(), None);
}

pub fn join(world: &mut World, me: &Account, name: &str) -> bool {
    if world.guild_of(&me.id).is_some() {
        return false;
    }
    let Some(guild) = world.guilds.get_mut(name).filter(|guild| fits(me, guild)) else { return false };
    admit(guild, me);
    if !me.is_bot() {
        world.tell(Some(&me.id), format!("{} joins the guild \"{name}\"", me.name));
    }
    true
}

/// A new guild. The error is in words for a human.
pub fn found(world: &mut World, me: &mut Account, name: &str, badge: i64, least: i64, language: &str) -> Result<(), &'static str> {
    let name = name.trim();
    if !opened(me) || world.guild_of(&me.id).is_some() {
        return Err("A guild can't be created now");
    }
    if !name_fits(world, name) {
        return Err("This name is taken or not allowed");
    }
    if me.gold < spec::PRICE {
        return Err("Not enough gold");
    }
    me.add_gold(-spec::PRICE);
    open(world, me, name, badge, least, language);
    world.tell(Some(&me.id), format!("{} creates the guild \"{name}\"", me.name));
    Ok(())
}

fn open(world: &mut World, me: &Account, name: &str, badge: i64, least: i64, language: &str) {
    let language = if language.is_empty() { spec::LANGUAGE } else { language };
    let guild = Guild { badge: if spec::BADGES.contains(&badge) { badge } else { spec::BADGES[0] }, language: language.into(), least: least.max(0), level: 1, xp: 0, drained: None, members: vec![newcomer(me, Role::Leader, 0)], chat: vec![],
                        wins: 0, arena: 1, battles: vec![], score: 0, delta: 0, rival: None, craze: Craze::default() };
    world.guilds.insert(name.into(), guild);
    begin(world);
}

/// Takes into a guild regardless of its requirements; if there is no such guild yet, creates it. Only the server owner does this.
pub fn enlist(world: &mut World, me: &mut Account, name: &str) -> Result<(), &'static str> {
    if world.guild_of(&me.id).is_some_and(|(mine, _)| mine == name) {
        return Ok(());
    }
    if !opened(me) {
        return Err("Guilds open after the first league");
    }
    match world.guilds.get(name) {
        Some(guild) if guild.members.len() as i64 >= spec::seats(guild.level) => return Err("@GUILD_IS_FULL"),
        None if !name_fits(world, name) => return Err("This name is taken or not allowed"),
        _ => {}
    }
    leave(world, me);
    let Some(guild) = world.guilds.get_mut(name) else {
        let badge = *luck::pick(&spec::BADGES).expect("there are crests");
        open(world, me, name, badge, 0, spec::LANGUAGE);
        return Ok(());
    };
    admit(guild, me);
    Ok(())
}

pub fn name_fits(world: &World, name: &str) -> bool {
    (spec::NAME.0..=spec::NAME.1).contains(&name.trim().chars().count()) && name.trim() == name
        && !world.guilds.keys().any(|taken| taken.to_lowercase() == name.to_lowercase())
}

/// Leaves the guild. Honor is lost, the client warns about that.
pub fn leave(world: &mut World, me: &mut Account) {
    let Some(name) = world.guild_of(&me.id).map(|(name, _)| name.clone()) else { return };
    me.glory = 0;
    me.count("guilds", 1);
    say(world.guilds.get_mut(&name).expect("there is a guild"), Said::Left, Some(me), String::new(), None);
    remove(world, &name, &me.id);
}

/// Strikes out a member. A guild with no people disappears.
pub(super) fn remove(world: &mut World, name: &str, id: &str) {
    let guild = world.guilds.get_mut(name).expect("there is a guild");
    let heir = guild.drop_member(id);
    if guild.members.is_empty() {
        world.guilds.remove(name);
    } else if let Some(heir) = heir.and_then(|heir| world.accounts.get(&heir)) {
        say(guild, Said::Heir, Some(heir), String::new(), None);
    }
}

pub(super) fn role(world: &World, id: &str) -> Option<Role> {
    world.guild_of(id)?.1.member(id).map(|member| member.role)
}

/// The leader can kick anyone, a deputy only ordinary members.
pub fn expel(world: &mut World, me: &Account, id: &str) -> bool {
    let Some(name) = world.guild_of(&me.id).filter(|(_, guild)| guild.member(id).is_some()).map(|(name, _)| name.clone()) else { return false };
    let (mine, theirs) = (role(world, &me.id), role(world, id));
    let said = match (mine, theirs) {
        (Some(Role::Leader), Some(Role::Member | Role::Officer)) => Said::ExpelledByLeader,
        (Some(Role::Officer), Some(Role::Member)) => Said::ExpelledByOfficer,
        _ => return false,
    };
    let banner = world.guilds[&name].banner(&name);
    if let Some(one) = world.edit(id) {
        one.glory = 0;
        one.count("guilds", 1);
        one.parcel("expelled", What::Expelled { expelled: banner });
        one.relogin = true;
    }
    world.kick(id);
    if let (Some(one), Some(guild)) = (world.accounts.get(id), world.guilds.get_mut(&name)) {
        say(guild, said, Some(one), String::new(), None);
    }
    remove(world, &name, id);
    true
}

/// Changes another member's role; only the leader can do this.
pub fn appoint(world: &mut World, me: &Account, id: &str, wanted: Role) -> bool {
    let allowed = me.id != id && role(world, &me.id) == Some(Role::Leader) && world.are_mates(&me.id, id);
    let Some(one) = world.accounts.get(id).filter(|_| allowed).cloned() else { return false };
    set_role(world, &one, wanted);
    true
}

/// There can be no second leader or second deputy: the previous one becomes an ordinary member.
pub fn set_role(world: &mut World, one: &Account, wanted: Role) {
    let Some(guild) = world.my_guild(&one.id) else { return };
    for member in guild.members.iter_mut().filter(|member| wanted != Role::Member && member.role == wanted) {
        member.role = Role::Member;
    }
    guild.member_mut(&one.id).expect("there is a member").role = wanted;
    let said = match wanted {
        Role::Leader => Said::Crowned,
        Role::Officer => Said::Officer,
        Role::Member => Said::NotOfficer,
    };
    say(guild, said, Some(one), String::new(), None);
}

pub fn talk(world: &mut World, me: &Account, text: &str) {
    let text: String = text.trim().chars().take(spec::TEXT_MOST).collect();
    if let Some(guild) = world.my_guild(&me.id).filter(|_| !text.is_empty()) {
        say(guild, Said::Words, Some(me), text, None);
    }
}
