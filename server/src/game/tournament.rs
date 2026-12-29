//! Weekend tournament. A thief joins it on their own, collects points in raids, and learns their place among the thieves of their group.

use super::user::{self, letter, short};
use super::{answer, guild};
use crate::account::{Account, Cup, Stone, What};
use crate::clock::now;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::bazaar::Ware;
use crate::rules::tournament::{Contest, GROUPS, Goal, LASTS, LEVEL, Prize, WEEK, contest_named, group, latest, levels, prizes};
use crate::world::{Slot, World};

const PARCEL: i64 = 23;
const SHOWN: usize = 6; // how many top places of each prize are shown in the table

/// Starts the tournament by the calendar and ends the past one.
pub fn turn(world: &mut World) {
    if let Some(cup) = world.cup.clone().filter(|cup| !cup.closed && cup.ends <= now()) {
        world.cup = Some(Slot { closed: true, ..cup.clone() });
        reward(world, &cup);
    }
    let (contest, starts) = latest(now());
    let fresh = world.cup.as_ref().is_none_or(|cup| cup.closed && cup.starts < starts);
    if fresh && !world.quiet.cup && now() < starts + LASTS {
        world.cup = Some(Slot { what: contest.id.into(), starts, ends: starts + LASTS, closed: false });
    }
}

/// An unscheduled tournament. A running one ends at once, with prizes.
pub fn start(world: &mut World, contest: &Contest, seconds: f64) {
    stop(world);
    world.cup = Some(Slot::now(contest.id, seconds));
}
pub fn stop(world: &mut World) {
    if let Some(cup) = world.cup.as_mut().filter(|cup| !cup.closed) {
        cup.ends = now();
        turn(world);
    }
}

fn reward(world: &mut World, cup: &Slot) {
    for group in 0..GROUPS {
        let places: Vec<(String, i64)> = table(world, None, cup, group).iter().map(|one| (one.id.clone(), one.cup.score)).collect();
        let prizes = prizes(group, places.len());
        for (n, (id, score)) in places.into_iter().enumerate() {
            let (Some(prize), Some(one)) = (prizes.iter().find(|prize| n < prize.last).map(|prize| prize.ware.clone()), world.edit(&id)) else { continue };
            one.parcel(format!("cup-{}", cup.starts as i64), What::Cup { cup: cup.what.clone(), place: n + 1, score, prize });
        }
    }
}

/// The group's thieves from first place to last.
pub fn table<'a>(world: &'a World, me: Option<&'a Account>, cup: &Slot, group: usize) -> Vec<&'a Account> {
    world.ranked(me, |one| (one.cup.starts == cup.starts && one.cup.group == group).then_some(one.cup.score))
}

/// Joins a tournament that is already running.
pub fn settle(world: &World, me: &mut Account) {
    let Some(cup) = world.cup.as_ref().filter(|_| me.level >= LEVEL) else { return };
    if me.cup.starts != cup.starts && !cup.closed {
        me.cup = Cup { starts: cup.starts, contest: cup.what.clone(), group: group(me.level), ..Cup::default() };
    }
    if me.cup.starts == cup.starts {
        me.cup.ends = cup.ends; // the server owner may have ended it earlier
    }
}

fn goal(me: &Account) -> Option<Goal> {
    (me.cup.ends > now()).then(|| contest_named(&me.cup.contest).map(|contest| contest.goal))?
}

/// Another's dungeon passed or not (`stars` is zero).
pub fn raided(me: &mut Account, gold: i64, stars: i64, flawless: bool) {
    let Some(goal) = goal(me) else { return };
    let cup = &mut me.cup;
    if goal == Goal::Streak && !std::mem::take(&mut cup.lucky) {
        cup.streak = 0; // left the past dungeon without a gem
    }
    cup.score += match goal {
        Goal::Gold => gold,
        Goal::Raids => i64::from(stars > 0),
        Goal::Stars => stars,
        Goal::Flawless => i64::from(flawless),
        _ => 0,
    };
    if goal == Goal::ThreeStars {
        cup.streak = if stars == 3 { cup.streak + 1 } else { 0 };
        cup.score = cup.score.max(cup.streak);
    }
}

pub fn robbed(me: &mut Account, stone: &Stone) {
    let cup = goal(me).map(|goal| (goal, &mut me.cup));
    match cup {
        Some((Goal::Stones, cup)) => cup.score += 1,
        Some((Goal::Colour(colour), cup)) if colour == stone.colour => cup.score += 1,
        Some((Goal::Streak, cup)) => {
            (cup.streak, cup.lucky) = (cup.streak + 1, true);
            cup.score = cup.score.max(cup.streak);
        }
        _ => {}
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// For the home flag. Current: 65 task, 66 how much is done, 67 place, 68 and 101 colour and value of the gem on the flag. After the end 65 and
/// 66 remain: the "Previous challenge" button comes from them. Next: 71 task, 69 how long until it, 70 when it starts, ms.
pub fn about(world: &World, me: &Account) -> Msg {
    let mut out = Msg::default();
    if let Some(cup) = &world.cup {
        out = msg! { 65 => &cup.what, 66 => user::timer(now() - cup.starts, cup.ends - cup.starts, 3600.0) };
    }
    if let Some(cup) = world.cup.as_ref().filter(|cup| cup.ends > now()) {
        let table = table(world, Some(me), cup, me.cup.group);
        out.set(67, Maybe(table.iter().position(|one| one.id == me.id).map(|place| place + 1)));
        if let Some(Ware::Gem { value, colour }) = prizes(group(me.level), table.len()).first().map(|prize| &prize.ware) {
            out = out.with(68, *colour).with(101, *value);
        }
    }
    let (contest, starts) = latest(now() + WEEK);
    out.with(69, user::timer(now() - starts + WEEK, WEEK, 3600.0)).with(70, (starts * 1000.0) as i64).with(71, contest.id)
}

/// The running tournament or the last finished one: 2 top places, 3 own place, 4 prizes, 6 and 7 the group's levels.
pub fn show(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let Some(cup) = world.cup.as_ref() else { return msg! { answer::TOURNAMENT => Msg::default() } };
    let (group, mine) = if me.cup.starts == cup.starts { (me.cup.group, true) } else { (group(me.level), false) };
    let table = table(world, Some(me), cup, group);
    let prizes = prizes(group, table.len());
    let row = |n: usize| msg! { 1 => short(table[n]), 2 => Maybe(guild::banner_of(world, &table[n].id)), 4 => n + 1, 5 => table[n].cup.score };
    let best: Vec<Msg> = prizes.iter().flat_map(|prize| (prize.first - 1..prize.last).take(SHOWN)).filter(|n| *n < table.len()).map(row).collect();
    let own = table.iter().position(|one| mine && one.id == me.id).map(row);
    let rewards: Vec<Msg> = prizes.iter().map(|Prize { title, about, first, last, ware }| msg! {
        1 => *first, 2 => *last, 3 => letter(std::slice::from_ref(ware)).0, 4 => *title, 5 => *about }).collect();
    let (least, most) = levels(group);
    msg! { answer::TOURNAMENT => msg! { 2 => best, 3 => Maybe(own), 4 => rewards, 6 => least.max(LEVEL), 7 => most } }
}

/// A parcel with the result.
pub fn parcel(cup: &str, place: usize, score: i64, prize: &Ware) -> Msg {
    msg! { 2 => PARCEL, 3 => vec![letter(std::slice::from_ref(prize)).0], 22 => msg! { 1 => cup, 2 => place, 3 => score } }
}
