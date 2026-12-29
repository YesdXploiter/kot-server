//! Runs through people's homes: `sim` plays them in the background ahead of time, a little at a time and in reserve. Also the server
//! owner's orders to attack.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};
use sim::{Dungeon, Game, Potion, Thief};

use super::compose::{compose, endures};
use super::raids::{fancy, rehearse, siege};
use super::strength::strength;
use super::{life, plan};
use crate::account::{Account, Id, Order, Run, Siege, Wish};
use crate::clock::now;
use crate::game::raid::{besiege, closeness, guarded, look};
use crate::game::{home, throne, traps as workshop};
use crate::luck;
use crate::rules::{bots as spec, castle, dungeon, raid, totem, traps};
use crate::world::{Prepared, World};

const STEPS_PER_SECOND: f64 = 60.0;

/// How many seconds the run lasts.
pub fn run_time(run: &Run) -> f64 {
    run.ticks.iter().map(|ticks| *ticks as f64 / STEPS_PER_SECOND + luck::uniform(2.0, 8.0)).sum()
}

fn trap_levels(house: &Account) -> BTreeMap<i64, i64> {
    house.traps.iter().filter(|(_, trap)| trap.done > 0).map(|(kind, trap)| (*kind, trap.done)).collect()
}

/// Marks of a home: they show that the owner has changed it and the runs have to be played again.
fn key(house: &Account) -> String {
    let text = format!("{} {:?} {:?}", dungeon::pack(&home::current(house).0), trap_levels(house), workshop::running(house).map(|(kind, _)| kind).collect::<Vec<_>>());
    Sha256::digest(text)[..8].iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A person is attacked only while not in the game, after the tutorial, without a shield and if a run has already been played.
pub fn can_rob(world: &World, bot: &Account, person: &Account) -> bool {
    !person.peace && person.siege.is_none() && world.refusal(person, bot).is_none()
        && world.prepared.get(&person.id).is_some_and(|ready| ready.runs.contains_key(&bot.id) && ready.key == key(person))
}

// --- orders ----------------------------------------------------------------------------------------------------------
/// Why such a raid is beyond this thief.
fn too_hard(house: &Account, bot: &Account, wish: &Wish) -> Option<String> {
    let deaths = wish.deaths?;
    let levels = trap_levels(house);
    let harms: Vec<i64> = guarded(&look(house)).objects.iter().map(|thing| i64::from(thing[0])).filter(|kind| traps::is_trap(*kind))
        .map(|kind| traps::damage(kind, levels.get(&kind).copied().unwrap_or(0))).collect();
    let most = endures(throne::health(bot), &harms, wish.won == Some(true));
    if deaths > most {
        return Some(if harms.is_empty() { "There are no traps in this dungeon".into() } else { format!("{} survives no more than {most} deaths", bot.name) });
    }
    (deaths == 0 && wish.won == Some(false)).then(|| "A raid can't be failed without deaths".into())
}

/// Set a bot on a home. Without `thief` - any one of similar strength. A shield and a ban on raids do not stop an order. The bot comes
/// to a person as soon as they are not in the game, and to a bot right away.
pub fn order(world: &mut World, house: &mut Account, thief: Option<Id>, wish: Wish) -> Result<Id, String> {
    let mine = (house.rating(), house.level);
    let mut thieves: Vec<&Account> = world.bots().filter(|bot| thief.as_ref().map_or(!bot.is_closed() && bot.id != house.id, |id| *id == bot.id)).collect();
    thieves.sort_by(|a, b| closeness(a.rating(), a.level, mine).total_cmp(&closeness(b.rating(), b.level, mine)));
    thieves.truncate(20);
    let why = thieves.first().map(|bot| too_hard(house, bot, &wish)).ok_or("There are no bots")?;
    thieves.retain(|bot| too_hard(house, bot, &wish).is_none());
    let thief = luck::pick(&thieves).map(|bot| bot.id.clone()).ok_or_else(|| why.unwrap_or_default())?;
    if let Some(script) = &mut house.script {
        (script.online, script.door) = (false, None); // only those not in the game get robbed
        script.todo.clear();
        let run = rehearse(&world.accounts[&thief], house, &wish);
        let siege = send(world, &thief, house.castle_level(castle::LOCK), run, &wish);
        besiege(house, siege);
    } else {
        house.order = Some(Order { thief: thief.clone(), wish, round: 0, ready: None });
    }
    Ok(thief)
}

/// Sends a bot on a raid. The run is already played, while the loot and damage come at the end, so the raid can be interrupted.
fn send(world: &mut World, thief: &str, lock: i64, run: Run, wish: &Wish) -> Siege {
    let holes = castle::lock_holes(lock);
    let tries = wish.tries.map_or_else(|| luck::between(1, holes), |tries| tries.min(holes));
    let least = tries as f64 * 2.0 + run.ticks.iter().sum::<i64>() as f64 / STEPS_PER_SECOND;
    let busy = wish.seconds.map_or_else(|| tries as f64 * luck::uniform(2.0, 6.0) + run_time(&run), |seconds| seconds.max(least));
    let bot = world.edit(thief).expect("there is a bot");
    bot.shield = 0.0; // attacking removes one's own shield
    let siege = siege(bot, busy, tries * castle::pick_price(lock), Some(run), wish.gem);
    let script = life::script(bot);
    (script.online, script.door) = (true, None);
    script.todo.clear();
    plan(world, thief, now() + busy + luck::uniform(5.0, 20.0));
    siege
}

/// Starts the ordered raids.
pub fn obey(world: &mut World) {
    if world.closed_for().is_some() {
        return;
    }
    for id in world.people_ids() {
        let person = &world.accounts[&id];
        let Some(order) = person.order.clone() else { continue };
        if !world.accounts.contains_key(&order.thief) {
            world.edit(&id).expect("there is a player").order = None; // the bot quit the game before it got ready to go
            continue;
        }
        let Some((stage, run)) = order.ready.filter(|_| person.siege.is_none() && !person.is_closed() && !world.online(person)) else { continue };
        if stage != key(person) {
            world.edit(&id).and_then(|one| one.order.as_mut()).expect("there is an order").ready = None; // the home has changed: play it again
            continue;
        }
        let lock = person.castle_level(castle::LOCK);
        let siege = send(world, &order.thief, lock, run, &order.wish);
        let person = world.edit(&id).expect("there is a player");
        person.order = None;
        besiege(person, siege);
    }
}

// --- rehearsals ------------------------------------------------------------------------------------------------------
pub struct Rehearsal {
    person: Id,
    key: String,
    dungeon: Dungeon,
    levels: BTreeMap<i64, i64>,
    /// Thieves and what each of them drank.
    thieves: Vec<(Id, Thief, Vec<String>)>,
    /// All these thieves are one and the same, and this particular raid is needed.
    wish: Option<Wish>,
    /// No further tries will be made.
    last: bool,
}

pub struct Played {
    pub runs: Vec<(Id, Run)>,
    /// The raid turned out as ordered.
    pub fits: bool,
}

/// The thief's skill in a run: 0 - newcomer, 1 - master, but weak bots play worse than a newcomer. `shift` - how much more focused than usual.
pub fn hand(skill: f64, shift: f64) -> f64 {
    let skill = 1.5 * skill - 0.5;
    if shift > 0.0 { (skill + shift).min(skill.max(1.2)) } else { (skill + shift).max(skill.min(-1.0)) }
}

fn thief(bot: &Account, shift: f64, potions: Vec<String>) -> (Id, Thief, Vec<String>) {
    let skill = hand(strength(bot), shift);
    (bot.id.clone(), Thief { skill, health: throne::health(bot) as i32, seed: luck::below(1 << 30) as u64 }, potions)
}

/// Potions that change the run itself.
fn brews(potions: &[String]) -> Vec<Potion> {
    potions.iter().filter_map(|name| match name.as_str() {
        totem::DISARM_POTION => Some(Potion::Disarm),
        totem::GANG_POTION => Some(Potion::Gang),
        totem::SLOW_POTION => Some(Potion::Slow),
        totem::GHOST_POTION => Some(Potion::Ghost),
        _ => None,
    }).collect()
}

/// What to play next: first the ordered raid, then the reserve.
pub fn next_rehearsal(world: &mut World) -> Option<Rehearsal> {
    let task = |person: &Account, thieves, wish| Rehearsal {
        person: person.id.clone(), key: key(person), dungeon: guarded(&look(person)), levels: trap_levels(person), thieves, wish,
        last: person.order.as_ref().is_some_and(|order| order.round == spec::ORDER_ROUNDS),
    };
    for person in world.people() {
        let Some(order) = person.order.as_ref().filter(|order| order.ready.is_none()) else { continue };
        let Some(bot) = world.accounts.get(&order.thief) else { continue };
        // The wanted outcome is reached honestly: the same thief tries again, but each time more focused or more careless
        let (wish, step) = (&order.wish, 0.25 * order.round as f64);
        let shifts = match (wish.deaths, wish.won) {
            (Some(0), _) => vec![step; 3],
            (Some(_), Some(false)) | (None, Some(false)) => vec![-step; 3],
            (Some(_), _) => vec![step, step, -step, -step], // both to make it through and to die the required number of times
            (None, Some(true)) => vec![step; 3],
            (None, None) => vec![0.0],
        };
        let potions = wish.potions.clone().unwrap_or_else(|| fancy(bot));
        return Some(task(person, shifts.into_iter().map(|shift| thief(bot, shift, potions.clone())).collect(), Some(wish.clone())));
    }
    for id in world.people_ids() {
        let person = &world.accounts[&id];
        if !person.learned(raid::THEFT_LESSON) {
            continue;
        }
        let mut ready = world.prepared.get(&id).cloned().unwrap_or_default();
        if ready.key != key(person) {
            ready = Prepared { key: key(person), runs: BTreeMap::new() };
        }
        ready.runs.retain(|bot, _| world.accounts.contains_key(bot));
        let missing = spec::REHEARSED.saturating_sub(ready.runs.len()).min(spec::REHEARSED_AT_ONCE);
        let mine = (person.rating(), person.level);
        let mut near: Vec<(f64, &Account)> = world.bots().filter(|bot| !ready.runs.contains_key(&bot.id))
            .map(|bot| (closeness(bot.rating(), bot.level, mine) + luck::uniform(0.0, 2.0), bot)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let thieves: Vec<_> = near.iter().take(missing).map(|(_, bot)| thief(bot, 0.0, fancy(bot))).collect();
        let task = task(person, thieves, None);
        world.prepared.insert(id, ready);
        if !task.thieves.is_empty() {
            return Some(task);
        }
    }
    None
}

impl Rehearsal {
    #[cfg(test)]
    pub fn thieves(&self) -> impl Iterator<Item = Id> {
        self.thieves.iter().map(|(id, ..)| id.clone())
    }

    /// Long computation: without holding the world lock.
    pub fn play(&self) -> Played {
        let mut game = Game::scouted(&self.dungeon);
        let harm = |kind: i32| traps::damage(kind.into(), self.levels.get(&kind.into()).copied().unwrap_or(0));
        let mut runs: Vec<sim::Run> = self.thieves.iter().map(|(_, thief, potions)| game.play_with(thief, &brews(potions), |kind| harm(kind) as i32)).collect();
        if let Some((wish, (_, thief, _))) = self.wish.as_ref().zip(self.thieves.first()) {
            let mut made = compose(&runs, wish, thief.health.into(), harm);
            if let Some(deaths) = wish.deaths.filter(|_| made.is_none() && self.last) {
                // does not die here by itself
                let potions = brews(&self.thieves[0].2);
                let falls: Vec<sim::Run> = runs.iter().max_by_key(|run| run.won).into_iter()
                    .flat_map(|run| (0..deaths as u64).filter_map(|n| game.stumble(run, &potions, thief.seed + n))).collect();
                runs.extend(falls);
                made = compose(&runs, wish, thief.health.into(), harm);
            }
            if let Some(run) = made {
                return Played { runs: vec![self.record(0, run)], fits: true };
            }
        }
        Played { runs: runs.into_iter().enumerate().map(|(n, run)| self.record(n, run)).collect(), fits: self.wish.is_none() }
    }

    /// The run in the form the server stores it.
    fn record(&self, n: usize, run: sim::Run) -> (Id, Run) {
        let (id, _, potions) = &self.thieves[n];
        let slower = if brews(potions).contains(&Potion::Slow) { sim::SLOWER } else { 1.0 };
        (id.clone(), Run {
            won: run.won, health: run.health.into(), crystals: run.crystals as i64, potions: potions.clone(),
            ticks: run.ticks.into_iter().map(|ticks| (ticks as f64 * slower) as i64).collect(),
            ways: run.ways.into_iter().map(|way| way.into_iter().map(i64::from).collect()).collect(),
            deaths: run.deaths.into_iter().map(|[x, y, _]| (x.into(), y.into())).collect(),
            off: run.disarmed.into_iter().chain(run.dispelled).map(|object| object as i64).collect(),
        })
    }

    pub fn finish(self, world: &mut World, played: Played) {
        if self.wish.is_none() {
            if let Some(ready) = world.prepared.get_mut(&self.person).filter(|ready| ready.key == self.key) {
                ready.runs.extend(played.runs);
            }
            return;
        }
        let Some(order) = world.edit(&self.person).and_then(|one| one.order.as_mut()) else { return }; // the order was cancelled
        if self.wish.as_ref() != Some(&order.wish) || self.thieves.iter().any(|(id, ..)| *id != order.thief) {
            return; // or replaced
        }
        if !played.fits && order.round < spec::ORDER_ROUNDS {
            order.round += 1;
            return;
        }
        order.ready = played.runs.into_iter().next().map(|(_, run)| (self.key, run));
        if !played.fits {
            let text = format!("{}: the thief could not play the raid that way and will do it as it can", world.accounts[&self.person].name);
            world.tell(Some(&self.person), text);
        }
    }
}
