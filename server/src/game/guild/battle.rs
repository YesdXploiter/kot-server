//! Battles and arenas.

use std::collections::BTreeMap;

use crate::account::{Account, Id, What};
use crate::clock::now;
use crate::game::{answer, costumes, error, throne};
use crate::guild::{Banner, Battle, Guild, Place, Role, Round, Said, Season};
use crate::luck;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::costumes::Way;
use crate::rules::guild as spec;
use crate::rules::throne::CHAMPION;
use crate::world::World;
use super::*;

/// The first battle starts as soon as guilds appear.
pub fn begin(world: &mut World) {
    if world.round.is_none() {
        start(world, Round { number: 1, started: now(), ends: now() + spec::ROUND });
    }
}

/// A new battle: everyone gets a new baseline and a new rival from the same arena with a similar gain in the last battle.
fn start(world: &mut World, round: Round) {
    replace_lost_leaders(world); // while it can still be seen who is a newcomer
    let season = round.number % spec::ROUNDS == 1;
    world.round = Some(round);
    for guild in world.guilds.values_mut() {
        guild.rival = None;
        for member in &mut guild.members {
            if let Some(one) = world.accounts.get(&member.id) {
                if season {
                    member.stones = stones(one);
                }
                (member.rating, member.gave, member.fresh) = (one.rating(), member.given, false);
            }
        }
    }
    let human = |guild: &Guild| guild.members.iter().any(|member| world.accounts.get(&member.id).is_none_or(|one| !one.is_bot()));
    let mut names: Vec<((i64, i64), bool, String)> = world.guilds.iter().map(|(name, guild)| ((guild.arena, guild.delta), human(guild), name.clone())).collect();
    luck::shuffle(&mut names);
    names.sort_by_key(|(alike, ..)| *alike);
    if names.len() % 2 == 1 {
        names.remove(names.iter().rposition(|(_, human, _)| !human).unwrap_or(0)); // someone will be left without a pair, let it be bots
    }
    for pair in names.chunks(2) {
        for (mine, theirs) in [(0, 1), (1, 0)] {
            world.guilds.get_mut(&pair[mine].2).expect("there is a guild").rival = Some(pair[theirs].2.clone());
        }
    }
}

/// A leader who has not logged in for long gives way to the strongest of those who do and are no longer newcomers.
fn replace_lost_leaders(world: &mut World) {
    let here = |world: &World, id: &str| world.accounts.get(id).is_some_and(|one| world.online(one) || now() - one.seen < spec::LEADER_AWAY);
    let lost: Vec<(String, Id, Id)> = world.guilds.iter().filter_map(|(name, guild)| {
        let leader = guild.leader().filter(|leader| !here(world, &leader.id))?;
        let heir = guild.members.iter().filter(|member| !member.fresh && here(world, &member.id)).max_by_key(|member| world.accounts[&member.id].rating())?;
        Some((name.clone(), leader.id.clone(), heir.id.clone()))
    }).collect();
    for (name, leader, heir) in lost {
        let guild = world.guilds.get_mut(&name).expect("there is a guild");
        guild.member_mut(&leader).expect("there is a member").role = Role::Member;
        guild.member_mut(&heir).expect("there is a member").role = Role::Leader;
        say(guild, Said::Heir, Some(&world.accounts[&heir]), String::new(), None);
    }
}

/// Sums up battles whose time is up. No member may be busy at this moment.
pub fn close_due(world: &mut World) {
    while let Some(round) = world.round.clone().filter(|round| round.ends <= now()) {
        finish(world, round.number);
        if round.number % spec::ROUNDS == 0 {
            finish_season(world, round.number / spec::ROUNDS);
        }
        start(world, Round { number: round.number + 1, started: round.ends, ends: round.ends + spec::ROUND });
    }
}

fn finish(world: &mut World, number: i64) {
    let before = world.guilds.clone();
    let scores: BTreeMap<&String, i64> = before.iter().map(|(name, guild)| (name, score(world, None, guild))).collect();
    for (name, old) in &before {
        let battle = old.rival.as_ref().and_then(|rival| Some(Battle {
            ours: old.banner(name), theirs: before.get(rival)?.banner(rival), score: (scores[name], scores[rival]) }));
        let won = battle.as_ref().is_some_and(|battle| battle.score.0 > battle.score.1);
        let mut best: Vec<_> = old.members.iter().filter(|member| fights(old, member)).filter_map(|member| {
            let one = world.accounts.get(&member.id)?;
            Some((gain(old, member, one), member.id.clone(), one.name.clone(), one.level))
        }).filter(|(gain, ..)| *gain > 0).collect();
        best.sort_by_key(|(gain, ..)| -gain);
        let active = best.len().min((old.members.len() as f64 * spec::ACTIVE).ceil() as usize);
        for member in old.members.iter().filter(|member| !member.fresh) {
            let Some(one) = world.edit(&member.id) else { continue };
            let busy = gain(old, member, one) != 0; // whoever sat out the whole battle idle gets no reward
            let glory = if won && busy { spec::glory(stolen(member, one)) } else { 0 };
            let orbs = if won && best[..active].iter().any(|(_, id, ..)| *id == member.id) { spec::ACTIVE_ORBS } else { 0 };
            let (rating, xp) = (gain(old, member, one), member.given - member.gave);
            if let Some(battle) = battle.clone() {
                one.parcel(format!("battle{number}"), What::Battle { battle, won, glory, orbs, rating, xp });
            }
        }
        let guild = world.guilds.get_mut(name).expect("there is a guild");
        guild.delta = scores[name];
        if battle.is_some() {
            guild.members.iter_mut().filter(|member| !member.fresh).for_each(|member| member.battles += 1);
            guild.battles.push(won);
            guild.score += scores[name];
            guild.wins += i64::from(won);
            say(guild, if won { Said::Won } else { Said::Lost }, None, String::new(), battle);
            guild.chat.last_mut().expect("the result has just been written").best =
                best.into_iter().take(spec::BEST).map(|(gain, _, name, level)| (name, level, gain)).collect();
        }
    }
}

/// The arena's guilds by score, from strongest to weakest.
fn table(world: &World, arena: i64) -> Vec<(&String, &Guild)> {
    let mut rows: Vec<_> = world.guilds.iter().filter(|(_, guild)| guild.arena == arena).collect();
    rows.sort_by_key(|(_, guild)| -guild.score);
    rows
}

/// Who took gold, silver and bronze of the Crown Arena.
fn medalists(places: &[Place]) -> impl Iterator<Item = &Place> {
    places.iter().filter(|one| one.arena == spec::CROWN && one.place <= spec::MEDALS && one.score > 0)
}

/// End of an arena season: chests, the reward for the place and another arena.
fn finish_season(world: &mut World, season: i64) {
    let places: Vec<Place> = (1..=spec::CROWN).flat_map(|arena| {
        table(world, arena).into_iter().enumerate().map(move |(n, (name, guild))| Place {
            arena, place: n as i64 + 1, guild: guild.banner(name), members: guild.members.len() as i64, score: guild.score })
    }).collect();
    world.season = Some(Season { number: season, places: places.clone() });
    let champions: Vec<Id> = medalists(&places).flat_map(|one| &world.guilds[&one.guild.name].members).filter(|member| !member.fresh).map(|member| member.id.clone()).collect();
    if !champions.is_empty() {
        throne::pass_on(world, CHAMPION, &champions);
    }
    for Place { guild: Banner { name, .. }, place: rank, .. } in places {
        let guild = world.guilds.get_mut(&name).expect("there is a guild");
        let (arena, wins) = (guild.arena, guild.battles.iter().filter(|won| **won).count() as i64);
        let step = if rank <= spec::UP { 1 } else { -i64::from(rank > spec::STAY) };
        guild.arena = (arena + step).clamp(1, spec::CROWN);
        (guild.battles, guild.score) = (vec![], 0);
        let next = guild.arena;
        for member in guild.members.clone() {
            let (_, _, most) = spec::STATUSES[spec::status(member.battles) - 1];
            let Some(one) = world.edit(&member.id).filter(|_| most > 0) else { continue }; // no rewards for newcomers
            one.parcel(format!("arena{season}"), What::Arena { season, arena, next, rank, wins, chests: wins.min(most) });
            if rank == 1 {
                costumes::award(one, &Way::Season((season - 1) % SEASONS_WITH_COSTUMES + 1));
            }
        }
    }
}

pub(super) fn battle_message(battle: &Battle) -> Msg {
    msg! { 1 => banner(&battle.ours), 2 => banner(&battle.theirs), 3 => battle.score.0, 4 => battle.score.1 }
}

pub(super) fn battle(world: &World, me: &Account, name: &str, guild: &Guild) -> Option<Msg> {
    let rival = guild.rival.as_ref()?;
    let other = world.guilds.get(rival)?;
    Some(battle_message(&Battle { ours: guild.banner(name), theirs: other.banner(rival), score: (score(world, Some(me), guild), score(world, Some(me), other)) }))
}

pub fn fight(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let now = world.guild_of(&me.id).and_then(|(name, guild)| battle(world, me, name, guild));
    msg! { answer::GUILD_BATTLE => msg! { 1 => Maybe(now) } }
}

/// A guild in the table of a finished season.
fn result(one: &Place) -> Msg {
    msg! { 1 => banner(&one.guild), 2 => one.members, 3 => one.score, 4 => one.place }
}

/// The original has three Crown Arenas at once: 0 red, 1 white, 2 green. We have only enough guilds for one.
const RED: i64 = 0;

/// How a season ended. Only the last table is stored, the others are known only from the parcel.
fn past(world: &World, me: &Account, wanted: i64) -> Option<Msg> {
    let (arena, rank) = me.parcels.iter().find_map(|note| match note.what {
        What::Arena { season, arena, rank, .. } if season == wanted => Some((arena, rank)),
        _ => None,
    })?;
    let places = world.season.iter().filter(|one| one.number == wanted).flat_map(|one| &one.places).filter(|one| one.arena == arena);
    let list: Vec<Msg> = places.map(result).collect();
    Some(msg! { answer::ARENA => msg! { 1 => spec::arena_id(arena), 3 => rank, 4 => spec::SIZE, 5 => list, 8 => RED } })
}

/// Arena: 1 which one, 2 our score, 3 our place, 4 number of places in the arena, 5 guilds by place, 6 battles left, 8 crown colour.
/// The current or a past one is asked for.
pub fn arena(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    if let Some(out) = ask.sub(98).sub(2).int(1).and_then(|season| past(world, me, season)) {
        return out;
    }
    let Some((mine, guild)) = world.guild_of(&me.id) else { return error("no guild") }; // an empty reply crashes the client
    let now = |guild: &Guild| guild.score + score(world, Some(me), guild);
    let mut rows = table(world, guild.arena);
    rows.sort_by_key(|(_, guild)| -now(guild));
    let place = rows.iter().position(|(name, _)| *name == mine).map(|n| n + 1);
    let left = world.round.as_ref().map(|round| spec::ROUNDS - (round.number - 1) % spec::ROUNDS);
    let list = rows.into_iter().enumerate().map(|(n, (name, guild))| msg! { 1 => banner(&guild.banner(name)), 2 => guild.members.len(), 3 => now(guild), 4 => n + 1 });
    msg! { answer::ARENA => msg! { 1 => spec::arena_id(guild.arena), 2 => now(guild), 3 => Maybe(place), 4 => spec::SIZE, 5 => list.collect::<Vec<_>>(), 6 => Maybe(left), 8 => RED } }
}

/// "Crown Champions": gold, silver and bronze of the last season.
pub fn champions(world: &mut World, _: &mut Account, _: &Msg) -> Msg {
    let list = |medal| world.season.iter().flat_map(|season| medalists(&season.places)).filter(|one| one.place == medal).map(result).collect::<Vec<_>>();
    let lists = (1..=spec::MEDALS).map(|medal| msg! { 1 => medal, 2 => list(medal) });
    msg! { answer::CHAMPIONS => msg! { 1 => lists.collect::<Vec<_>>() } }
}
