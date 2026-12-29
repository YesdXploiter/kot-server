//! Wheels, the race, the Pass, contracts and events.

use serde_json::Value;

use crate::account::{Account, Spinner, Stars};
use crate::clock::now;
use crate::control::commands::Answer;
use crate::control::grouped;
use crate::game::{contracts, events, guild, pass, race as races, rare, ritual as rituals, secret, stars as wheel, tournament};
use crate::rules::{blessings as blessing, contracts as orders, events::{BOOSTERS, Event}, guild::Bonus, pass as tickets, rare::Rare, secret as hidden, spinner::PRICES, stars::NEEDED};
use crate::world::World;
use super::*;

/// Star Master stars.
pub(super) fn stars(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let count = whole(value, "Stars", 0, NEEDED)?;
    me.stars = Stars::default();
    wheel::gain(me, count);
    Ok(format!("stars {count}"))
}

pub(super) fn suns(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.suns.common = whole(value, "Suns", 0, hidden::SUNS_MOST)?;
    Ok(format!("suns {}", grouped(me.suns.common)))
}

pub(super) fn strong_suns(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.suns.strong = whole(value, "Supersuns", 0, hidden::SUPER_MOST)?;
    Ok(format!("supersuns {}", grouped(me.suns.strong)))
}

/// How many failed attempts there were in the secret slot: each one secures a twentieth of the gem. The slot itself is opened along the way.
pub(super) fn secret_step(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    let step = whole(value, "Secret slot", 0, hidden::STEPS)?;
    if !secret::has_slot(me) || !rituals::runs(me) {
        return Err("The secret slot grows only during a 12-hour ritual".into());
    }
    me.suns.open |= step > 0;
    secret::grow(me, step, guild::percent(world, &me.id, Bonus::Ritual));
    Ok(format!("secret slot steps {step}"))
}

/// How many times each god has helped: the god's level depends on it.
pub(super) fn blessings(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let god = |id: &str| blessing::GODS.into_iter().map(|god| god as i64).find(|god| god.to_string() == id);
    for (id, got) in counts(value, "Blessings", 0, |id| god(id).map(|_| blessing::MOST))? {
        me.blessings.entry(god(&id).expect("the god is checked")).or_default().got = got;
    }
    Ok("blessings changed".into())
}

/// How many tries of the wheel of fortune were spent today.
pub(super) fn spins(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let spent = whole(value, "Wheel spins", 0, PRICES.len() as i64)?;
    me.spinner = Spinner { at: if spent > 0 { now() } else { 0.0 }, spent: spent as usize, paid: false };
    Ok(format!("wheel spins used {spent}"))
}

/// How much has been done in the current Thieves Racing.
pub(super) fn race(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    let need = races::current(world, me).map(|(_, race)| race.need).ok_or("Not in the race now")?;
    let points = whole(value, "Thieves Racing", 0, need)?;
    races::set_points(world, me, points);
    Ok(format!("race tokens {}", grouped(points)))
}

/// In how many minutes the next race can be joined.
pub(super) fn race_pause(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    let minutes = whole(value, "Rest before the race", 0, RACE_PAUSE_MOST)?;
    if races::current(world, me).is_some() {
        return Err("Already in the race".into());
    }
    me.runner.rests = now() + minutes as f64 * 60.0;
    Ok(format!("{minutes} min until the next race"))
}

/// Pass premium: 1 bought, 0 not.
pub(super) fn premium(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    has_pass(world, me)?;
    me.pass.premium = whole(value, "Premium Thief Pass", 0, 1)? == 1;
    Ok(if me.pass.premium { "has the premium Thief Pass" } else { "no premium Thief Pass" }.into())
}

/// How many Pass boost points were bought.
pub(super) fn boost(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    has_pass(world, me)?;
    pass::set_boost(me, whole(value, "Thief Pass boost", 0, tickets::BOOST_MOST)?);
    Ok(format!("Thief Pass boost points {}", me.pass.boost))
}

/// How much has been done in Pass missions, by their places counting from zero.
pub(super) fn missions(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    has_pass(world, me)?;
    let open = |me: &Account, id: &str| id.parse().ok().and_then(|tier: usize| me.pass.tasks.get(tier).filter(|task| !task.taken).cloned().map(|task| (tier, task)));
    for (id, count) in counts(value, "Thief Pass missions", 0, |id| open(me, id).map(|(_, task)| task.need))? {
        let (tier, task) = open(me, &id).expect("the mission is checked");
        me.pass.tasks[tier].from += me.done(&task) - count;
    }
    Ok("Thief Pass missions changed".into())
}

/// How much has been done in contracts, by their places: day and task counting from zero.
pub(super) fn contract_list(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    has_contracts(world, me)?;
    let place = |id: &str| id.split_once('-').and_then(|(day, tier)| Some((day.parse().ok()?, tier.parse().ok()?)));
    let open = |me: &Account, id: &str| place(id).and_then(|(day, tier)| contracts::task(me, day, tier).filter(|task| !task.taken && !task.missed).cloned().map(|task| (day, tier, task)));
    for (id, count) in counts(value, "Contracts", 0, |id| open(me, id).map(|(.., task)| task.need))? {
        let (day, tier, task) = open(me, &id).expect("the quest is checked");
        me.contracts.days[day][tier].from += me.done(&task) - count;
    }
    Ok("contracts changed".into())
}

/// Contract tokens this week. Milestone rewards already received are not taken back.
pub(super) fn fame(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    has_contracts(world, me)?;
    me.contracts.fame = whole(value, "Contract tokens", 0, orders::MOST)?;
    Ok(format!("contract tokens {}", me.contracts.fame))
}

fn has_contracts(world: &World, me: &mut Account) -> Result<(), String> {
    contracts::settle(world, me);
    if contracts::opened(me) { Ok(()) } else { Err(format!("Contracts open at level {}", orders::LEVEL)) }
}

/// Season stars. Rewards for new milestones arrive as a parcel, and those already received are not taken back.
pub(super) fn pass_stars(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    has_pass(world, me)?;
    me.pass.stars = whole(value, "Thief Pass stars", 0, tickets::MOST)?;
    pass::settle(world, me);
    Ok(format!("Thief Pass stars {}", grouped(me.pass.stars)))
}

/// Whether a big event the account takes part in is running.
fn on_fair(world: &World, me: &mut Account) -> Result<Event, String> {
    events::settle(world, me);
    me.fair.event.filter(|event| events::open(me, *event)).ok_or_else(|| "Not in a big event now".into())
}

/// What entry to a big event is paid with.
pub(super) fn tickets_left(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    let event = on_fair(world, me)?;
    me.fair.tickets = whole(value, event.spec().ticket, 0, THINGS_MOST)?;
    Ok(format!("{}: {}", event.spec().ticket.to_lowercase(), me.fair.tickets))
}

/// Championship points. The reward bar does not move from them.
pub(super) fn points(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    on_fair(world, me)?;
    me.fair.points = whole(value, "Event points", 0, POINTS_MOST)?;
    Ok(format!("event points {}", grouped(me.fair.points)))
}

/// How many steps of the event booster were bought.
pub(super) fn booster(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    on_fair(world, me)?;
    me.fair.boost = whole(value, "Event booster", 0, BOOSTERS.len() as i64)? as usize;
    Ok(format!("booster steps {}", me.fair.boost))
}

pub(super) fn sticks(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    rare::settle(world, me);
    if rare::running(me) != Some(Rare::Fever) {
        return Err("There is no Gold Fever now".into());
    }
    me.guest.fever.sticks = whole(value, "Wizard wands", 0, THINGS_MOST)?;
    Ok(format!("wizard wands {}", me.guest.fever.sticks))
}

/// Score in the weekend tournament.
pub(super) fn score(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    tournament::settle(world, me);
    if me.cup.ends <= now() {
        return Err("Not in a tournament now".into());
    }
    me.cup.score = whole(value, "Tournament score", 0, POINTS_MOST)?;
    Ok(format!("tournament score {}", grouped(me.cup.score)))
}

fn has_pass(world: &World, me: &mut Account) -> Result<(), String> {
    pass::settle(world, me);
    if pass::opened(me) { Ok(()) } else { Err("The Thief Pass opens after the costume lesson, and there is none between seasons".into()) }
}
