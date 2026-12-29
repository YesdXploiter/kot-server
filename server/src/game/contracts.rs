//! Weekly contracts. What is done is seen from the account counters, the player claims the rewards themselves.

use super::{answer, bazaar, quests, user};
use crate::account::{Account, Contracts, Task};
use crate::clock::{self, now};
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::contracts::{self as spec, DAYS, FAME, LEVEL, MARKS};
use crate::rules::quests::morning;
use crate::world::World;

/// The end of the week is rounded to this many seconds.
const STEADY: f64 = 600.0;

pub fn opened(me: &Account) -> bool {
    me.level >= LEVEL
}

/// A new week starts with new tasks, and whatever was finished in the past one is claimed automatically. A day opens when it comes, and what
/// was not completed for a past day is lost.
pub fn settle(world: &World, me: &mut Account) {
    if !opened(me) {
        return;
    }
    let (week, today) = spec::date(now());
    if me.contracts.week != week {
        claim_all(me);
        let (level, rating, has_guild) = (me.level, me.rating(), world.guild_of(&me.id).is_some());
        let days = spec::draw(quests::opened(me), has_guild).into_iter()
            .map(|goals| goals.into_iter().enumerate().map(|(tier, kind)| Task { kind, need: kind.need(tier, level, rating), from: 0, taken: false, missed: false }).collect());
        me.contracts = Contracts { week, days: days.collect(), ..Contracts::default() };
    }
    for day in 0..me.contracts.open.min(today) {
        let late: Vec<bool> = me.contracts.days[day].iter().map(|task| me.done(task) < task.need).collect();
        me.contracts.days[day].iter_mut().zip(late).for_each(|(task, late)| task.missed = late);
    }
    while me.contracts.open <= today {
        let mut tasks = std::mem::take(&mut me.contracts.days[me.contracts.open]);
        tasks.iter_mut().for_each(|task| task.from = me.total(task.kind));
        me.contracts.days[me.contracts.open] = tasks;
        me.contracts.open += 1;
    }
}

/// A task of an open day.
pub fn task(me: &Account, day: usize, tier: usize) -> Option<&Task> {
    me.contracts.days[..me.contracts.open].get(day)?.get(tier)
}

/// How many of the week's tasks are already done.
pub fn ready(me: &Account) -> usize {
    me.contracts.days[..me.contracts.open].iter().flatten().filter(|task| me.done(task) >= task.need).count()
}

/// Reward for a completed task.
pub fn claim(me: &mut Account, day: usize, tier: usize) -> bool {
    let ready = task(me, day, tier).is_some_and(|task| !task.taken && me.done(task) >= task.need);
    if ready {
        me.contracts.days[day][tier].taken = true;
        me.contracts.fame += FAME[tier];
        bazaar::give(me, &spec::reward(day, tier, me.level));
    }
    ready
}

/// Milestone reward.
pub fn claim_mark(me: &mut Account, mark: usize) -> bool {
    let ready = MARKS.get(mark).is_some_and(|need| me.contracts.fame >= *need) && !me.contracts.marks.contains(&mark);
    if ready {
        me.contracts.marks.push(mark);
        bazaar::give(me, &spec::prize(mark, me.level));
    }
    ready
}

pub fn claim_all(me: &mut Account) {
    for day in 0..me.contracts.open {
        for tier in 0..FAME.len() {
            claim(me, day, tier);
        }
    }
    for mark in 0..MARKS.len() {
        claim_mark(me, mark);
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 week number, 2 days {1 number counting from one, 2 tasks, 3 whether all is claimed, 4 whether open}, 3 milestones {1 how many tokens, 2
/// whether claimed, 3 whether reached, 4 reward}, 4 tokens, 5 when the week ends, ms, 6 today.
/// Task: 1 number, 2 how much is done, 3 how much is needed, 4 tokens, 5 whether claimed, 6 whether done, 7 reward, 8 kind, 9 whether missed,
/// 10 name.
pub fn message(me: &Account) -> Maybe<Msg> {
    if !opened(me) || me.contracts.days.is_empty() {
        return Maybe(None);
    }
    let week = &me.contracts;
    let days = week.days.iter().enumerate().map(|(day, tasks)| {
        let open = day < week.open;
        let rows = tasks.iter().enumerate().map(|(tier, task)| {
            let have = if open { me.done(task) } else { 0 };
            let mut title: Vec<char> = task.kind.title().chars().collect();
            title[0] = title[0].to_uppercase().next().unwrap_or(title[0]);
            msg! {
                1 => format!("{day}-{tier}"), 2 => have, 3 => task.need, 4 => FAME[tier], 5 => task.taken, 6 => have >= task.need,
                7 => bazaar::reward(&spec::reward(day, tier, me.level)), 8 => spec::word(task.kind), 9 => task.missed, 10 => title.into_iter().collect::<String>(),
            }
        });
        msg! { 1 => day + 1, 2 => rows.collect::<Vec<_>>(), 3 => tasks.iter().all(|task| task.taken), 4 => open }
    });
    let marks = MARKS.iter().enumerate().map(|(mark, need)| {
        msg! { 1 => *need, 2 => week.marks.contains(&mark), 3 => week.fame >= *need, 4 => bazaar::reward(&spec::prize(mark, me.level)) }
    });
    // World time lags behind real time, and a bit more after every server stop. By the end of the week the game remembers that the button
    // has already been pressed, and after any shift points at it with an arrow again, so the end is rounded
    let ends = clock::real() + morning(now()) - now() + (DAYS - 1 - spec::date(now()).1) as f64 * clock::DAY;
    let ends = (ends / STEADY).ceil() * STEADY;
    Maybe(Some(msg! {
        1 => format!("contracts-{}", week.week), 2 => days.collect::<Vec<_>>(), 3 => marks.collect::<Vec<_>>(), 4 => week.fame,
        5 => (ends * 1000.0) as i64, 6 => week.open,
    }))
}

pub fn show(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    msg! { answer::CONTRACTS => message(me) }
}

/// Claim the reward for a task: 1 week, 2 day, 3 task number.
pub fn take(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let place = ask.sub(160).text(3).split_once('-').and_then(|(day, tier)| Some((day.parse().ok()?, tier.parse().ok()?)));
    if let Some((day, tier)) = place.filter(|_| is_current(me, ask.sub(160))) {
        claim(me, day, tier);
    }
    user::fresh(world, me)
}

/// Claim a milestone reward: 1 week, 2 its number.
pub fn take_mark(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    if let Some(mark) = ask.sub(161).int(2).and_then(|mark| usize::try_from(mark).ok()).filter(|_| is_current(me, ask.sub(161))) {
        claim_mark(me, mark);
    }
    user::fresh(world, me)
}

/// The window may have stayed open since last week.
fn is_current(me: &Account, order: &Msg) -> bool {
    order.text(1) == format!("contracts-{}", me.contracts.week)
}
