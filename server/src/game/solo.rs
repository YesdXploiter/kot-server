//! Single-player levels. A level record appears when the door is first opened: from then on no lock picks are needed for it.

use super::raid::{Report, begin, sack};
use super::{answer, mines, throne, user};
use crate::account::{Account, Loot, Solo, Target};
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::dungeon::CRYSTAL;
use crate::rules::{raid as raids, solo as spec, totem};
use crate::world::World;

const PROGRESS: u32 = 21; // level progress in the player record after a raid, sent only here
const UNLOCKED: u32 = 12;

/// The level number if it is open: the first is open right away, the others once the previous one is passed.
pub fn open_level(me: &Account, name: &str) -> Option<i64> {
    let number: i64 = name.parse().ok()?;
    let passed = number == 1 || me.solo.get(&(number - 1)).is_some_and(|level| level.stars > 0);
    (passed && (1..=spec::count()).contains(&number)).then_some(number)
}

/// The level reached: the first one not passed.
fn front(me: &Account) -> i64 {
    (1..=spec::count()).find(|number| me.solo.get(number).is_none_or(|level| level.stars == 0)).unwrap_or(spec::count())
}

/// The map reached, from zero. The following ones are closed, and they have no mines yet.
pub fn map(me: &Account) -> i64 {
    (front(me) - 1) / spec::ON_MAP as i64
}

/// A reward only for what was not obtained before: gold for new stars, XP for new stars and crystals. A run without losses returns the lock
/// picks spent on the door.
pub fn finish(me: &mut Account, number: i64, report: &Report) -> Option<Loot> {
    let raid = me.raid.take().filter(|raid| raid.target == Target::Solo(number));
    let mut level = me.solo.get(&number).cloned().unwrap_or_default();
    let loot = report.won.then(|| {
        let (stars, clean) = (raids::stars(report.health, throne::health(me)).max(level.stars), report.deaths == 0);
        let place = spec::place(number, 0, &level.crystals);
        let mut found: Vec<i64> = place.sub(5).msgs(1).filter(|thing| thing.int(1) == Some(CRYSTAL)).filter_map(|thing| thing.int(4)).collect();
        found.retain(|crystal| report.crystals.contains(crystal));
        let golden = raid.as_ref().is_some_and(|raid| raid.potions.iter().any(|one| one == totem::GOLD_POTION));
        let gold = (spec::gold(number, stars) - spec::gold(number, level.stars)) * if golden { 2 } else { 1 };
        let loot = Loot { stars, gold: raids::with_bonus(gold, throne::step(me).gold), xp: (stars - level.stars) * raids::STAR_XP + found.len() as i64,
                          lock_picks: raid.filter(|_| clean).map_or(0, |raid| raid.picks), chance: 0.0, aim: 0 };
        level.crystals.extend(found);
        level.crystals.sort_unstable();
        level.stars = stars;
        me.add_gold(loot.gold);
        user::add_experience(me, loot.xp, loot.lock_picks);
        loot
    });
    me.solo.insert(number, level);
    mines::start_new(me);
    loot
}

// --- requests --------------------------------------------------------------------------------------------------------
/// All open levels: 1 name, 2 open, 3 stars, 4 door already opened.
pub fn list(me: &Account) -> Vec<Msg> {
    (1..=front(me)).map(|number| {
        let done = me.solo.get(&number);
        msg! { 1 => number.to_string(), 2 => true, 3 => done.map_or(0, |level| level.stars), 4 => done.is_some() }
    }).collect()
}

pub fn open(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let Some(number) = open_level(me, ask.sub(25).text(1)) else {
        return msg! { answer::ATTACK => msg! { 1 => false, 2 => "level is locked", 6 => 0 } };
    };
    begin(me, Target::Solo(number), false);
    let level = me.solo.get(&number).cloned().unwrap_or_default();
    msg! { answer::RIVAL => spec::place(number, level.stars, &level.crystals) }
}

/// The door is opened.
pub fn enter(me: &mut Account, number: i64) {
    me.solo.entry(number).or_insert_with(Solo::default);
}

pub fn result(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let report = ask.sub(11);
    let Some(number) = open_level(me, report.text(1)) else {
        return msg! { answer::RAID_RESULT => msg! { 1 => user::after_raid(world, me) } };
    };
    let loot = finish(me, number, &Report::read(report));
    let (timers, gems) = mines::list(me);
    let progress = msg! { 1 => Maybe(user::info(world, me).get(UNLOCKED).cloned()), 2 => list(me), 3 => map(me), 4 => timers, 5 => gems };
    let mut out = msg! { 1 => user::after_raid(world, me).with(PROGRESS, progress) };
    if let Some(loot) = loot {
        out.set(2, msg! { 1 => "solo", 3 => vec![sack(loot.gold, loot.xp)] });
        out.set(10, loot.lock_picks);
    }
    msg! { answer::RAID_RESULT => out }
}
