//! What is shown in the panel.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::commands::{self, raiding};
use super::{draft, fields};
use crate::account::{Account, Id};
use crate::bots::{Script, away, compose::DEATHS_MOST, strength};
use crate::clock::{self, DAY, HOUR, now};
use crate::designer::{self, Design};
use crate::game::friends::{Bond, bonds};
use crate::game::{contracts, daily, events, feast, guild, hall, home, pass, race, rare, ritual, spinner as game_spinner, throne, traps};
use crate::guild::Member;
use crate::rules::{self, bazaar::{EVERY, Ware}, blessings, cards::CARDS, castle::{self, Branch}, contracts as orders, costumes, dungeon, events::{BOOSTERS, EVENTS}, feast::{self as feasts, FEASTS}, friends, guild as guilds, hall as halls, league, pass as tickets, quests, rare::{RARES, Rare}, rush::RUSHES, secret, raid, rules, skins, solo, spells::{SPELLS, Spell, spell}, spinner, stickers, throne as throne_rules, totem as totems, trap_costumes, traps::trap, tournament::{CONTESTS, contest_named}};
use crate::server::Server;
use crate::world::{Slot, World};

fn left(until: f64) -> i64 {
    (until - now()).max(0.0) as i64
}

fn days_left(until: f64) -> i64 {
    (left(until) as f64 / DAY).ceil() as i64
}

/// How many seconds ago they were in the game; zero if in the game.
fn seen(world: &World, one: &Account) -> i64 {
    if world.online(one) { 0 } else { away(one.seen) as i64 }
}

fn thief(one: &Account) -> Option<&str> {
    one.siege.as_ref().filter(|siege| siege.until > now()).map(|siege| siege.name.as_str())
}

/// Summary and list of all accounts.
pub fn summary(server: &Server, world: &World) -> Value {
    let accounts: Vec<Value> = world.accounts.values().map(|one| json!({
        "id": one.id, "code": one.code, "name": one.name, "bot": one.is_bot(), "level": one.level, "rating": one.rating(), "league": one.league_number(),
        "online": world.online(one), "shield": left(one.shield), "siege": thief(one), "seen": seen(world, one), "frozen": left(one.frozen),
        "banned": one.banned, "reports": one.reports.len(),
    })).collect();
    let tables: Vec<Value> = world.tables.iter().map(|(id, table)| {
        let mut members: Vec<&Account> = table.members.iter().filter_map(|id| world.accounts.get(id)).collect();
        members.sort_by_key(|one| (-one.rating(), one.is_bot()));
        json!({"id": id, "league": table.league, "left": left(table.ends), "members": members.iter().map(|one| &one.id).collect::<Vec<_>>()})
    }).collect();
    let people = world.people().count();
    json!({
        "server": {
            "uptime": (clock::real() - server.started) as i64, "online": world.accounts.values().filter(|one| world.online(one)).count(),
            "people": people, "bots": world.accounts.len() - people,
            "raids": world.accounts.values().filter(|one| thief(one).is_some()).count(), "still": world.still, "closed": (world.closed - clock::real()).max(0.0) as i64,
        },
        "news": world.news.iter().rev().map(|one| json!({"id": one.id, "title": one.title, "text": one.text, "picture": one.picture.as_ref().map(|picture| &picture.file),
            "button": one.button.as_ref().map(|button| &button.title), "link": one.button.as_ref().map(|button| &button.link), "ago": away(one.at) as i64,
            "read": world.people().filter(|reader| reader.news >= one.id).count()})).collect::<Vec<_>>(),
        "codes": world.codes.iter().rev().map(|promo| json!({"code": promo.code, "wares": promo.wares, "most": promo.most, "used": promo.used.len()})).collect::<Vec<_>>(),
        "accounts": accounts, "tables": tables, "guilds": guilds(world), "fair": slot(world.fair.as_ref(), world.quiet.fair), "rare": slot(world.rare.as_ref(), world.quiet.rare), "cup": slot(world.cup.as_ref(), world.quiet.cup), "feast": slot(world.feast.as_ref(), world.quiet.feast), "rush": slot(world.rush.as_ref(), world.quiet.rush),
        "events": world.events.iter().rev().map(|event| json!({"n": event.number, "ago": away(event.at) as i64, "text": event.text,
            "account": event.account.as_ref().filter(|id| world.accounts.contains_key(*id))})).collect::<Vec<_>>(),
    })
}

/// What is on this week: the event itself, how long it has left and whether to expect the next one by the calendar.
fn slot(slot: Option<&Slot>, quiet: bool) -> Value {
    let runs = slot.filter(|slot| !slot.closed && slot.ends > now());
    json!({"what": runs.map(|slot| &slot.what), "left": runs.map_or(0, |slot| left(slot.ends)), "calendar": !quiet})
}

/// Guilds from strong to weak; members by their gain in the battle.
fn guilds(world: &World) -> Vec<Value> {
    guild::ranking(world, None).into_iter().map(|(name, one)| {
        let mut members: Vec<(i64, &Member)> = one.members.iter().filter_map(|member| Some((guild::gain(one, member, world.accounts.get(&member.id)?), member))).collect();
        members.sort_by_key(|(gain, member)| (-gain, -(member.role as i64)));
        let rival = one.rival.as_ref().and_then(|rival| Some(json!({"name": rival, "score": guild::score(world, None, world.guilds.get(rival)?)})));
        json!({
            "name": name, "level": one.level, "xp": one.xp, "xp_needed": guilds::xp_needed(one.level), "seats": guilds::seats(one.level), "least": one.least, "arena": one.arena, "badge": one.badge,
            "score": guild::score(world, None, one), "rival": rival, "left": world.round.as_ref().map_or(0, |round| left(round.ends)),
            "members": members.iter().map(|(gain, member)| json!({"id": member.id, "role": member.role, "gain": gain, "fresh": member.fresh})).collect::<Vec<_>>(),
        })
    }).collect()
}

/// What exists at all: names and limits for editing. Changes only when the tables are reread.
pub fn rulebook() -> Value {
    let rules = rules();
    json!({
        "leagues": rules.leagues.leagues.iter().map(|one| &one.title).collect::<Vec<_>>(),
        "fairs": EVENTS.map(|event| json!({"id": event.id(), "title": event.spec().title, "ticket": event.spec().ticket})),
        "rushs": RUSHES.iter().map(|spec| json!({"id": spec.id, "title": spec.title})).collect::<Vec<_>>(),
        "rares": RARES.map(|rare| json!({"id": rare.id(), "title": rare.title()})),
        "feasts": FEASTS.iter().map(|feast| json!({"id": feast.id, "title": feast.title, "coins": feast.coins.iter().map(|coin| coin.title).collect::<Vec<_>>(),
            "cards": feast.deck().into_iter().map(|card| json!({"id": card, "title": feasts::title(card)})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "cups": CONTESTS.iter().map(|one| json!({"id": one.id, "title": one.title})).collect::<Vec<_>>(),
        "arenas": guilds::ARENAS, "spheres": fields::SPHERES.map(|(id, title, _)| json!({"id": id, "title": title})),
        "uniques": halls::RARITIES.iter().zip(1..).map(|(title, rarity)| json!({"title": title,
            "kinds": (1..=halls::UNIQUES).filter(|kind| halls::rarity(*kind) == rarity).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "stickers": rules.stickers.iter().map(|one| json!({"id": one.id, "title": one.title})).collect::<Vec<_>>(),
        "skins": skins::SKINS.iter().map(|one| json!({"id": one.id, "title": one.title, "level": one.level(), "way": one.short(), "door": one.door.is_some()})).collect::<Vec<_>>(),
        "trap_costumes": trap_costumes::all().map(|one| json!({"id": one.id, "title": format!("{}, {}", trap(one.trap).map_or("", |trap| &trap.title), one.title)})).collect::<Vec<_>>(),
        "spells": SPELLS.iter().map(|one| json!({"id": one.id, "title": one.title, "lasting": one.lasting, "most": fields::spell_most(one)})).collect::<Vec<_>>(),
        "mind": fields::MIND.map(|(name, title, most)| json!({"id": name, "title": title, "most": most})),
        "colours": totems::COLOURS, "reports": rules::REPORTS,
        "potions": totems::POTIONS.iter().map(|(_, id)| json!({"id": id, "title": totems::POTION_TEXTS.iter().find(|(name, ..)| name == id).map(|(_, title, _)| title)})).collect::<Vec<_>>(),
        "gods": blessings::GODS.iter().map(|god| json!({"id": (*god as i64).to_string(), "title": blessings::title(*god)})).collect::<Vec<_>>(),
        "artifacts": throne_rules::ARTIFACTS.iter().zip(throne_rules::TITLES).map(|(kind, title)| json!({"kind": kind, "title": title})).collect::<Vec<_>>(),
        "thrones": thrones().map(|(id, level)| json!({"title": throne_title(id), "level": level + 1})).collect::<Vec<_>>(),
        "castle": castle::all().map(|up| json!({"id": up.id, "title": up.title, "tree": castle::branch_of(&up.id) == Branch::Tree, "most": up.levels()})).collect::<Vec<_>>(),
        "traps": rules.traps.iter().map(|trap| json!({"kind": trap.kind, "title": trap.title, "most": trap.damage.len()})).collect::<Vec<_>>(),
        "costumes": rules.costumes.iter().map(|one| json!({"id": one.id, "title": one.title, "rank": one.rank, "way": one.short(), "note": one.note})).collect::<Vec<_>>(),
        "levels": designer::levels().collect::<Vec<_>>(), "tricky": rules.traps.iter().map(|trap| trap.kind).filter(|kind| sim::tricky(*kind as i32)).collect::<Vec<_>>(), "patience": designer::PATIENCE,
        "homes": dungeon::numbers().collect::<Vec<_>>(), "most": limits(), "parts": fields::FIELDS.iter().map(|field| (field.name, field.parts)).collect::<BTreeMap<_, _>>(),
    })
}

/// Limits for editing.
fn limits() -> Value {
    json!({
        "level": rules::LEVEL_MOST, "gold": rules::GOLD_MOST, "orbs": rules::ORBS_MOST, "tears": rules::TEARS_MOST, "key": quests::PARTS, "days": rules::daily::WEEK - 1, "emeralds": halls::EMERALDS_MOST, "gem": totems::GEM_MOST, "things": fields::THINGS_MOST, "vault": fields::VAULT_MOST,
        "tokens": friends::TOKENS - 1, "glory": fields::GLORY_MOST, "restored": fields::RESTORED_MOST, "slots": stickers::SLOTS_MOST, "guild": guilds::LEVEL_MOST, "friends": friends::MOST, "totem": fields::TOTEM_MOST, "cells": totems::CELL_PRICES.len(), "solo": solo::count(),
        "deaths": DEATHS_MOST, "minutes": commands::SIEGE_MOST, "tries": castle::HOLES_MOST, "brews": totems::POTIONS_PER_RAID, "stars": rules::stars::NEEDED, "suns": secret::SUNS_MOST, "strong": secret::SUPER_MOST, "secret": secret::STEPS,
        "blessings": blessings::MOST, "boosts": fields::SPELL_HOURS, "spins": spinner::PRICES.len(), "pause": fields::RACE_PAUSE_MOST, "pass": tickets::MOST, "boost": tickets::BOOST_MOST, "fame": orders::MOST, "architect": fields::TERM_MOST, "sets": totems::TRAP_SETS.len(), "points": fields::POINTS_MOST, "booster": BOOSTERS.len(),
    })
}

/// All thrones and levels in order, as the `throne` field understands them.
fn thrones() -> impl Iterator<Item = (&'static str, i64)> {
    throne_rules::steps().map(|(id, level, _)| (id, level)).chain(throne_rules::HONOURS.map(|id| (id, 0)))
}

fn throne_title(id: &str) -> &'static str {
    rules().thrones.iter().find(|throne| throne.id == id).map_or("", |throne| &throne.title)
}

/// Things, costumes and completed levels.
fn stuff(world: &World, one: &Account) -> Value {
    let artifacts = throne_rules::ARTIFACTS.iter().map(|kind| (kind.to_string(), one.artifacts.get(kind).copied().unwrap_or(0)));
    let potions = totems::POTIONS.iter().map(|(_, id)| (*id, one.potions.get(*id).copied().unwrap_or(0)));
    json!({
        "artifacts": artifacts.collect::<BTreeMap<_, _>>(), "potions": potions.collect::<BTreeMap<_, _>>(),
        "costume": one.costume, "costumes": one.costumes, "hall": treasury(one), "tears": one.tears, "key": one.quests.parts, "quests": tasks(one), "days": daily::days(one), "weeks": one.daily.weeks, "spells": magic(one), "boosts": boosts(one), "purse": one.gold_most(), "slots": one.stickers.slots, "stuck": one.stickers.stuck.len(),
        "stickers": rules().stickers.iter().map(|sticker| (sticker.id.as_str(), one.stickers.own.get(&sticker.id).copied().unwrap_or(0))).collect::<BTreeMap<_, _>>(),
        "skin": one.skin, "skins": one.skins, "doors": skins::SKINS.iter().filter(|skin| skin.door.is_some()).map(|skin| (skin.id, i64::from(one.doors.iter().any(|own| own == skin.id)))).collect::<BTreeMap<_, _>>(), "trap_costumes": trap_costumes::all().map(|suit| (suit.id.clone(), i64::from(one.trap_costumes.own.contains(&suit.id)) + i64::from(one.trap_costumes.worn.get(&suit.trap) == Some(&suit.id)))).collect::<BTreeMap<_, _>>(), "bazaar": stall(one), "stars": one.stars.had, "suns": one.suns.common, "strong": one.suns.strong,
        "secret": one.ritual.as_ref().and_then(|ritual| ritual.secret.as_ref()).map_or(0, |secret| secret.step),
        "blessings": blessings::GODS.iter().map(|god| ((*god as i64).to_string(), one.blessings.get(&(*god as i64)).map_or(0, |blessing| blessing.got))).collect::<BTreeMap<_, _>>(),
        "spins": game_spinner::spent(one), "race": race::current(world, one).map(|(_, race)| race::points(one, race)), "pause": left(one.runner.rests + 59.0) / 60,
        "pass": pass::opened(one).then_some(one.pass.stars), "premium": i64::from(one.pass.premium), "boost": one.pass.boost,
        "missions": one.pass.tasks.iter().enumerate().map(|(tier, task)| json!({"id": tier.to_string(), "title": task.kind.title(), "have": one.done(task), "need": task.need, "open": !task.taken})).collect::<Vec<_>>(),
        "architect": days_left(one.architect), "trap_set": one.trap_set, "silver_card": days_left(one.cards.get(CARDS[0].id).copied().unwrap_or(0.0)), "golden_card": days_left(one.cards.get(CARDS[1].id).copied().unwrap_or(0.0)),
        "fame": contracts::opened(one).then_some(one.contracts.fame),
        "contracts": one.contracts.days.iter().take(one.contracts.open).enumerate().flat_map(|(day, tasks)| tasks.iter().enumerate().map(move |(tier, task)| (day, tier, task)))
            .map(|(day, tier, task)| json!({"id": format!("{day}-{tier}"), "day": day + 1, "title": task.kind.title(), "have": one.done(task), "need": task.need, "open": !task.taken && !task.missed})).collect::<Vec<_>>(),
        "run": race::current(world, one).map(|(_, race)| json!({"title": race.goal.title(), "need": race.need, "left": left(race.ends)})),
        "fair": one.fair.event.filter(|event| events::open(one, *event)).map(|event| json!({"id": event.id(), "title": event.spec().title, "ticket": event.spec().ticket})),
        "tickets": one.fair.tickets, "points": one.fair.points, "booster": one.fair.boost,
        "sticks": one.guest.fever.sticks, "fever": rare::running(one) == Some(Rare::Fever), "feast": feast::running(one).map(|feast| feast.id),
        "coins": one.party.coins.iter().enumerate().map(|(coin, count)| (coin.to_string(), count)).collect::<BTreeMap<_, _>>(), 
        "postcards": feast::running(one).into_iter().flat_map(|feast| feast.deck()).map(|card| (card.to_string(), [&one.party.cards, &one.party.chosen].iter().filter(|own| own.contains(&card)).count())).collect::<BTreeMap<_, _>>(),
        "score": one.cup.score, "cup": contest_named(&one.cup.contest).filter(|_| one.cup.ends > now()).map(|contest| contest.title),
        "solo": (1..=solo::count()).take_while(|n| one.solo.get(n).is_some_and(|level| level.stars > 0)).count(),
    })
}

/// The Bazaar stall: in how long the new goods come and the goods themselves (`rank` - rarity, `gone` - the place is empty).
fn stall(one: &Account) -> Value {
    let lots = one.bazaar.lots.iter().map(|lot| {
        let (kind, title, count) = match &lot.ware {
            Ware::Gold(count) => ("gold", "Gold".into(), count),
            Ware::Orbs(count) => ("orb", "Orbs".into(), count),
            Ware::Emeralds(count) => ("emerald", "Emeralds".into(), count),
            Ware::Tears(count) => ("tear", "Tears".into(), count),
            Ware::Suns(count) | Ware::Strong(count) => ("sun", "Suns".into(), count),
            Ware::Picks(count) => ("key", "Lock Picks".into(), count),
            Ware::Potion(id, count) => (id.as_str(), totems::POTION_TEXTS.iter().find(|(name, ..)| name == id).map_or_else(String::new, |(_, title, _)| (*title).into()), count),
            Ware::Costume(id) => ("shirt", costumes::costume(id).map_or(String::new(), |one| one.title.clone()), &1),
            Ware::Glory(count) => ("glory", "Honor".into(), count),
            Ware::Artifact(_, count) => ("artifact", "Artifacts".into(), count),
            Ware::Gem { value, .. } => ("gem", "Gem".into(), value),
            Ware::Unique(_, count) => ("gem", "Unique gem".into(), count),
            Ware::Coin(_, count) => ("gift", "Souvenirs".into(), count),
            Ware::Spell(id, minutes) => ("wand", spell(id).map_or_else(String::new, |one| one.title.to_owned()), minutes),
        };
        json!({"rank": lot.rank, "kind": kind, "title": title, "count": count, "minutes": matches!(lot.ware, Ware::Spell(..)), "gone": lot.gone})
    });
    json!({"left": left(one.bazaar.at + EVERY), "lots": lots.collect::<Vec<_>>()})
}

fn totem(one: &Account) -> Value {
    let spec = one.totem_spec();
    json!({"level": one.totem.level, "sockets": spec.sockets, "teeth": spec.teeth, "broken": one.totem.broken.len(), "restored": one.totem.restored})
}

fn brain(script: &Script) -> Value {
    json!({"mind": mind(script), "visits": script.visits, "next": left(script.next)})
}

/// Bot stamina in percent.
fn mind(script: &Script) -> Value {
    json!(BTreeMap::from([("skill", script.skill), ("peak", script.peak), ("swing", script.swing), ("energy", strength::energy(script))].map(|(name, share)| (name, (share * 100.0).round() as i64))))
}

/// Levels of permanent spells and how many hours temporary ones have left.
fn magic(one: &Account) -> Value {
    let count = |spell: &Spell| if spell.lasting { one.spells.levels.get(spell.id).copied().unwrap_or(0) } else { hours(one, spell) };
    json!(SPELLS.iter().map(|spell| (spell.id, count(spell))).collect::<BTreeMap<_, _>>())
}
/// How many more hours the permanent ones are boosted.
fn boosts(one: &Account) -> Value {
    json!(SPELLS.iter().filter(|spell| spell.lasting).map(|spell| (spell.id, hours(one, spell))).collect::<BTreeMap<_, _>>())
}
fn hours(one: &Account, spell: &Spell) -> i64 {
    (one.spells.left(spell.id) / HOUR).ceil() as i64
}

fn treasury(one: &Account) -> Value {
    let spheres = fields::SPHERES.map(|(name, _, sphere)| (name, hall::waiting(one, sphere)));
    let uniques = (1..=halls::UNIQUES).map(|kind| (kind.to_string(), one.hall.uniques.get(&kind).copied().unwrap_or(0)));
    json!({"emeralds": one.emeralds, "rating": one.hall.rating, "spheres": BTreeMap::from(spheres), "uniques": uniques.collect::<BTreeMap<_, _>>()})
}

/// Daily quests. An empty list means they are still locked.
fn tasks(one: &Account) -> Value {
    json!(one.quests.list.iter().map(|quest| json!({"slot": quest.slot, "title": quests::quest_named(&quest.kind).map(|kind| kind.title), "have": quest.have, "need": quest.need,
        "open": quest.state.is_open()})).collect::<Vec<_>>())
}

/// Friends and requests (those awaiting a reply first), stolen gems and reports.
fn social(world: &World, one: &Account) -> Value {
    let name = |id: &Id| world.accounts.get(id).map(|other| other.name.as_str());
    let named = |id: &Option<Id>| id.as_ref().and_then(|id| name(id).map(|name| json!({"id": id, "name": name})));
    let kind = |bond| match bond {
        Bond::Friend => "friend",
        Bond::Asked => "asked",
        Bond::Asks => "asks",
    };
    let friends = bonds(world, one).into_iter().map(|(other, bond)| json!({"id": other.id, "name": other.name, "bot": other.is_bot(), "bond": kind(bond)}));
    let thefts = one.thefts.iter().rev().filter(|theft| theft.thief.is_some()).map(|theft| json!({
        "id": theft.id, "value": theft.value, "colour": theft.colour, "ago": away(theft.at) as i64, "thief": named(&theft.thief),
        "returned": theft.returned, "saver": named(&theft.saver), "tried": theft.tried, "helpers": theft.helpers.len(),
    }));
    let reports = one.reports.iter().rev().map(|report| json!({"by": report.by, "name": name(&report.by), "reason": report.reason, "ago": away(report.at) as i64}));
    json!({"friends": friends.collect::<Vec<_>>(), "tokens": one.tokens, "glory": one.glory, "thefts": thefts.collect::<Vec<_>>(), "reports": reports.collect::<Vec<_>>()})
}

/// The room by rows and the items, as `sim` knows them.
fn room(one: &Account) -> Value {
    let place = designer::place(one);
    json!({"room": place.room, "things": place.objects, "difficulty": home::difficulty(one), "fits": designer::fits(&place, &[])})
}

/// Layout search: what was asked and what was found.
fn design(design: &Design) -> Value {
    json!({"difficulty": design.brief.difficulty, "kinds": design.brief.kinds, "spent": away(design.began) as i64, "done": design.done, "found": design.found.as_ref()
        .map(|found| json!({"difficulty": found.plan.difficulty, "things": found.plan.dungeon.objects, "odds": found.odds}))})
}

/// One account's card.
pub fn account(world: &World, one: &Account) -> Value {
    let (cells, burns) = (one.cell_count(), ritual::runs(one));
    let mut gems: Vec<_> = one.gems.iter().collect();
    gems.sort_by_key(|gem| (gem.slot < cells, gem.slot));
    let gems: Vec<Value> = gems.iter().map(|gem| json!({"slot": gem.slot, "value": gem.value, "colour": gem.colour,
        "totem": gem.slot >= cells, "burning": burns && gem.slot >= cells})).collect();
    let now_is = match ritual::left(one) {
        None => "none",
        Some(_) if !burns => "paused",
        Some(left) => if left > 0.0 { "runs" } else { "done" },
    };
    let ((throne_name, throne_level), own) = (throne::last(one), traps::kinds(one));
    let step = thrones().position(|one| one == (throne_name, throne_level)).map_or(1, |n| n + 1);
    let log: Vec<Value> = one.log.iter().rev().take(10).map(|entry| json!({
        "id": entry.thief, "name": entry.name, "ago": away(entry.at) as i64, "stars": entry.stars, "gold": entry.gold, "deaths": entry.deaths,
        "gem": one.thefts.iter().find(|theft| Some(&theft.id) == entry.theft.as_ref()).map(|theft| theft.value),
    })).collect();
    json!({
        "id": one.id, "code": one.code, "name": one.name, "bot": one.is_bot(), "level": one.level, "xp": one.xp, "xp_needed": rules::xp_needed(one.level),
        "gold": one.gold, "orbs": one.orbs, "picks": one.picks(), "picks_most": one.picks_most(),
        "rating": one.rating(), "league": one.league_number(), "goals": (1..=league::count()).map(|number| one.league_goal(number)).collect::<Vec<_>>(), "online": world.online(one), "ready": one.learned(raid::THEFT_LESSON),
        "peace": one.peace, "shield": left(one.shield), "created": away(one.created) as i64, "seen": seen(world, one),
        "home": dungeon::number(&one.home), "lock": {"holes": castle::lock_holes(one.castle_level(castle::LOCK)), "price": castle::pick_price(one.castle_level(castle::LOCK))}, "totem": totem(one),
        "throne": {"title": throne_title(throne_name), "level": throne_level + 1, "step": step}, "health": throne::health(one),
        "traps": rules().traps.iter().filter_map(|trap| Some(json!({"kind": trap.kind, "title": trap.title, "level": one.traps.get(&trap.kind).map_or(own.contains(&trap.kind).then_some(0), |trap| Some(trap.done))? + 1}))).collect::<Vec<_>>(),
        "castle": castle::all().map(|up| json!({"id": up.id, "title": up.title, "level": one.castle_level(&up.id) + 1})).collect::<Vec<_>>(),
        "gems": {"cells": cells, "bought": one.cells, "list": gems},
        "ritual": {"now": now_is, "left": ritual::left(one).unwrap_or(0.0) as i64},
        "siege": one.siege.as_ref().map(|siege| json!({"id": siege.thief, "name": siege.name, "left": left(siege.until.min(siege.at + raid::LOCK_LIMIT))})),
        "order": one.order.as_ref().map(|order| json!({"name": world.accounts.get(&order.thief).map_or("?", |bot| &bot.name),
            "prepared": order.ready.is_some(), "round": order.round})),
        "dungeon": room(one), "design": world.designs.get(&one.id).map(design), "stuff": stuff(world, one), "social": social(world, one), "banned": one.banned,
        "log": log, "marks": draft::marks(one), "frozen": left(one.frozen), "raiding": raiding(world, one).is_some(),
        "script": one.script.as_ref().map(brain),
    })
}
