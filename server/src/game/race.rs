//! Thieves Racing. One race is shared by all its participants, and each one's progress is learned from their own counters.

use super::{answer, bazaar};
use crate::account::{Account, Id, Runner, What};
use crate::bots::{self, life::is_around};
use crate::clock::now;
use crate::game::{guild, raid::closeness, theft};
use crate::luck;
use crate::msg;
use crate::proto::Msg;
use crate::rules::race::{Goal, Kind, LASTS, LATE, LEVEL, PRICE, PRIZES, RACERS, RESTS, prize};
use crate::world::{Race, World};

const START: i64 = 2; // and 1 is show
const PARCEL: i64 = 100;
const COMPOUND: u32 = 31; // parcel field with a compound reward
const PLACE: i64 = 33; // reward kind: place in the race
const SOON: i64 = 600_000; // not enough rivals: we promise to search for this many ms
const AGAIN: i64 = 30_000; // the client asks again after this many ms; without it, it asks nonstop

/// The race they are currently in.
pub fn current<'a>(world: &'a World, me: &Account) -> Option<(u64, &'a Race)> {
    let id = me.runner.race?;
    world.races.get(&id).filter(|race| race.racers.contains(&me.id)).map(|race| (id, race))
}

pub fn points(one: &Account, race: &Race) -> i64 {
    ((total(one, race.goal) - one.runner.from) * race.goal.tokens()).clamp(0, race.need)
}
fn total(one: &Account, goal: Goal) -> i64 {
    one.counts.get(&goal.counter()).copied().unwrap_or(0)
}

fn is_free(one: &Account) -> bool {
    one.level >= LEVEL && one.runner.race.is_none() && one.runner.rests <= now() && !one.is_closed()
}

/// Whether they can reach such a goal at all.
fn suits(world: &World, one: &Account, kind: Kind) -> bool {
    match kind {
        Kind::Guild => world.guild_of(&one.id).is_some_and(|(_, guild)| guild::takes(guild)),
        Kind::Saved => {
            let goal = Goal { kind, colour: 0 };
            theft::to_help(world, one).len() as i64 * goal.tokens() >= goal.need(one.level, one.rating())
        }
        _ => true,
    }
}

/// Credits this many tokens, accurate to one deed.
pub fn set_points(world: &World, me: &mut Account, points: i64) {
    if let Some(goal) = current(world, me).map(|(_, race)| race.goal) {
        me.runner.from = total(me, goal) - points / goal.tokens();
    }
}

/// Whoever met the goal gets the prize at once. A rested person gets a new race.
pub fn settle(world: &mut World, me: &mut Account) {
    let Some((id, race)) = current(world, me) else {
        me.runner.race = None;
        if !me.is_bot() {
            begin(world, me);
        }
        return;
    };
    let place = race.done.len();
    if race.done.contains(&me.id) || points(me, race) < race.need || place >= PRIZES {
        return;
    }
    let race = world.races.get_mut(&id).expect("there is a race");
    race.done.push(me.id.clone());
    if race.done.len() == PRIZES.min(race.racers.len()) {
        race.ends = now(); // no more prizes left
    }
    me.runner.rests = now() + RESTS;
    me.parcel(format!("race-{id}"), What::Race { race: place, prize: prize(place, me.level) });
}

/// Whoever reached the goal gets the prize at once, not when they log in or do something: their points are already visible to the others.
pub fn reward(world: &mut World) {
    let through = |id: &&Id, race: &Race| !race.done.contains(id) && world.accounts.get(*id).is_some_and(|one| points(one, race) >= race.need);
    let ready: Vec<Id> = world.races.values().filter(|race| race.done.len() < PRIZES).flat_map(|race| race.racers.iter().filter(|id| through(id, race))).cloned().collect();
    for id in ready {
        world.with(&id, settle);
    }
}

/// Starts a race with similar thieves or joins a person who has just started theirs.
pub fn begin(world: &mut World, me: &mut Account) -> bool {
    if !is_free(me) {
        return false;
    }
    // The account could have been restored from a backup while the race remembers it: nobody is in the list twice
    world.races.values_mut().for_each(|race| race.racers.retain(|racer| *racer != me.id));
    let is_bot = |id: &Id| world.accounts.get(id).is_some_and(Account::is_bot);
    let open = |race: &Race| race.started + LATE > now() && race.done.is_empty() && !race.racers.iter().all(is_bot) && (race.racers.len() < RACERS || race.racers.iter().any(is_bot));
    let found = world.races.iter().filter(|(_, race)| !me.is_bot() && open(race) && suits(world, me, race.goal.kind)).map(|(id, _)| *id).next();
    let Some(id) = found.or_else(|| gather(world, me)) else { return false };
    let race = &world.races[&id];
    if race.racers.len() >= RACERS {
        let last = race.racers.iter().filter_map(|id| world.accounts.get(id)).filter(|one| one.is_bot()).min_by_key(|bot| points(bot, race)).expect("there is a bot").id.clone();
        world.edit(&last).expect("there is a bot").runner.race = None;
        world.races.get_mut(&id).expect("there is a race").racers.retain(|racer| *racer != last);
    }
    let race = world.races.get_mut(&id).expect("there is a race");
    race.racers.push(me.id.clone());
    me.runner = Runner { race: Some(id), from: total(me, race.goal), rests: 0.0 };
    true
}

/// A new race with free bots, for now without the one who started it. Those playing now are invited first; the rest when nobody else is left.
fn gather(world: &mut World, me: &Account) -> Option<u64> {
    let mine = (me.rating(), me.level);
    let apart = |bot: &Account| closeness(bot.rating(), bot.level, mine) + luck::uniform(0.0, 1.5);
    let mut near: Vec<(bool, f64, &Account)> = world.bots().filter(|bot| is_free(bot)).map(|bot| (!is_around(bot), apart(bot), bot)).collect();
    near.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let rivals: Vec<&Account> = near.into_iter().take(RACERS - 1).map(|(.., bot)| bot).collect();
    if rivals.is_empty() {
        return None;
    }
    let middle = |sum: i64, own: i64| (sum + own) / (rivals.len() as i64 + 1);
    let special: Vec<Kind> = [Kind::Guild, Kind::Saved].into_iter().filter(|kind| suits(world, me, *kind) && rivals.iter().all(|bot| suits(world, bot, *kind))).collect();
    let goal = Goal::draw(&special);
    let need = goal.need(middle(rivals.iter().map(|bot| bot.level).sum(), me.level), middle(rivals.iter().map(|bot| bot.rating()).sum(), me.rating()));
    let racers: Vec<Id> = rivals.iter().map(|bot| bot.id.clone()).collect();
    // A time-based number: it must not repeat even when no races are left, or the client will think it has already seen the race
    let id = world.races.keys().last().map_or(0, |last| last + 1).max(now() as u64);
    for racer in &racers {
        let bot = world.edit(racer).expect("there is a bot");
        bot.runner = Runner { race: Some(id), from: total(bot, goal), rests: 0.0 };
        bots::call(world, racer);
    }
    world.races.insert(id, Race { goal, need, started: now(), ends: now() + LASTS, racers, done: vec![] });
    Some(id)
}

/// Removes finished races. Those who did not make it learn about it from a parcel without a prize.
pub fn close_due(world: &mut World) {
    let due: Vec<u64> = world.races.iter().filter(|(_, race)| race.ends <= now()).map(|(id, _)| *id).collect();
    for id in due {
        let race = world.races.remove(&id).expect("there is a race");
        for racer in &race.racers {
            let Some(one) = world.edit(racer).filter(|one| one.runner.race == Some(id)) else { continue };
            one.runner.race = None;
            if !race.done.contains(racer) {
                one.runner.rests = now() + RESTS;
                one.parcel(format!("race-{id}"), What::Race { race: PRIZES, prize: None });
            }
        }
    }
}

/// The next race at once, without the rest.
pub fn skip(world: &mut World, me: &mut Account) -> bool {
    if me.level < LEVEL || current(world, me).is_some() || me.runner.rests <= now() || !me.pay_orbs(PRICE) {
        return false;
    }
    me.runner.rests = 0.0;
    begin(world, me)
}

// --- requests --------------------------------------------------------------------------------------------------------
fn ms(until: f64) -> i64 {
    ((until - now()).max(0.0) * 1000.0) as i64
}

/// Gem colour as a list. Without it the client writes "red".
fn colours(race: &Race) -> Vec<i64> {
    if race.goal.colour > 0 { vec![race.goal.colour] } else { vec![] }
}

/// For the flag at home: 1 number, 2 show the flag, 3 how much is done, 4 how much is needed, 5 goal kind, 6 colour. When the done amount
/// grows,
/// the client shows it with a popup banner. About the past race there are also 7 number, 8 how much was done, 9 how it ended: a parcel replaces
/// them.
pub fn brief(world: &World, me: &Account) -> Option<Msg> {
    if me.level < LEVEL {
        return None;
    }
    Some(match current(world, me) {
        Some((id, race)) => msg! {
            1 => id.to_string(), 2 => true, 3 => points(me, race), 4 => race.need, 5 => race.goal.kind as i64, 6 => colours(race),
        },
        None => msg! { 2 => true },
    })
}

/// 1 participants {1 place from zero, 2 name, 3 done, 5 and 11 it is me, 6 prize, 7 level, 8 number, 9 costume, 10 goal met}, 2 how many ms are
/// left, 3 goal kind, 4 how much is needed, 5 in how many ms the next one is, 8 price for not waiting, 9 how many tokens for how many deeds,
/// 10 how many ms to search for rivals, 11 colours, 12 waiting can be skipped, 13 race number, 15 in how many ms to ask again.
fn message(world: &World, me: &Account) -> Msg {
    let Some((id, race)) = current(world, me) else {
        let rests = ms(me.runner.rests);
        return if rests > 0 { msg! { 5 => rests, 8 => msg! { 1 => 1, 2 => PRICE, 3 => 2 }, 12 => true, 15 => AGAIN } } else { msg! { 10 => SOON, 12 => false, 15 => AGAIN } };
    };
    let mut racers: Vec<&Account> = race.racers.iter().filter_map(|racer| if *racer == me.id { Some(me) } else { world.accounts.get(racer) }).collect();
    let finish = |one: &Account| race.done.iter().position(|id| *id == one.id).unwrap_or(PRIZES);
    racers.sort_by_key(|one| (finish(one), -points(one, race), one.id != me.id)); // with equal points they are ahead themselves: the start window shows the prize for their place
    let rows = racers.iter().enumerate().map(|(place, one)| {
        let mine = one.id == me.id;
        let prizes: Vec<Msg> = prize(place, me.level).iter().map(bazaar::reward).collect();
        msg! {
            1 => place, 2 => &one.name, 3 => points(one, race), 4 => 0, 5 => mine, 6 => prizes, 7 => one.level, 8 => &one.id, 9 => &one.costume, 10 => finish(one) < PRIZES, 11 => mine,
        }
    }).collect::<Vec<_>>();
    msg! { 1 => rows, 2 => ms(race.ends), 3 => race.goal.kind as i64, 4 => race.need, 9 => vec![msg! { 1 => 1, 2 => race.goal.tokens() }], 11 => colours(race), 12 => false, 13 => id.to_string(), 15 => AGAIN }
}

pub fn ask(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let started = ask.sub(149).int(1) == Some(START) && skip(world, me);
    msg! { answer::RACE => message(world, me), answer::FRESH => crate::proto::Maybe(started.then_some(true)) }
}

/// Parcel with the result: place from zero and prize. Without a place, the goal was not met.
pub fn parcel(place: usize, prize: Option<&crate::rules::bazaar::Ware>) -> Msg {
    let place = msg! { 1 => PLACE, 31 => place, 32 => 2, 33 => place < PRIZES };
    let inside: Vec<Msg> = [place].into_iter().chain(prize.map(bazaar::reward)).collect();
    msg! { 2 => PARCEL, COMPOUND => msg! { 1 => true, 2 => inside } }
}
