//! Places traps anew: on the server owner's order from the panel, and for bots on its own, if their layout resembles someone else's or a
//! ready-made one from the table.

use std::time::{Duration, Instant};

use sim::{Brief, Designer, Dungeon, Graded};

use crate::account::{Account, Id, What};
use crate::clock::now;
use crate::control::commands::raiding;
use crate::game::{home, traps};
use crate::rules::dungeon;
use crate::world::World;

/// This many seconds are spent searching.
pub const PATIENCE: u64 = 60;
/// This difficulty is sought if the current one is unknown.
const USUAL: f64 = 4.0;
/// How many difficulties there are to choose from and at what step they go.
const STEP: f64 = 0.5;

/// An order from the panel.
pub struct Design {
    pub brief: Brief,
    pub began: f64,
    pub done: bool,
    pub found: Option<Found>,
    /// What has already been found: the next variant must not repeat it.
    seen: Vec<Graded>,
}

impl Design {
    fn new(brief: Brief, seen: Vec<Graded>) -> Design {
        Design { brief, began: now(), done: false, found: None, seen }
    }
}

pub struct Found {
    pub plan: Graded,
    /// What share of newcomers, ordinary thieves and masters gets through on the first attempt.
    pub odds: [f64; sim::SKILLS.len()],
}

/// Difficulty and what share of ordinary thieves gets through such a dungeon on the first attempt.
pub fn levels() -> impl Iterator<Item = (f64, f64)> {
    let count = ((sim::POSSIBLE.end() - sim::POSSIBLE.start()) / STEP) as i32;
    (0..=count).map(|n| sim::POSSIBLE.start() + STEP * f64::from(n)).map(|difficulty| (difficulty, sim::chance(difficulty)))
}

/// The player's dungeon as thieves see it, with the owner's route.
pub fn place(me: &Account) -> Dungeon {
    let (home, way) = home::plan(me, me.trap_set);
    Dungeon { way: way.into_iter().map(|pause| pause as i32).collect(), ..dungeon::parse(&home) }
}

/// Which traps can be placed in this room next to those already chosen.
pub fn fits(place: &Dungeon, chosen: &[i32]) -> Vec<i32> {
    sim::SHARES.into_iter().map(|(kind, _)| kind).filter(|kind| sim::goes_with(place, chosen, *kind)).collect()
}

pub fn order(world: &mut World, me: &Account, brief: Brief) -> Result<(), String> {
    let place = place(me);
    if brief.kinds.iter().enumerate().any(|(n, kind)| !fits(&place, &brief.kinds[..n]).contains(kind)) {
        return Err("Such traps can't stand together in this dungeon".into());
    }
    let seen = world.designs.remove(&me.id).map_or(vec![], |old| old.seen.into_iter().chain(old.found.map(|found| found.plan)).collect());
    world.designs.insert(me.id.clone(), Design::new(brief, seen));
    Ok(())
}

/// Puts what was found into the home. The player learns of it from a letter.
pub fn apply(world: &mut World, me: &mut Account) -> Result<f64, String> {
    let design = world.designs.remove(&me.id).filter(|design| design.done).ok_or("Find a layout first")?;
    let plan = design.found.ok_or("No suitable layout was found")?.plan;
    if plan.dungeon.room != place(me).room {
        return Err("The dungeon is different now: search again".into());
    }
    if traps::running(me).next().is_some() {
        return Err("Wait until the trap upgrade ends".into());
    }
    put(me, &plan);
    notify(me);
    Ok(plan.difficulty)
}

/// The game has no words of its own for a dungeon reset, so the window is its letter.
pub fn notify(me: &mut Account) {
    let letter = "Your dungeon was reset: the traps stand in a new way.".into();
    me.parcel(format!("reset-{}", now() as i64), What::Letter { title: "Attention".into(), letter, gold: 0, orbs: 0 });
}

fn put(me: &mut Account, plan: &Graded) {
    let kinds: Vec<i64> = plan.dungeon.traps().map(|n| i64::from(plan.dungeon.objects[n][0])).collect();
    let level = if me.is_bot() { me.traps.values().map(|trap| trap.done).max().unwrap_or(0) } else { 0 };
    home::arrange(me, &plan.dungeon, Some(plan.difficulty));
    traps::get(me, kinds, level);
}

/// Whether at least two identical traps stand in identical rooms.
fn alike(one: &Dungeon, other: &Dungeon) -> bool {
    one.room == other.room && one.traps().filter(|n| other.objects.contains(&one.objects[*n])).count() > 1
}

/// One job. It takes long to compute, so it runs without the world lock.
pub struct Work {
    whom: Id,
    brief: Brief,
    place: Dungeon,
    /// Layouts in the same kind of room: their traps must not be repeated.
    known: Vec<Graded>,
    /// When it was ordered. None if it is a bot.
    began: Option<f64>,
}

/// Whether anyone is waiting for a layout from the panel.
pub fn is_ordered(world: &World) -> bool {
    world.designs.values().any(|design| !design.done)
}

/// What to lay out next: first the orders, then bots whose layout resembles someone else's.
pub fn next(world: &World) -> Option<Work> {
    let homes: Vec<(&Account, Dungeon)> = world.accounts.values().filter(|one| !one.home.is_empty()).map(|one| (one, place(one))).collect();
    let ready = || dungeon::plans().map(|(_, _, plan)| plan);
    if let Some((id, design)) = world.designs.iter().find(|(_, design)| !design.done) {
        let place = place(world.accounts.get(id)?);
        let theirs = homes.iter().map(|(one, dungeon)| graded(one, dungeon));
        let known = ready().chain(&design.seen).cloned().chain(theirs).filter(|plan| plan.dungeon.room == place.room).collect();
        return Some(Work { whom: id.clone(), brief: design.brief.clone(), place, known, began: Some(design.began) });
    }
    let others = |bot: &Account| homes.iter().filter(|(one, _)| one.id != bot.id).collect::<Vec<_>>();
    let common = |bot: &Account, own: &Dungeon| ready().any(|plan| alike(own, &plan.dungeon)) || others(bot).iter().any(|(_, home)| alike(own, home));
    let (bot, place) = homes.iter().filter(|(one, _)| one.is_bot() && !world.designs.contains_key(&one.id))
        .find(|(bot, own)| common(bot, own) && raiding(world, bot).is_none())?;
    let theirs = others(bot).into_iter().map(|(one, home)| graded(one, home));
    let known = ready().cloned().chain(theirs).filter(|plan| plan.dungeon.room == place.room).collect();
    Some(Work { whom: bot.id.clone(), brief: Brief { difficulty: graded(bot, place).difficulty, kinds: vec![] }, place: place.clone(), known, began: None })
}

fn graded(one: &Account, home: &Dungeon) -> Graded {
    Graded { dungeon: home.clone(), difficulty: home::difficulty(one).unwrap_or(USUAL) }
}

impl Work {
    #[cfg(test)]
    pub fn whom(&self) -> &Id {
        &self.whom
    }

    /// A job for a bot: it can be put off.
    pub fn is_spare(&self) -> bool {
        self.began.is_none()
    }

    pub fn run(&self, stopped: impl Fn() -> bool) -> Option<Found> {
        let begin = Instant::now();
        let mut designer = Designer::new(&self.place)?;
        let more = || !stopped() && begin.elapsed() < Duration::from_secs(PATIENCE);
        // A bot does not have to change what it has, so it starts from that
        let start = if self.is_spare() { vec![Graded { dungeon: self.place.clone(), difficulty: self.brief.difficulty }] } else { vec![] };
        let plan = designer.search(&self.known, &start, &self.brief, more, &mut rand::rng())?;
        Some(Found { odds: sim::odds(&plan.dungeon), plan })
    }

    pub fn finish(self, world: &mut World, found: Option<Found>) {
        if !self.is_spare() {
            if let Some(design) = world.designs.get_mut(&self.whom).filter(|design| self.began == Some(design.began)) {
                (design.done, design.found) = (true, found);
            }
            return;
        }
        let strange = |dungeon: &Dungeon| dungeon.traps().filter(|n| self.known.iter().any(|plan| plan.dungeon.objects.contains(&dungeon.objects[*n]))).count();
        let better = found.map(|found| found.plan).filter(|plan| strange(&plan.dungeon) < strange(&self.place));
        world.with(&self.whom, |world, bot| match better {
            _ if place(bot) != self.place || raiding(world, bot).is_some() => {} // while it was being computed, it moved or received a thief
            Some(plan) => put(bot, &plan),
            None => drop(world.designs.insert(bot.id.clone(), Design { done: true, ..Design::new(self.brief.clone(), vec![]) })), // no second search
        });
    }
}
