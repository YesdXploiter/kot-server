//! Player missions.

use super::user;
use crate::account::{Account, Missions};
use crate::msg;
use crate::proto::Msg;
use crate::rules::missions::{self as spec, Mission};
use crate::rules::{castle, rules};
use crate::world::World;

/// The total done of whatever a mission counts.
pub fn total(me: &Account, what: &str) -> i64 {
    let count = |name: &str| me.counts.get(name).copied().unwrap_or(0);
    match what {
        "rituals" => me.rituals,
        "third ritual" => (me.rituals - 2).max(0),
        "second stone" => (count("stones") - 1).max(0),
        "mined" => me.mined,
        "rating" => me.rating(),
        "level" => me.level,
        "door" => me.castle_level(castle::LOCK) + 1,
        "picks" => me.castle_level(castle::PICKS_MOST) + 1,
        "stars" => me.solo.values().map(|level| level.stars).sum(),
        other => count(other),
    }
}

/// How much has been done since the mission appeared in the list.
fn progress(me: &Account, missions: &Missions, one: &Mission) -> i64 {
    total(me, &one.count) - missions.from.get(&one.id).copied().unwrap_or(0)
}

fn goal(missions: &Missions, one: &Mission) -> i64 {
    let done = missions.done.get(&one.id).copied().unwrap_or(0) as usize;
    one.goals.get(done).or(one.goals.last()).copied().unwrap_or(0)
}

/// The next of the first missions. `None`: all are done, or it is too early for the next one.
fn first(me: &Account, missions: &Missions) -> Option<&'static str> {
    let next = rules().missions.first.iter().map(|one| one.id.as_str()).find(|id| !missions.done.contains_key(*id));
    next.filter(|id| *id != spec::AFTER_THRONE || !me.thrones.is_empty())
}

/// Puts a mission into a list row and remembers where to count from. A mission that gave up its place returns with its previous count.
fn put(me: &Account, missions: &mut Missions, place: usize, one: &Mission) {
    missions.open[place].clone_from(&one.id);
    if !one.is_total() {
        missions.from.entry(one.id.clone()).or_insert_with(|| total(me, &one.count));
    }
}

/// The next common mission. Levels the player reached earlier are skipped: a mission does not appear already completed.
fn next(me: &Account, missions: &mut Missions) -> Option<&'static Mission> {
    let later = &rules().missions.later;
    for step in 0..later.len() {
        let n = (missions.next + step) % later.len();
        let one = &later[n];
        let mut level = missions.done.get(&one.id).copied().unwrap_or(0) as usize;
        while one.is_total() && one.goals.get(level).is_some_and(|goal| total(me, &one.count) >= *goal) {
            level += 1;
        }
        if level < one.goals.len() && !missions.open.contains(&one.id) {
            if level > 0 {
                missions.done.insert(one.id.clone(), level as i64);
            }
            missions.next = (n + 1) % later.len();
            return Some(one);
        }
    }
    None
}

/// Fills empty rows. The others stay where they are: the client redraws the row where the mission changed.
pub fn open(me: &mut Account) {
    let Some(mut missions) = me.missions.take() else { return };
    let first = first(me, &missions).and_then(spec::mission);
    // The first missions go one at a time, and starting with the one after the throne they share the list with the common ones
    let alone = !missions.done.contains_key(spec::AFTER_THRONE) && first.is_some_and(|one| one.id != spec::AFTER_THRONE);
    let rows = if alone { 1 } else { spec::OPEN };
    missions.open.resize(rows.max(missions.open.len()), String::new());
    if let Some(one) = first.filter(|one| !missions.open.contains(&one.id)) {
        // No free row: a common mission gives up its own, unless a reward is still waiting on it
        let place = missions.open.iter().position(String::is_empty).or_else(|| missions.open.iter().rposition(|id| !missions.ready.contains(id)));
        if let Some(place) = place {
            put(me, &mut missions, place, one);
        }
    }
    while let Some(place) = missions.open.iter().position(String::is_empty).filter(|_| rows == spec::OPEN) {
        let Some(one) = next(me, &mut missions) else { break };
        put(me, &mut missions, place, one);
    }
    missions.open.retain(|id| !id.is_empty());
    me.missions = Some(missions);
}

/// Opens the first mission after the needed part of the tutorial and marks completed ones. The rating may drop later, but a mission stays
/// completed.
pub fn settle(me: &mut Account) {
    if !me.learned(spec::LESSON) {
        return;
    }
    me.missions.get_or_insert_default();
    open(me);
    let missions = me.missions.as_ref().expect("missions are open");
    let made = |id: &str| spec::mission(id).is_some_and(|one| progress(me, missions, one) >= goal(missions, one));
    let ready: Vec<String> = missions.open.iter().filter(|id| !missions.ready.contains(id) && made(id)).cloned().collect();
    me.missions.as_mut().expect("missions are open").ready.extend(ready);
}

/// The reward for a completed mission.
pub fn take(me: &mut Account, id: &str) {
    let Some(missions) = me.missions.as_mut().filter(|missions| missions.ready.iter().any(|ready| ready == id)) else { return };
    let level = missions.done.entry(id.into()).or_default();
    *level += 1;
    let reward = spec::mission(id).map(|one| one.reward(*level)).unwrap_or_default();
    missions.ready.retain(|ready| ready != id);
    missions.from.remove(id);
    missions.open.iter_mut().filter(|open| *open == id).for_each(String::clear);
    (me.orbs, me.tears) = (me.orbs + reward.orbs, me.tears + reward.tears);
    user::add_experience(me, reward.xp, 0);
    settle(me);
}

// --- requests --------------------------------------------------------------------------------------------------------
/// Open ones: 1 name, 2 level counting from one, 3 how much is done, 4 reward. Claimed ones: 1 name, 2 level.
pub fn list(me: &Account) -> (Vec<Msg>, Vec<Msg>) {
    let Some(missions) = &me.missions else { return (vec![], vec![]) };
    let open = missions.open.iter().filter_map(|id| {
        let one = spec::mission(id)?;
        let goal = goal(missions, one);
        let level = missions.done.get(id).copied().unwrap_or(0) + 1;
        let made = if missions.ready.contains(id) { goal } else { progress(me, missions, one).clamp(0, goal) };
        let reward = one.reward(level);
        Some(msg! { 1 => id, 2 => level, 3 => made, 4 => msg! { 2 => msg! { 2 => reward.orbs, 4 => reward.tears }, 9 => reward.xp } })
    });
    (open.collect(), missions.done.iter().map(|(id, level)| msg! { 1 => id, 2 => *level }).collect())
}

pub fn collect(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    take(me, ask.sub(45).text(1));
    user::fresh(world, me)
}
