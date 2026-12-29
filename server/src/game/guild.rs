//! Guilds: join, kick, chat, donate XP, buy for Honor. Battles run for everyone at once, in rounds.
//!
//! One's own account is taken out of the world while a request is handled, so members are looked up by `account`: it knows the asker too.

mod battle;
mod growth;
mod members;

use super::{answer, error, user};
use crate::account::Account;
use crate::clock::now;
use crate::guild::{Guild, Line, Member, Role, Said};
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::guild::{self as spec, Bonus};
use crate::world::World;

pub use battle::*;
pub use growth::*;
pub use members::*;

// What the client wants
const JOIN: i64 = 6;
const MOVE: i64 = 7; // join although already in a guild: the thief agreed to leave it
const EXPEL: i64 = 8;
const LEAVE: i64 = 9;
const CROWN: i64 = 10;
const MAKE_OFFICER: i64 = 11;
const DROP_OFFICER: i64 = 12;

// Refusal numbers: the client has its own wording for each
const NO_GUILD: i64 = 16;
const FULL: i64 = 18;
const WEAK: i64 = 22; // a higher rating is needed
const OPEN: i64 = 1; // guild kind: anyone with enough rating can join; this version has no other kinds
const PAGE: usize = 50;
const ADVISED: usize = 10;
const SEASONS_WITH_COSTUMES: i64 = 13;

/// Guilds open once the first league is passed.
pub fn opened(me: &Account) -> bool {
    me.league_number() >= spec::LEAGUE
}

fn account<'a>(world: &'a World, me: Option<&'a Account>, id: &str) -> Option<&'a Account> {
    me.filter(|me| me.id == id).or_else(|| world.accounts.get(id))
}

/// How much a member's rating has grown since the battle started, or for a newcomer since they joined. When gems are stolen or sold, the gain
/// can go negative. While a guild has no rival, the battle has not started for it and there is nothing to count.
pub fn gain(guild: &Guild, member: &Member, one: &Account) -> i64 {
    if guild.rival.is_none() { 0 } else { one.rating() - member.rating }
}

/// Whether their gain counts for the guild. A newcomer waits for the next battle, but if the guild has only newcomers, everyone counts.
fn fights(guild: &Guild, member: &Member) -> bool {
    !member.fresh || guild.members.iter().all(|other| other.fresh)
}

/// How many gems they stole this arena season, or since joining if that was mid-season. Newcomers are counted too.
fn stolen(member: &Member, one: &Account) -> i64 {
    stones(one) - member.stones
}

fn stones(one: &Account) -> i64 {
    one.counts.get("stones").copied().unwrap_or(0)
}

fn sum(world: &World, me: Option<&Account>, guild: &Guild, what: fn(&Guild, &Member, &Account) -> i64) -> i64 {
    guild.members.iter().filter_map(|member| Some(what(guild, member, account(world, me, &member.id)?))).sum()
}

pub fn rating(world: &World, me: Option<&Account>, guild: &Guild) -> i64 {
    sum(world, me, guild, |_, _, one| one.rating())
}

/// The guild's battle score. Someone else's negative gain does not hurt it.
pub fn score(world: &World, me: Option<&Account>, guild: &Guild) -> i64 {
    sum(world, me, guild, |guild, member, one| if fights(guild, member) { gain(guild, member, one).max(0) } else { 0 })
}

/// How many percent the guild adds to gems like these of this thief.
pub fn percent(world: &World, id: &str, kind: Bonus) -> i64 {
    world.guild_of(id).map_or(0, |(_, guild)| spec::bonus(kind, guild.level))
}

pub fn raise(value: i64, percent: i64) -> i64 {
    value * (100 + percent) / 100
}

pub fn banner(guild: &crate::guild::Banner) -> Msg {
    msg! { 1 => &guild.name, 2 => guild.badge, 3 => guild.level }
}

/// A thief's guild as others see it.
pub fn banner_of(world: &World, id: &str) -> Option<Msg> {
    world.banner_of(id).as_ref().map(banner)
}

fn row(world: &World, me: &Account, name: &str, guild: &Guild) -> Msg {
    msg! { 1 => banner(&guild.banner(name)), 2 => rating(world, Some(me), guild), 3 => guild.least, 4 => guild.members.len(), 5 => OPEN, 6 => guild.wins,
           7 => &guild.language, 9 => msg! { 1 => guild.xp as f64 } }
}

fn members(world: &World, me: &Account, guild: &Guild) -> Vec<Msg> {
    guild.members.iter().filter_map(|member| {
        let one = account(world, Some(me), &member.id)?;
        Some(msg! { 1 => user::short(one), 2 => member.fresh, 3 => gain(guild, member, one), 4 => spec::status(member.battles),
                    5 => (member.given - member.gave) as f64, 6 => member.given as f64, 7 => member.role as i64 })
    }).collect()
}

/// One's own guild in full.
fn mine(world: &World, me: &Account) -> Option<Msg> {
    let (name, guild) = world.guild_of(&me.id)?;
    let battles = guild.battles.iter().enumerate().map(|(n, won)| msg! { 1 => n + 1, 2 => *won });
    Some(msg! { 1 => row(world, me, name, guild), 2 => members(world, me, guild), 5 => Maybe(battle(world, me, name, guild)),
                6 => msg! { 1 => battles.collect::<Vec<_>>(), 2 => spec::ROUNDS }, 7 => 0, 8 => spec::arena_id(guild.arena) })
}

/// Player fields about the guild: 51 are guilds open, 23 which one, 54 place in its list, 58 battle clock, 59 own gain over it, 91 gems stolen.
/// Without both 23 and 54 the client considers the player to have no guild.
pub fn about(world: &World, me: &Account) -> Msg {
    let clock = world.round.as_ref().map(|round| user::timer(now() - round.started, round.ends - round.started, 3600.0));
    let mut out = msg! { 51 => opened(me), 58 => Maybe(clock) }; // the clock is needed without a guild too: after joining, the client does not ask for it again
    if let Some((name, guild)) = world.guild_of(&me.id) {
        let place = guild.members.iter().position(|member| member.id == me.id).expect("there is a member");
        let mine = &guild.members[place];
        out = out.with(23, banner(&guild.banner(name))).with(user::GUILD_PLACE, place + 1).with(59, gain(guild, mine, me)).with(91, msg! { 1 => stolen(mine, me) });
    }
    out
}

/// All guilds by rating, from strongest to weakest.
pub fn ranking<'a>(world: &'a World, me: Option<&'a Account>) -> Vec<(&'a String, &'a Guild)> {
    let mut rows: Vec<_> = world.guilds.iter().map(|(name, guild)| (-rating(world, me, guild), name, guild)).collect();
    rows.sort_by_key(|(rating, ..)| *rating);
    rows.into_iter().map(|(_, name, guild)| (name, guild)).collect()
}

/// Guilds that will accept this thief.
pub fn advised(world: &World, me: &Account) -> Vec<String> {
    ranking(world, Some(me)).into_iter().filter(|(_, guild)| fits(me, guild)).take(ADVISED).map(|(name, _)| name.clone()).collect()
}

pub fn advise(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let rows: Vec<Msg> = advised(world, me).iter().map(|name| row(world, me, name, &world.guilds[name])).collect();
    msg! { answer::GUILDS_ADVISED => msg! { 1 => rows } }
}

pub fn top(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let (rows, page) = (ranking(world, Some(me)), ask.sub(75).int(1).unwrap_or(0).max(0) as usize);
    let place = rows.iter().position(|(_, guild)| guild.member(&me.id).is_some()).map_or(0, |n| n + 1);
    let shown: Vec<Msg> = rows.iter().skip(page * PAGE).take(PAGE).map(|(name, guild)| row(world, me, name, guild)).collect();
    msg! { answer::GUILDS_TOP => msg! { 1 => shown, 2 => place, 3 => rows.len() } }
}

pub fn search(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let wanted = ask.sub(78).text(1).trim().to_lowercase();
    let found = ranking(world, Some(me)).into_iter().filter(|(name, _)| name.to_lowercase().contains(&wanted));
    msg! { answer::GUILDS_FOUND => msg! { 1 => found.take(PAGE).map(|(name, guild)| row(world, me, name, guild)).collect::<Vec<_>>() } }
}

pub fn look(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let Some((name, guild)) = world.guilds.get_key_value(ask.sub(38).text(1)) else { return error("unknown guild") };
    msg! { answer::GUILD_MEMBERS => msg! { 1 => row(world, me, name, guild), 2 => members(world, me, guild), 3 => false, 4 => false,
                                           5 => Maybe(battle(world, me, name, guild)), 6 => spec::arena_id(guild.arena) } }
}

pub fn create(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(63);
    match found(world, me, order.text(1), order.int(3).unwrap_or(1), order.int(4).unwrap_or(0), order.text(5)) {
        Ok(()) => show(world, me, ask),
        Err(why) => error(why),
    }
}

/// The client also asks right after leaving a guild. For an empty record it draws an empty guild, so a refusal with exactly this number is
/// needed.
pub fn show(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    match mine(world, me) {
        Some(guild) => msg! { answer::MY_GUILD => guild },
        None => refuse(NO_GUILD),
    }
}

fn refuse(why: i64) -> Msg {
    msg! { answer::ERROR => msg! { 1 => why, 2 => "guild" } }
}

/// 1 which guild, 2 what to do, 3 with whom.
pub fn manage(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(66);
    let whom = order.text(3);
    let what = order.int(2).unwrap_or(0);
    if what == JOIN || what == MOVE {
        return enter(world, me, order.text(1), what == MOVE);
    }
    let done = match what {
        EXPEL => expel(world, me, whom),
        LEAVE => {
            leave(world, me);
            true
        }
        CROWN => appoint(world, me, whom, Role::Leader),
        MAKE_OFFICER => appoint(world, me, whom, Role::Officer),
        DROP_OFFICER => appoint(world, me, whom, Role::Member),
        _ => false,
    };
    msg! { answer::GUILD_MANAGED => msg! { 1 => done, 2 => Maybe(mine(world, me)) } }
}

/// Join. If already in a guild, the client will ask whether to leave it: for that it needs the name and nothing else.
fn enter(world: &mut World, me: &mut Account, name: &str, sure: bool) -> Msg {
    if let Some(why) = refusal(me, world.guilds.get(name)) {
        return refuse(why);
    }
    match world.guild_of(&me.id).map(|(mine, _)| mine.clone()) {
        Some(mine) if mine != name && !sure => return msg! { answer::GUILD_MANAGED => msg! { 1 => false, 3 => mine } },
        Some(mine) if mine != name => leave(world, me),
        _ => {}
    }
    let done = join(world, me, name) || world.guilds.get(name).is_some_and(|guild| guild.member(&me.id).is_some());
    msg! { answer::GUILD_MANAGED => msg! { 1 => done, 2 => Maybe(mine(world, me)) } }
}

/// New requirements, badge and language; only the leader changes them.
pub fn update(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(64);
    let leads = role(world, &me.id) == Some(Role::Leader);
    if let Some(guild) = world.my_guild(&me.id).filter(|_| leads) {
        let least = order.int(4).unwrap_or(guild.least).max(0);
        guild.badge = order.int(3).filter(|badge| spec::BADGES.contains(badge)).unwrap_or(guild.badge);
        if order.has(5) {
            guild.language = order.text(5).into();
        }
        if least != guild.least {
            guild.least = least;
            say(guild, Said::Terms, Some(me), least.to_string(), None);
        }
    }
    msg! { answer::OFFER => Msg::default() }
}

/// The client inserts words by number, so there are always two of them: fewer than it expects means a crash.
fn line(line: &Line) -> Msg {
    msg! { 1 => line.said as i64, 2 => (line.at * 1000.0) as i64, 3 => &line.text, 4 => &line.name, 5 => line.level, 6 => vec![&line.text, &line.text],
           7 => Maybe(line.battle.as_ref().map(|battle| msg! {
               1 => battle_message(battle), 2 => line.best.iter().map(|(name, level, gain)| msg! { 1 => name, 2 => *gain, 3 => *level }).collect::<Vec<_>>() })), 8 => &line.by }
}

/// 1 server time, also the mark for the next query; 2 lines newer than the mark. The client puts a batch at the start of its list as is,
/// so the new ones go first. Old ones must not be sent again: they make the client erase the list.
fn lines(world: &World, me: &Account, since: i64) -> Msg {
    let list = world.guild_of(&me.id).map_or(&[][..], |(_, guild)| &guild.chat);
    let fresh: Vec<Msg> = list.iter().rev().map(line).take_while(|one| one.int(2).unwrap_or(0) > since).collect();
    msg! { answer::CHAT => msg! { 1 => (now() * 1000.0) as i64, 2 => fresh } }
}

pub fn read(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    lines(world, me, ask.sub(77).int(1).unwrap_or(0))
}

pub fn write(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    talk(world, me, ask.sub(76).text(1));
    lines(world, me, ask.sub(76).int(2).unwrap_or(0))
}
