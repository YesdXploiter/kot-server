//! Guild Craze. Tasks, stars and the boost are shared, and milestone rewards go to everyone who was in the guild when it passed them.

use super::{ms, running};
use crate::account::{Account, What};
use crate::clock::{self, now};
use crate::game::{answer, bazaar, user};
use crate::guild::{Craze, Guild, Job};
use crate::luck;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::bazaar::Ware;
use crate::rules::pass::{BOOST_MOST, BOOST_TOP, BOOSTS, boost, number};
use crate::rules::quests::{day, morning};
use crate::rules::rare::Rare;
use crate::rules::rare::craze::{BOOST_POINTS, BOOST_PRICE, EACH, MARKS, PASS, PASS_STARS, STARS, draw, hurry, mark, prizes};
use crate::world::World;

// A task in the window
const RUNS: i64 = 1;
const DONE: i64 = 2;
const TAKEN: i64 = 3;
const FOR_ORBS: i64 = 2; // price kind, and 1 is for money
const REFRESH: f64 = 60.0; // how often an open window asks for fresh data

/// Starts the event in every guild and changes the tasks every morning. What is done but not collected is credited automatically.
pub fn turn(world: &mut World) {
    let Some(slot) = world.rare.clone().filter(|slot| slot.what == Rare::Craze.id()) else { return };
    for guild in world.guilds.values_mut() {
        if guild.craze.starts != slot.starts && !slot.closed {
            guild.craze = Craze { starts: slot.starts, ..Craze::default() };
        }
        let craze = &mut guild.craze;
        if craze.starts != slot.starts || craze.day == day(now()) && !slot.closed {
            continue;
        }
        let worth: i64 = craze.tasks.iter().filter(|job| !job.taken && job.done >= job.need).map(|job| STARS[job.size] * (100 + boost(craze.boost)) / 100).sum();
        add(craze, worth);
        craze.tasks = if slot.closed { vec![] } else { draw().into_iter().map(|(kind, need, size)| Job { kind, need, size, done: 0, taken: false }).collect() };
        craze.day = day(now());
    }
}

/// Guild stars. Each milestone remembers when it was passed.
fn add(craze: &mut Craze, stars: i64) {
    craze.stars += stars;
    while (craze.passed.len() as i64) < MARKS && mark(craze.passed.len() as i64 + 1) <= craze.stars {
        craze.passed.push(now());
    }
}

/// The thief's guild, if the Craze has started for it too.
fn mine<'a>(world: &'a mut World, me: &Account) -> Option<&'a mut Guild> {
    let name = world.guild_of(&me.id)?.0.clone();
    world.guilds.get_mut(&name).filter(|guild| guild.craze.starts == me.guest.starts)
}
fn craze_of<'a>(world: &'a World, me: &Account) -> Option<&'a Craze> {
    world.guild_of(&me.id).map(|(_, guild)| &guild.craze).filter(|craze| craze.starts == me.guest.starts)
}

/// The thief's contribution since last time goes into the shared tasks: how much they did is seen from their counters.
pub fn settle(world: &mut World, me: &mut Account) {
    let Some(name) = world.guild_of(&me.id).map(|(name, _)| name.clone()) else { return me.guest.share.guild.clear() };
    let Some(guild) = mine(world, me) else { return };
    if guild.craze.boost >= BOOST_MOST && guild.craze.boost_until <= now() {
        guild.craze.boost = BOOSTS[BOOSTS.len() - 2].0;
    }
    let totals: Vec<i64> = guild.craze.tasks.iter().map(|job| me.total(job.kind)).collect();
    if me.guest.share.guild == name && me.guest.share.day == guild.craze.day {
        for (job, (total, seen)) in guild.craze.tasks.iter_mut().zip(totals.iter().zip(&me.guest.share.seen)) {
            job.done = (job.done + (total - seen).max(0)).min(job.need);
        }
    }
    (me.guest.share.guild, me.guest.share.day, me.guest.share.seen) = (name, guild.craze.day, totals);
    let since = guild.member(&me.id).map_or(0.0, |member| member.since);
    let passed = guild.craze.passed.clone();
    award(me, &passed, since);
}

/// Rewards for new milestones. For those the guild passed without them, the thief gets nothing.
fn award(me: &mut Account, passed: &[f64], since: f64) {
    for paid in [false, true] {
        let share = &mut me.guest.share;
        let given = if paid { &mut share.paid_given } else { &mut share.given };
        if *given >= passed.len() || paid && !share.pass {
            continue;
        }
        let wares: Vec<Ware> = (*given..passed.len()).filter(|n| passed[*n] >= since).flat_map(|n| prizes(n as i64 + 1, paid)).collect();
        *given = passed.len();
        if !wares.is_empty() {
            me.parcel(format!("craze-{}-{}-{paid}", me.guest.starts as i64, passed.len()), What::Craze { craze: wares });
        }
    }
}

/// Star bonus for tasks collected by this thief, percent.
fn bonus(craze: &Craze, me: &Account) -> i64 {
    boost(craze.boost) + if me.guest.share.pass { PASS_STARS } else { 0 }
}

/// Stars for a completed task.
pub fn claim(world: &mut World, me: &mut Account, place: usize) -> bool {
    if running(me) != Some(Rare::Craze) {
        return false;
    }
    let Some(craze) = mine(world, me).map(|guild| &mut guild.craze) else { return false };
    let more = bonus(craze, me);
    let Some(job) = craze.tasks.get_mut(place).filter(|job| !job.taken && job.done >= job.need) else { return false };
    job.taken = true;
    let stars = STARS[job.size] * (100 + more) / 100;
    add(craze, stars);
    me.guest.share.stars += stars;
    me.guest.share.missions += 1;
    settle(world, me);
    true
}

fn price(job: &Job) -> Option<i64> {
    let left = job.need - job.done;
    (!job.taken && left > 0).then(|| hurry(job.size, left, job.need))
}

/// Finish a task for orbs.
pub fn finish(world: &mut World, me: &mut Account, place: usize) -> bool {
    let Some(guild) = mine(world, me).filter(|_| running(me) == Some(Rare::Craze)) else { return false };
    let Some(job) = guild.craze.tasks.get_mut(place) else { return false };
    let paid = price(job).is_some_and(|price| me.pay_orbs(price));
    if paid {
        job.done = job.need;
    }
    paid
}

/// Guild boost for orbs.
pub fn lift(world: &mut World, me: &mut Account) -> bool {
    let Some(guild) = mine(world, me).filter(|guild| running(me) == Some(Rare::Craze) && guild.craze.boost < BOOST_MOST) else { return false };
    let paid = me.pay_orbs(BOOST_PRICE);
    if paid {
        guild.craze.boost = (guild.craze.boost + BOOST_POINTS).min(BOOST_MOST);
        guild.craze.boost_until = now() + BOOST_TOP;
        me.guest.share.boosts += BOOST_POINTS;
    }
    paid
}

/// Personal Pass: rewards for passed milestones come at once.
pub fn buy(world: &mut World, me: &mut Account) -> bool {
    let bought = running(me) == Some(Rare::Craze) && !me.guest.share.pass && me.pay_orbs(PASS);
    if bought {
        me.guest.share.pass = true;
        settle(world, me);
    }
    bought
}

// --- requests --------------------------------------------------------------------------------------------------------
fn orbs(price: i64) -> Msg {
    msg! { 1 => 1, 2 => price, 3 => 2 }
}

/// 2 Pass price {1 kind, 4 how much}, 3 how often to refresh an open window, ms, 4 star bonus from the Pass.
pub fn config(when: Msg) -> Msg {
    msg! { 1 => when, 2 => msg! { 1 => FOR_ORBS, 2 => "", 3 => "", 4 => PASS }, 3 => ms(REFRESH), 4 => PASS_STARS as f64 / 100.0 }
}

/// Reward track: 1 stars, 4 milestones {1 at how many stars, 2 rewards, 3 received}.
fn bar(craze: Option<&Craze>, me: &Account, paid: bool) -> Msg {
    let given = if paid { me.guest.share.paid_given } else { me.guest.share.given } as i64;
    let marks = (1..=MARKS).map(|n| msg! { 1 => mark(n), 2 => prizes(n, paid).iter().map(bazaar::reward).collect::<Vec<_>>(), 3 => n <= given });
    msg! { 1 => craze.map_or(0, |craze| craze.stars), 2 => mark(MARKS), 3 => false, 4 => marks.collect::<Vec<_>>() }
}

/// 1 the track for everyone, 2 how many tasks can be collected, 3 the Pass track. Needed without a guild too: by this record the client invites
/// to join one.
pub fn profile(world: &World, me: &Account) -> Msg {
    let craze = craze_of(world, me);
    let ready = craze.map_or(0, |craze| craze.tasks.iter().filter(|job| !job.taken && job.done >= job.need).count());
    msg! { 1 => bar(craze, me, false), 2 => ready, 3 => bar(craze, me, true) }
}

/// Members by stars: each has their own place in the event.
fn table<'a>(world: &'a World, me: &'a Account) -> Vec<(i64, &'a Account)> {
    let Some((name, guild)) = world.guild_of(&me.id) else { return vec![] };
    let stars = |one: &Account| if one.guest.starts == me.guest.starts && one.guest.share.guild == *name { one.guest.share.stars } else { 0 };
    let mut all: Vec<_> = guild.members.iter().filter_map(|member| if member.id == me.id { Some(me) } else { world.accounts.get(&member.id) }).map(|one| (stars(one), one)).collect();
    all.sort_by(|(one, a), (two, b)| two.cmp(one).then_with(|| a.id.cmp(&b.id)));
    all
}

/// 1 tasks {1 number, 2 kind, 3 size, 4 how much is needed, 5 how much is left, 6 stars, 9 state, 10 price to finish}, 2 when new ones come,
/// ms,
/// 4 and 6 tracks, 5 is the Pass bought, 7 how many stars the player has already seen, 8 boost, as in the Thief Pass, 9 place among one's own,
/// 10 guild boost, 11 parcels: the client picks them up itself.
fn message(world: &World, me: &mut Account) -> Msg {
    let empty = Craze::default();
    let craze = craze_of(world, me).filter(|_| running(me) == Some(Rare::Craze));
    let known = craze.unwrap_or(&empty);
    let mut tasks: Vec<(i64, Msg)> = known.tasks.iter().enumerate().map(|(place, job)| {
        let state = if job.taken { TAKEN } else if job.done >= job.need { DONE } else { RUNS };
        (state, msg! { 1 => place.to_string(), 2 => number(job.kind), 3 => job.size + 1, 4 => job.need, 5 => job.need - job.done, 6 => STARS[job.size] * (100 + bonus(known, me)) / 100, 9 => state, 10 => orbs(price(job).unwrap_or(0)) })
    }).collect();
    tasks.sort_by_key(|(state, _)| [1, 0, 2][*state as usize - 1]); // ready ones first, collected ones last
    let steps = BOOSTS.iter().enumerate().map(|(n, (points, percent))| {
        msg! { 1 => n.checked_sub(1).map_or(0, |last| BOOSTS[last].0), 2 => *points, 3 => *percent as f64 / 100.0, 4 => known.boost >= *points }
    });
    let lift = msg! { 1 => known.boost, 2 => ms(known.boost_until - now()), 3 => BOOST_POINTS, 4 => orbs(BOOST_PRICE), 5 => false, 6 => 2, 7 => steps.collect::<Vec<_>>(), 8 => known.boost < BOOST_MOST };
    let place = table(world, me).iter().position(|(_, one)| one.id == me.id).map_or(1, |n| n + 1);
    let parcels: Vec<Msg> = me.parcels.iter().filter(|note| matches!(note.what, What::Craze { .. })).map(user::parcel).collect();
    let out = msg! {
        1 => tasks.into_iter().map(|(_, task)| task).collect::<Vec<_>>(), 2 => ((clock::real() + morning(now()) - now()) * 1000.0) as i64, 3 => false, 4 => bar(craze, me, false),
        5 => me.guest.share.pass, 6 => bar(craze, me, true), 7 => me.guest.share.shown.min(known.stars), 8 => lift, 9 => place, 10 => boost(known.boost) as f64 / 100.0, 11 => parcels,
    };
    me.guest.share.shown = known.stars;
    out
}

/// Field 141: 1 what to do, 2 task number. The client deducts the orbs itself.
pub fn act(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(141);
    let place = order.text(2).parse().unwrap_or(usize::MAX);
    match order.int(1) {
        Some(2) => drop(lift(world, me)),
        Some(3) => drop(buy(world, me)),
        Some(4) => drop(claim(world, me, place)),
        Some(5) => drop(finish(world, me, place)),
        _ => {}
    }
    msg! { answer::CRAZE => message(world, me) }
}

/// Member table: 1 rows {1 place, 2 has the Pass, 3 name, 4 stars, 5 tasks, 6 boost points}, 2 own row, exactly as in the table.
pub fn members(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let rows: Vec<(bool, Msg)> = table(world, me).into_iter().enumerate().map(|(n, (stars, one))| {
        let (share, counts) = (&one.guest.share, stars > 0 || one.id == me.id);
        (one.id == me.id, msg! { 1 => n + 1, 2 => counts && share.pass, 3 => &one.name, 4 => stars, 5 => if counts { share.missions } else { 0 }, 6 => if counts { share.boosts } else { 0 } })
    }).collect();
    let own = rows.iter().find(|(own, _)| *own).map(|(_, row)| row.clone());
    msg! { answer::CRAZE_MEMBERS => msg! { 1 => rows.into_iter().map(|(_, row)| row).collect::<Vec<_>>(), 2 => Maybe(own) } }
}

/// What a bot does when it looks into the guild: collects what is ready, and a generous one takes the Pass or the boost.
pub fn play(world: &mut World, bot: &mut Account, spender: f64) {
    for place in 0..STARS.len() * EACH {
        if luck::chance(0.6) {
            claim(world, bot, place);
        }
    }
    if bot.orbs > 2 * PASS && luck::chance(spender * 0.05) {
        buy(world, bot);
    }
    if bot.orbs > 4 * BOOST_PRICE && luck::chance(spender * 0.05) {
        lift(world, bot);
    }
}
