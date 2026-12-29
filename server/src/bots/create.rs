//! Population: new bots and the departure of forgotten ones.

use std::collections::BTreeSet;

use super::{Script, plan};
use crate::account::{Account, Gem, Id, League, Missions, Ritual, Solo, Stock, Target, Totem, TrapState};
use crate::clock::{DAY, now};
use crate::game::league::{settle as seat, table_of};
use crate::game::{castle, costumes as wear, friends, guild, home, missions, quests, throne as thrones, traps as workshop};
use crate::guild::{Craze, Guild, Role};
use crate::luck;
use crate::rules::{LESSONS, bots as spec, castle as castles, costumes, dungeon, guild as guilds, league, quests as daily, rules, solo, throne, totem, traps, xp_needed};
use crate::world::World;

/// Maintains the number of bots: they come from the same leagues as people and from neighbouring ones. Each sits at a table of its league.
pub fn populate(world: &mut World) {
    let missing = world.crowd.saturating_sub(world.bots().count());
    let leagues: Vec<i64> = world.people().filter_map(|one| one.league.as_ref()).map(|league| league.number).collect();
    if missing > 0 && !leagues.is_empty() {
        add(world, missing, &leagues);
    }
    let new: Vec<Id> = world.bots().filter(|bot| table_of(world, bot).is_none()).map(|bot| bot.id.clone()).collect();
    for id in new {
        world.with(&id, seat);
    }
    forget(world);
    gather_guilds(world);
}

/// Guilds that have existed for a long time: bots of similar strength, with their own level, battles and contributions.
fn gather_guilds(world: &mut World) {
    while world.guilds.len() < world.crowd / spec::GUILD_FOR {
        let mut free: Vec<(i64, Id)> = world.bots().filter(|bot| guild::opened(bot) && world.guild_of(&bot.id).is_none()).map(|bot| (bot.rating(), bot.id.clone())).collect();
        let names: Vec<&String> = rules().names.guilds.iter().filter(|name| !world.guilds.contains_key(*name)).collect();
        let (Some(name), true) = (luck::pick(&names), free.len() >= spec::GUILD_SIZE.0 as usize) else { return };
        free.sort_unstable();
        let size = (luck::between(spec::GUILD_SIZE.0, spec::GUILD_SIZE.1) as usize).min(free.len());
        let from = luck::below(free.len() - size + 1);
        let chosen = &free[from..from + size];
        let level = luck::between(1, 12);
        let mut members: Vec<_> = chosen.iter().map(|(_, id)| guild::newcomer(&world.accounts[id], Role::Member, 0)).collect();
        for member in &mut members {
            (member.battles, member.given) = (luck::between(0, 14), luck::between(0, 20_000 * level));
        }
        members.last_mut().expect("a guild has members").role = Role::Leader;
        let one = Guild {
            badge: *luck::pick(&guilds::BADGES).expect("there are crests"), language: guilds::LANGUAGE.into(), least: chosen[0].0 / 2 / 500 * 500, level, xp: luck::between(0, guilds::xp_needed(level) - 1), drained: None,
            members, chat: vec![], wins: luck::between(level, 6 * level), arena: 1, battles: vec![], score: 0, delta: 0, rival: None, craze: Craze::default(),
        };
        world.guilds.insert((*name).clone(), one);
    }
    if !world.guilds.is_empty() {
        guild::begin(world);
    }
}

pub fn add(world: &mut World, count: usize, leagues: &[i64]) {
    for _ in 0..count {
        let near = luck::pick(leagues).unwrap_or(&1) + luck::pick(&[-1, 0, 0, 1, 1, 2, 3]).unwrap();
        let number = near.clamp(1, league::count());
        let rows = league::newcomers(number, luck::below(1_000_000) as u64, luck::uniform(0.0, 1.0));
        let row = &rows[luck::below(rows.len())];
        create(world, Some(&row.name), row.rating, row.level, number);
    }
}

/// The surplus ones leave: those gone the longest and not seen by people at their league table, in the log or among friends.
fn forget(world: &mut World) {
    let extra = world.bots().count().saturating_sub(world.crowd + spec::EXTRA);
    if extra == 0 {
        return;
    }
    let mut needed = BTreeSet::<Id>::new();
    for one in world.people() {
        needed.extend(table_of(world, one).into_iter().flat_map(|table| world.tables[&table].members.iter().cloned()));
        needed.extend(one.log.iter().map(|entry| entry.thief.clone()));
        needed.extend(one.thefts.iter().filter_map(|theft| theft.thief.clone()));
        needed.extend(one.rival.iter().map(|met| met.id.clone()));
        needed.extend(one.siege.iter().map(|siege| siege.thief.clone()));
        needed.extend(one.order.iter().map(|order| order.thief.clone()));
        needed.extend(world.guild_of(&one.id).into_iter().flat_map(|(_, guild)| guild.members.iter().map(|member| member.id.clone())));
        needed.extend(friends::bonds(world, one).into_iter().map(|(other, _)| other.id.clone()));
        if let Some(Target::Rival(met)) = one.raid.as_ref().map(|raid| &raid.target) {
            needed.insert(met.id.clone());
        }
    }
    let mut spare: Vec<(f64, Id)> = world.bots().filter(|bot| !needed.contains(&bot.id)).map(|bot| (bot.seen, bot.id.clone())).collect();
    spare.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, id) in spare.into_iter().take(extra) {
        world.remove(&id);
    }
}

fn new_name(world: &World, wanted: Option<&str>) -> String {
    let taken = |name: &str| world.accounts.values().any(|one| one.name == name);
    if let Some(name) = wanted.filter(|name| !taken(name)) {
        return name.into();
    }
    loop {
        let name = spec::name();
        if !taken(&name) {
            return name;
        }
    }
}

/// A bot that has been playing for a long time: everything it has roughly matches its level and rating.
pub fn create(world: &mut World, name: Option<&str>, rating: i64, level: i64, number: i64) -> Id {
    let (moment, strength) = (now(), level as f64);
    let steps = (1.0 + rating as f64 / 800.0).log2() + luck::uniform(-0.6, 0.6);
    let spec = totem::totem(1 + steps.max(0.0) as i64);
    let mut broken = vec![];
    for _ in 0..luck::below(spec.teeth as usize) {
        broken.push(totem::next_tooth(spec.teeth, &broken));
    }
    let shops: Vec<String> = rules().costumes.iter().filter(|one| one.in_machine()).map(|one| one.id.clone()).collect();
    let mut wardrobe = vec![costumes::START.to_owned()];
    wardrobe.extend(luck::sample(&shops, ((strength * luck::uniform(0.0, 1.2)) as usize).min(12)));
    let start = Account::default();
    let mut bot = Account {
        id: world.next_id(500_001), code: luck::code(), name: new_name(world, name), secret: luck::token(16), tutorial: LESSONS.into(), created: moment - luck::uniform(5.0, 200.0) * DAY,
        seen: moment - luck::uniform(0.0, 0.6) * DAY,
        script: Some(character(level)), level, xp: luck::between(0, xp_needed(level).map_or(0, |needed| needed - 1)), gold: (luck::uniform(500.0, 6000.0) * strength.sqrt()) as i64,
        orbs: luck::between(5, 60 + 10 * level),
        lock_picks: Stock { at: moment, ..start.lock_picks.clone() }, mine: Stock { at: moment, ..start.mine.clone() },
        rituals: spec.level * spec.level - 1 + broken.len() as i64,
        artifacts: throne::ARTIFACTS.iter().filter(|_| spec.level > 1).map(|kind| (*kind, luck::between(0, (4 - kind).max(1)))).collect(),
        potions: totem::POTIONS.iter().map(|(_, potion)| ((*potion).to_owned(), luck::between(0, 2))).collect(),
        solo: (1..=solo::count().min((strength * luck::uniform(0.0, 7.0)) as i64))
            .map(|n| (n, Solo { stars: *luck::pick(&[1, 2, 3, 3]).unwrap(), ..Solo::default() })).collect(),
        costume: luck::pick(&wardrobe).cloned().unwrap_or_default(), costumes: wardrobe,
        league: Some(League { number, season: 1, started: moment, ends: league::season_end(moment), from: 0, last: None, table: None }),
        totem: Totem { broken, ..Totem::new(spec.level) }, ..start
    };
    let first = rules().missions.first.iter().take_while(|one| one.count != "level" || level >= one.goals[0]);
    bot.missions = Some(Missions { done: first.map(|one| (one.id.clone(), 1)).collect(), next: luck::below(9), ..Missions::default() });
    move_in(&mut bot);
    equip(&mut bot);
    treasure(&mut bot, rating);
    if quests::opened(&bot) {
        bot.tutorial.extend(daily::LESSONS);
        bot.tears = luck::between(0, 5 * level);
        bot.count("mazes", luck::between(1, level));
    }
    for (what, amount) in [("stones", 3 * level), ("pairs", 1), ("gold", 20_000 * level), ("returned", luck::between(0, level))] {
        bot.count(what, amount);
    }
    for one in &rules().missions.later {
        let made = missions::total(&bot, &one.count);
        let sums = one.goals.iter().scan(0, |sum, goal| { *sum = if one.is_total() { *goal } else { *sum + goal }; Some(*sum) });
        let passed = sums.filter(|sum| made >= *sum).count() as i64;
        if let Some(missions) = bot.missions.as_mut().filter(|_| passed > 0) {
            missions.done.insert(one.id.clone(), passed);
        }
    }
    missions::open(&mut bot);
    wear::arrive(&mut bot, spec::platform());
    let before = (bot.rating() as f64 * luck::uniform(0.95, 1.0)) as i64; // part of the rating was already gained this season
    bot.league.as_mut().expect("there is a league").from = before;
    let (id, pause) = (bot.id.clone(), DAY / bot.script.as_ref().map_or(1.0, |script| script.visits));
    world.accounts.insert(id.clone(), bot);
    plan(world, &id, moment + luck::uniform(0.0, pause));
    id
}

fn character(level: i64) -> Script {
    let hundredth = |value: f64| (value * 100.0).round() / 100.0;
    let peak = luck::gauss(spec::PEAK.0, spec::PEAK.1).clamp(spec::PEAK_LIMITS.0, spec::PEAK_LIMITS.1);
    Script {
        skill: hundredth(peak * spec::learnt(level) * luck::uniform(0.85, 1.1)), peak: hundredth(peak), swing: hundredth(luck::uniform(spec::SWING.0, spec::SWING.1)),
        visits: hundredth(luck::gauss(1.35, 0.55).exp().clamp(0.7, 14.0)), wakes: luck::below(24) as f64,
        raids: hundredth(luck::uniform(0.4, 3.0)), solo: hundredth(luck::uniform(0.02, 0.5)), builder: hundredth(luck::uniform(0.3, 1.0)),
        spender: hundredth(luck::uniform(0.0, 0.8)), style: hundredth(luck::uniform(0.0, 0.3)), picky: hundredth(luck::uniform(0.0, 0.3)),
        shields: luck::chance(0.15), ..Script::default()
    }
}

/// Throne, Tower, Tree and traps roughly matching the bot's level.
pub fn equip(bot: &mut Account) {
    let strength = bot.level as f64;
    thrones::reach(bot, (strength * luck::uniform(1.0, 1.9)) as usize);
    bot.castle.clear();
    for branch in castles::BRANCHES {
        for _ in 0..(strength * luck::uniform(1.0, 2.6)) as i64 {
            let open: Vec<&castles::Upgrade> = rules().castle.branch(branch).iter()
                .filter(|one| castle::is_open(bot, one) && bot.castle_level(&one.id) + 1 < one.levels().min(2 + 2 * bot.level)).collect();
            if let Some(one) = luck::pick(&open) {
                *bot.castle.entry(one.id.clone()).or_default() += 1;
            }
        }
    }
    let kinds: BTreeSet<i64> = bot.home.iter().flat_map(|home| &home.objects).map(|thing| i64::from(thing[0])).collect();
    bot.traps = kinds.into_iter().filter_map(traps::trap).map(|trap| {
        let done = (bot.level - 1 + luck::between(-1, 2)).clamp(0, trap.damage.len() as i64 - 1);
        (trap.kind, TrapState { done, ..TrapState::default() })
    }).collect();
}

/// Splits the rating into gems. If there are enough for all sockets, the best ones burn in the ritual.
fn treasure(bot: &mut Account, rating: i64) {
    let spec = bot.totem_spec();
    let count = if rating < 300 { 1 } else { luck::between(1, 7).max(spec.sockets) };
    let shares: Vec<f64> = (0..count).map(|_| luck::uniform(0.2, 1.0).powi(2)).collect();
    let mut values: Vec<i64> = shares[1..].iter().map(|share| (rating as f64 * share / shares.iter().sum::<f64>()) as i64).collect();
    values.push(rating - values.iter().sum::<i64>());
    values.retain(|value| *value > 0);
    let fits = |value: i64| spec.takes(value, bot.level);
    values.sort_unstable_by_key(|value| (!fits(*value), -value));
    let burns = values.iter().filter(|value| fits(**value)).count() as i64 >= spec.sockets && luck::chance(0.8);
    let sockets = if burns { spec.sockets } else { 0 };
    let slots = (totem::STORAGE..totem::STORAGE + sockets).chain(0..totem::STORAGE);
    bot.gems = slots.zip(values).map(|(slot, value)| Gem { slot, value, colour: luck::between(1, 5) }).collect();
    if burns {
        let length = (spec.minutes * 60) as f64;
        bot.ritual = Some(Ritual { length, started: Some(now() - luck::uniform(0.0, length)), ..Ritual::default() });
    }
}

/// Gives the bot a home where the traps already stand the way it can manage: an experienced owner places them more viciously.
pub fn move_in(bot: &mut Account) {
    let want = spec::builds(bot.script.as_ref().map_or(0.0, |script| script.skill)) + luck::uniform(spec::TASTE.0, spec::TASTE.1);
    let mut plans: Vec<_> = dungeon::plans().collect();
    plans.sort_by(|a, b| (a.2.difficulty - want).abs().total_cmp(&(b.2.difficulty - want).abs()));
    let (house, set, plan) = plans[luck::below(plans.len().min(spec::CHOICE))];
    home::settle_in(bot, dungeon::sets(house));
    home::take_set(bot, set);
    if *home::untouched(bot, set) != plan.dungeon {
        home::arrange(bot, &plan.dungeon, Some(plan.difficulty));
    }
}

/// A bot whose home is no longer in the list gets a new one.
pub fn renew_homes(world: &mut World) {
    let old: Vec<Id> = world.bots().filter(|bot| bot.home.is_empty() || dungeon::number(&bot.home).is_none()).map(|bot| bot.id.clone()).collect();
    for id in old {
        let bot = world.edit(&id).expect("there is a bot");
        move_in(bot);
        let level = bot.traps.values().map(|trap| trap.done).max().unwrap_or(0);
        let stand: Vec<i64> = bot.home.iter().flat_map(|home| &home.objects).map(|thing| i64::from(thing[0])).collect();
        workshop::get(bot, stand, level);
    }
}
