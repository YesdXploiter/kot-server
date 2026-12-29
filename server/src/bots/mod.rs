//! Bots: the same accounts as people have, only with a script at the wheel.
//!
//! Everything a person has, a bot has too: defence log, tutorial, key. A bot does almost everything through the same functions as the
//! game on the phone, so prices, durations and checks are shared. What is the bots' own is only the schedule, habits (`Script`) and how
//! their raids end. Time passes even while the server is off: on startup
//! the bots live through what they missed.

pub mod compose;
pub mod create;
pub mod fairs;
pub mod life;
pub mod orders;
pub mod raids;
pub mod strength;

use std::cmp::Ordering;
use std::collections::HashSet;

use serde::{Deserialize, Serialize};

pub use create::create;

use crate::account::{Account, Id, Stock};
use crate::clock::{self, now};
use crate::game::{self, events, guild, league, race, raid, tournament};
use crate::luck;
use crate::rules::bots as spec;
use crate::world::World;

/// The bot's character and affairs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Script {
    /// Skill from 0 to 1 while the bot is not tired, and the ceiling it will not grow above.
    pub skill: f64,
    pub peak: f64,
    /// How much the strength wanders from level to level.
    pub swing: f64,
    /// Stamina from 0 to 1.
    pub energy: Stock,
    /// How many times a day it comes in and at what hour it gets up.
    pub visits: f64,
    pub wakes: f64,
    /// Raids per visit.
    pub raids: f64,
    // How often it plays levels, builds, spends orbs, changes outfits, keeps the best gem safe
    pub solo: f64,
    pub builder: f64,
    pub spender: f64,
    pub style: f64,
    pub picky: f64,
    /// Buys shields.
    pub shields: bool,

    pub online: bool,
    pub next: f64,
    pub todo: Vec<Deed>,
    /// The person's home at whose door the bot is standing.
    pub door: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Deed {
    Chores,
    Ritual,
    Spend,
    Raid,
    Lock,
    Avenge,
    Solo,
    Style,
    Friends,
    Guild,
    Edit,
    Maze,
    Fair,
}

// --- time ------------------------------------------------------------------------------------------------------------
/// When to attend to the bot. The earliest one comes first in the queue.
pub struct Visit {
    pub at: f64,
    pub id: Id,
}
impl Ord for Visit {
    fn cmp(&self, other: &Visit) -> Ordering {
        other.at.total_cmp(&self.at).then_with(|| other.id.cmp(&self.id))
    }
}
impl PartialOrd for Visit {
    fn partial_cmp(&self, other: &Visit) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for Visit {
    fn eq(&self, other: &Visit) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Visit {}

pub fn plan(world: &mut World, id: &str, moment: f64) {
    if let Some(script) = world.edit(id).and_then(|bot| bot.script.as_mut()) {
        script.next = moment;
        world.visits.push(Visit { at: moment, id: id.into() });
    }
}

/// A race has started: whoever is not in the game will come soon.
pub fn call(world: &mut World, id: &str) {
    let script = world.accounts.get(id).and_then(|bot| bot.script.as_ref());
    if let Some(next) = script.filter(|script| !script.online).map(|script| script.next.min(now() + luck::wait(spec::RACE_CALL).max(1.0))) {
        plan(world, id, next);
    }
}

/// Takes the bot out of the game, as if a person had been disconnected. It will be back in `pause` seconds.
pub fn send_away(world: &mut World, bot: &mut Account, pause: f64) {
    let Some(script) = &mut bot.script else { return };
    (script.online, script.door) = (false, None);
    script.todo.clear();
    script.next = now() + pause;
    world.visits.push(Visit { at: script.next, id: bot.id.clone() });
}

/// Queues all bots: after startup.
pub fn plan_all(world: &mut World) {
    world.visits = world.accounts.values().filter_map(|one| Some(Visit { at: one.script.as_ref()?.next, id: one.id.clone() })).collect();
}

/// Puts back into the queue those whose task fell through.
pub fn plan_lost(world: &mut World, moment: f64) {
    let planned: HashSet<&Id> = world.visits.iter().map(|visit| &visit.id).collect();
    let lost: Vec<Id> = world.bots().map(|bot| &bot.id).filter(|id| !planned.contains(id)).cloned().collect();
    for id in lost {
        plan(world, &id, moment);
    }
}

/// One task of one bot. `false` - the world has lived up to `until`.
pub fn advance(world: &mut World, until: f64) -> bool {
    world.clock.get_or_insert(until);
    create::populate(world);
    let next = world.visits.peek().map_or(f64::INFINITY, |visit| visit.at);
    settle(world, next.min(until));
    if next > until {
        world.clock = Some(until);
        return false;
    }
    let visit = world.visits.pop().expect("the queue is not empty");
    let due = world.accounts.get(&visit.id).and_then(|bot| bot.script.as_ref()).is_some_and(|script| script.next == visit.at);
    if due { // otherwise the entry is stale: the task was rescheduled
        world.clock = world.clock.map(|clock| clock.max(visit.at));
        clock::at(visit.at, || {
            let wait = world.with(&visit.id, life::step).unwrap_or(1.0);
            plan(world, &visit.id, visit.at + wait.max(1.0));
        });
    }
    true
}

/// League seasons, guild battles, races and raids end on time, even if the owner is not in the game.
fn settle(world: &mut World, moment: f64) {
    let over: Vec<(f64, Id)> = world.accounts.values().filter_map(|one| Some((one, one.siege.as_ref()?)))
        .filter(|(one, siege)| siege.until <= moment && !one.is_closed())
        .map(|(one, siege)| (siege.until, one.id.clone())).collect();
    for (until, id) in over {
        clock::at(until, || world.with(&id, |world, me| raid::finish_siege(world, me, false)));
    }
    while let Some(ends) = world.tables.values().map(|table| table.ends).filter(|ends| *ends <= moment).min_by(f64::total_cmp) {
        clock::at(ends, || league::close_due(world));
    }
    while let Some(ends) = world.round.as_ref().map(|round| round.ends).filter(|ends| *ends <= moment) {
        clock::at(ends, || guild::close_due(world));
    }
    if let Some(ends) = world.cup.as_ref().filter(|cup| !cup.closed && cup.ends <= moment).map(|cup| cup.ends) {
        clock::at(ends, || tournament::turn(world));
    }
    if let Some(ends) = world.fair.as_ref().filter(|fair| !fair.closed && fair.ends <= moment).map(|fair| fair.ends) {
        clock::at(ends, || events::turn(world));
    }
    clock::at(moment, || game::calendar(world));
    race::reward(world);
    while let Some(ends) = world.races.values().map(|race| race.ends).filter(|ends| *ends <= moment).min_by(f64::total_cmp) {
        clock::at(ends, || race::close_due(world));
    }
}

/// How long since the last visit.
pub fn away(seen: f64) -> f64 {
    (now() - seen).max(0.0)
}
