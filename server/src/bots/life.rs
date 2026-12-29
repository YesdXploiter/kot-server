//! A bot's day: when it comes into the game and what it does there.

mod castle_work;
mod chores;
mod people;
mod spending;

use super::{Deed, Script, fairs, raids, strength};
use crate::account::Account;
use crate::clock::{DAY, HOUR, now};
use crate::game::{league, race, raid, ritual, user};
use crate::luck;
use crate::rules::{bots as spec, race::Kind};
use crate::world::World;
use chores::*;
use people::*;
use spending::*;

pub use castle_work::*;

/// The bot's character. People have none, they never get here.
pub fn script(bot: &mut Account) -> &mut Script {
    bot.script.get_or_insert_default()
}

/// One thing to do. Returns in how many seconds the next one is.
pub fn step(world: &mut World, bot: &mut Account) -> f64 {
    if bot.is_closed() {
        return if bot.banned { HOUR } else { bot.frozen - now() + 1.0 };
    }
    if !script(bot).online {
        if let Some(wait) = come_in(world, bot) {
            return wait;
        }
    }
    settle(world, bot);
    if script(bot).todo.is_empty() {
        script(bot).online = false;
        bot.seen = now();
        return next_visit(bot) - now();
    }
    let spent = match script(bot).todo.remove(0) {
        Deed::Chores => do_chores(world, bot),
        Deed::Ritual => do_ritual(world, bot),
        Deed::Spend => do_spend(bot),
        Deed::Raid => raids::do_raid(world, bot),
        Deed::Lock => raids::do_lock(world, bot),
        Deed::Avenge => raids::do_avenge(world, bot),
        Deed::Solo => do_solo(bot),
        Deed::Style => do_style(bot),
        Deed::Friends => do_friends(world, bot),
        Deed::Guild => do_guild(world, bot),
        Deed::Edit => do_edit(bot),
        Deed::Maze => do_maze(bot),
        Deed::Fair => fairs::play(bot),
    };
    strength::play(script(bot), spent);
    spent
}

/// How persistent the thief is in the race, from 0 to 1: whoever robs a lot anyway also goes after the prize.
fn zeal(script: &Script) -> f64 {
    let (least, most) = spec::EASY_GOING;
    ((script.visits * script.raids - least) / (most - least)).clamp(0.0, 1.0)
}

/// Persistence while the race goal is still ahead. Without a race - nothing.
fn chase(bot: &Account) -> Option<f64> {
    let ahead = bot.runner.race.is_some() && bot.runner.rests == 0.0; // whoever got there is already resting
    bot.script.as_ref().filter(|_| ahead).map(zeal)
}

/// How many hours it has already been night for this bot. Below zero means day.
fn night(moment: f64, wakes: f64) -> f64 {
    (moment / HOUR - wakes).rem_euclid(24.0) - 16.0
}

/// Whether it can be invited to the race: it is in the game or will come soon, rather than asleep or gone.
pub fn is_around(bot: &Account) -> bool {
    bot.script.as_ref().is_some_and(|script| script.online || (night(now(), script.wakes) < 0.0 && script.next < now() + spec::RACE_SOON))
}

/// When the bot comes again. At night it sleeps, sometimes it disappears for a few days, and it tries to be in time for the end of the ritual.
fn next_visit(bot: &mut Account) -> f64 {
    let chase = chase(bot);
    let hurry = 1.0 + (spec::RACE_VISITS - 1.0) * chase.unwrap_or(0.0);
    let (visits, wakes) = (script(bot).visits * hurry, script(bot).wakes);
    let mut moment = now() + luck::wait(16.0 * HOUR / visits.max(0.1)).max(600.0);
    if let Some(left) = ritual::left(bot).filter(|left| ritual::runs(bot) && *left > 0.0 && luck::chance(0.5)) {
        moment = moment.min(now() + left + luck::uniform(60.0, 2400.0));
    }
    let roll = if chase.is_some() { 1.0 } else { luck::uniform(0.0, 1.0) };
    if roll < 0.0015 {
        moment += luck::uniform(10.0, 40.0) * DAY;
    } else if roll < 0.012 {
        moment += luck::uniform(1.0, 5.0) * DAY;
    }
    let night = night(moment, wakes);
    if night > 0.0 { moment + (8.0 - night) * HOUR + luck::uniform(0.0, 1.5 * HOUR) } else { moment }
}

/// Logging in. While the home is being robbed it is not let in, just like a person. `Some` - could not get in, try later.
fn come_in(world: &mut World, bot: &mut Account) -> Option<f64> {
    if let Some(siege) = &bot.siege {
        if siege.until > now() {
            return Some(siege.until - now() + luck::uniform(1.0, 20.0));
        }
        raid::finish_siege(world, bot, false);
    }
    if raid::at_the_door(world, &bot.id) {
        return Some(60.0); // someone is already at the lock: let them start
    }
    let script = script(bot).clone();
    if luck::chance(spec::RACES) {
        race::begin(world, bot);
    }
    let mut middle = vec![Deed::Raid; ((script.raids + luck::uniform(0.0, 1.0)) as usize).min(6)];
    middle.extend([Deed::Friends, Deed::Guild]);
    if let Some((zeal, (_, race))) = chase(bot).zip(race::current(world, bot)) {
        let deed = match race.goal.kind {
            Kind::Guild => Deed::Guild,
            Kind::Saved => Deed::Friends,
            _ => Deed::Raid,
        };
        middle.extend(vec![deed; 1 + (spec::RACE_DEEDS * zeal).round() as usize]);
    }
    for (deed, share) in [(Deed::Solo, script.solo), (Deed::Style, script.style), (Deed::Avenge, 0.6), (Deed::Fair, if bot.fair.ends > now() { spec::FAIRS } else { 0.0 }), (Deed::Edit, spec::REBUILDS * weakness(bot))] {
        if luck::chance(share) {
            middle.push(deed);
        }
    }
    luck::shuffle(&mut middle);
    let routine = [Deed::Chores, Deed::Ritual, Deed::Spend];
    let script = self::script(bot);
    strength::wake(script);
    script.todo = [&routine[..], &middle, &routine].concat();
    script.online = true;
    (bot.relogin, bot.edited, bot.seen) = (false, false, now());
    Some(luck::uniform(3.0, 15.0))
}

fn settle(world: &mut World, bot: &mut Account) {
    user::settle(world, bot);
    league::go_through(world, bot);
}
