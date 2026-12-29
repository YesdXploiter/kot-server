//! A raid on another's dungeon: search, lock, loot and what is left to the owner. The owner is a person or a bot, the rules are the same.
//!
//! A dungeon is locked from the first lock pick: the owner is not let into the game, and other thieves are not let in to them. Nobody holds
//! anyone longer than `LOCK_LIMIT`: whoever did not make it in time is thrown out by the owner, and the raid counts as failed. It was so in the
//! original too.

mod search;
mod siege;
mod spoils;

use std::collections::BTreeSet;

use super::{answer, guild, ok, ritual, rush, spells, stars, tournament, user};
use crate::account::{Account, Find, Kept, Met, Raid, Run, Stone, Target};
use crate::clock::now;
use crate::luck;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::raid::*;
use crate::rules::{castle, dungeon, guild::Bonus, solo as solo_rules, spells::Effect, totem};
use crate::world::World;

pub use search::*;
pub use siege::*;
pub use spoils::*;

// Attack kind in the request
const SOLO: i64 = 0;
const REVENGE: i64 = 3;
const WORKS: i64 = 1; // trap state: it can also be disabled by a potion or for deaths

/// The run result sent by the client. The fields are the same for a raid, a single-player level and gem retrieval.
#[derive(Default)]
pub struct Report {
    pub won: bool,
    pub deaths: i64,
    pub health: i64,
    pub places: Vec<(i64, i64)>,
    pub ways: Vec<Vec<i64>>,
    pub crystals: BTreeSet<i64>,
}

impl Report {
    pub fn read(ask: &Msg) -> Report {
        Report {
            won: ask.flag(3), deaths: ask.int(4).unwrap_or(0), health: ask.int(5).unwrap_or(0),
            places: ask.msgs(6).map(|spot| (spot.int(2).unwrap_or(0), spot.int(3).unwrap_or(0))).collect(),
            ways: ask.msgs(7).map(|replay| replay.ints(1)).collect(),
            crystals: ask.ints(8).into_iter().collect(),
        }
    }
    fn run(self, raid: &Raid) -> Run {
        Run { won: self.won, health: self.health, crystals: self.crystals.len() as i64, ways: self.ways, deaths: self.places, potions: raid.potions.clone(), off: raid.off.clone(), ..Run::default() }
    }
}

/// The loot bag in the results window.
pub fn sack(gold: i64, xp: i64) -> Msg {
    msg! { 2 => msg! { 1 => gold }, 9 => xp }
}

/// The reply to whoever left with nothing. Using the owner's route, the client offers to show how to get through this dungeon.
pub fn lost(world: &World, me: &Account, way: Option<Vec<i64>>) -> Msg {
    let solution = way.filter(|way| !way.is_empty()).map(|way| msg! { 1 => way, 3 => false });
    msg! { answer::RAID_RESULT => msg! { 1 => user::after_raid(world, me), 11 => Maybe(solution) } }
}

fn refused(why: &str) -> Msg {
    msg! { answer::ATTACK => msg! { 1 => false, 2 => why, 6 => 0 } }
}

/// 1 is the "Skip" button, it costs gold. Without it the found rival waits until robbed.
pub fn find(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    if !me.learned(LESSON) {
        return msg! { answer::RIVAL => dungeon::lesson_rival() };
    }
    // The client warns "Attacking will disable your shield" and hides it at once. If the shield comes back with the next data during a sale,
    // the game removes the flag of the sale but not the text on it, and crashes
    me.shield = 0.0;
    let met = found(world, me).cloned(); // they entered the game or hid behind a shield: we look for another for free
    let next = met.is_some() && ask.sub(8).flag(1);
    let price = if next && spells::strike(me, Effect::Skip).is_none() { skip_price(me.level) } else { 0 };
    match &met {
        Some(met) if !next || price > me.gold => {
            if now() - met.at > FOUND_FOR {
                meet(world, me, &met.id, 0); // while not attacked, everything of theirs could have changed
            }
        }
        _ => {
            let mut near = rivals_for(world, me, &me.recent);
            if near.is_empty() {
                near = rivals_for(world, me, &[]);
            }
            if let Some(id) = luck::pick(&near) {
                meet(world, me, id, price);
            }
        }
    }
    msg! { answer::RIVAL => me.rival.as_ref().map_or_else(dungeon::lesson_rival, |met| met_message(world, me, met)) }
}

/// 1 whom, 2 attack kind. In the reply 6 is the attempt from which the lock will open (the server does not know the real keyhole), 9 and 10 are
/// on which picking attempts the pick survives and after which deaths health returns, from zero, 4 and 5 are on which attempts what is found.
pub fn start(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let (learning, order) = (!me.learned(LESSON), ask.sub(13));
    let (name, kind) = (order.text(1), order.int(2));
    let mut attempt = if learning { LESSON_ATTEMPT } else { luck::between(1, castle::HOLES_LEAST) };
    leave(world, me); // walked away from the lock: never got inside
    if let Some(level) = super::solo::open_level(me, name).filter(|_| kind == Some(SOLO)) {
        attempt = luck::between(1, castle::HOLES_LEAST);
        begin(me, Target::Solo(level), false);
    } else if super::theft::find(world, me, name).is_some() {
        attempt = 1;
        begin(me, Target::Theft(name.into()), false);
    } else if name.contains('/') {
        return refused(UNDER_RETURN); // while the player was looking around, someone else went after the friend's gem
    } else if let Some(met) = me.rival.clone().filter(|met| kind == Some(REVENGE) || met.id == name) {
        let refusal = world.accounts.get(&met.id).map_or(Some(ONLINE), |house| world.refusal(house, me));
        if let Some(why) = refusal {
            return refused(why);
        }
        attempt = luck::between(1, castle::lock_holes(met.door));
        me.shield = 0.0; // for a revenge nobody is searched for
        begin(me, Target::Rival(Box::new(met)), learning);
    } else {
        // The tutorial was interrupted after the run: the loot has already been received
        let paid = me.raid.take().filter(|old| learning && old.free && old.gem.is_none()).and_then(|old| old.loot);
        begin(me, Target::Lesson, learning);
        me.raid.as_mut().expect("the raid has begun").loot = paid;
    }
    let saved = |id, tries: i64| (0..tries).filter(|_| me.lucky(id)).collect::<Vec<_>>();
    let kept = if learning {
        Kept::default()
    } else {
        let finds = (0..attempt - 1).filter_map(|n| Some((n, find_in_lock()?))).collect();
        Kept { picks: saved(castle::LOCKPICKER, attempt - 1), health: saved(castle::HEARTBEAT, HEARTS), finds }
    };
    let finds: Vec<Msg> = kept.finds.iter().map(|(_, find)| match find {
        Find::Orbs(count) => msg! { 2 => msg! { 2 => *count } },
        Find::Potion(name) => msg! { 5 => vec![msg! { 1 => name, 2 => 1 }] },
    }).collect();
    let out = msg! { answer::ATTACK => msg! { 1 => true, 4 => kept.finds.iter().map(|(n, _)| *n).collect::<Vec<_>>(), 5 => finds, 6 => attempt,
        9 => kept.picks.clone(), 10 => kept.health.clone() } };
    me.raid.as_mut().expect("the raid has begun").kept = kept;
    out
}

/// What lies in a false keyhole.
pub fn find_in_lock() -> Option<Find> {
    if luck::chance(FIND_POTION) {
        return luck::pick(&totem::REWARD_POTIONS).map(|name| Find::Potion((*name).into()));
    }
    FIND_ORBS.into_iter().find(|(_, chance)| luck::chance(*chance)).map(|(count, _)| Find::Orbs(count))
}

pub fn take(me: &mut Account, find: Find) {
    match find {
        Find::Orbs(count) => me.orbs += count,
        Find::Potion(name) => *me.potions.entry(name).or_default() += 1,
    }
}

/// The first lock pick locks the rival's dungeon. For a stolen gem the lock is picked for free. The client reports a surviving pick the same
/// way as a broken one.
pub fn pick_spent(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    if matches!(&me.raid, Some(Raid { target: Target::Theft(_), .. })) {
        return ok();
    }
    if !lock_door(world, me) {
        me.raid = None;
        me.relogin = true;
        world.kick(&me.id);
        return ok();
    }
    let Some(raid) = &mut me.raid else { return ok() };
    let n = raid.tries;
    raid.tries += 1;
    let find = raid.kept.finds.iter().find(|(place, _)| *place == n).map(|(_, find)| find.clone());
    if !raid.kept.picks.contains(&n) {
        let price = castle::pick_price(if let Target::Rival(met) = &raid.target { met.door } else { 0 });
        raid.picks += price;
        me.spend_picks(price);
    }
    find.into_iter().for_each(|find| take(me, find));
    ok()
}

/// A full supply of lock picks. The client changes its orbs and picks itself.
pub fn refill(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    if me.grown_picks() < me.picks_most() as f64 && me.pay_orbs(castle::REFILL_PRICE) {
        me.fill_picks();
    }
    ok()
}

/// Start of each attempt: 1 potions just drunk, 2 cancelled ones. A potion lasts until the end of the raid, a cancelled one is not returned.
pub fn attempt(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let (report, mut raid) = (ask.sub(35), me.raid.take());
    if let Some(raid) = &mut raid {
        raid.off = report.msgs(4).filter(|trap| trap.int(3) != Some(WORKS)).filter_map(|trap| trap.int(1)).collect();
        if let Target::Solo(level) = raid.target {
            super::solo::enter(me, level);
        }
        raid.potions.retain(|potion| !report.texts(2).contains(&potion.as_str()));
        for potion in report.texts(1) {
            let stock = me.potions.get_mut(potion).filter(|count| **count > 0);
            if let Some(stock) = stock.filter(|_| raid.potions.len() < totem::POTIONS_PER_RAID && !raid.potions.iter().any(|one| one == potion)) {
                *stock -= 1;
                raid.potions.push(potion.into());
            }
        }
    }
    me.raid = raid;
    msg! { answer::ATTEMPT => Msg::default() }
}

/// Buying with orbs right in the raid: the client changes its orbs and potion counts itself.
pub fn buy_potion(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    purchase_potion(me, ask.sub(28).text(1));
    ok()
}

pub fn purchase_potion(me: &mut Account, potion: &str) {
    if totem::POTIONS.iter().any(|(_, name)| *name == potion) && me.pay_orbs(totem::POTION_PRICE) {
        *me.potions.entry(potion.into()).or_default() += 1;
    }
}

/// The ghost repeats the owner's route. Without a reply the client hangs, so a recording is always sent, even if empty.
pub fn call_ghost(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let numbers = |way: &[i32]| way.iter().map(|pause| i64::from(*pause)).collect::<Vec<_>>();
    let lessons = &crate::rules::rules().lessons;
    let way = me.raid.as_ref().map(|raid| match &raid.target {
        Target::Lesson => numbers(&lessons.rival.way),
        Target::Rival(met) => met.way.clone(),
        Target::Solo(level) => numbers(&solo_rules::level(*level).way),
        Target::Theft(name) => super::theft::way(world, me, name).unwrap_or_else(|| numbers(&lessons.thief.way)),
    });
    let stock = me.potions.get_mut(ask.sub(131).text(1)).filter(|count| **count > 0);
    let way = if let (Some(way), Some(stock)) = (way, stock) { *stock -= 1; way } else { vec![] };
    msg! { answer::GHOST => msg! { 1 => msg! { 1 => way, 3 => false } } }
}

/// The raid result. The client sends a wheel respin with the same request once more.
pub fn result(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let ours = |raid: &&Raid| matches!(raid.target, Target::Lesson | Target::Rival(_));
    if me.raid.as_ref().filter(ours).is_none() {
        return lost(world, me, None);
    }
    let locked = lock_door(world, me); // the lock was opened by a potion, and the owner came back meanwhile
    let mut raid = me.raid.take().expect("a raid is on");
    if !locked {
        return lost(world, me, None);
    }
    let report = Report::read(ask.sub(12));
    let met = if let Target::Rival(met) = &raid.target { Some((**met).clone()) } else { None };
    if !report.won {
        if let (Some(met), None) = (&met, &raid.loot) {
            suffer(world.edit(&met.id).expect("the dungeon is locked"), me, met, 0, raid.picks, report.run(&raid));
        }
        leave(world, me);
        tournament::raided(me, 0, 0, false);
        return lost(world, me, met.map(|met| met.way));
    }
    let lesson = dungeon::lesson_rival();
    let gems = met.as_ref().map_or_else(|| lesson.msgs(13).map(|gem| Stone {
        socket: gem.int(2).unwrap_or(0), value: gem.int(1).unwrap_or(0), colour: gem.int(4).unwrap_or(0) }).collect(), Met::shown);
    let waited = ritual::left(me);
    let loot = raid.loot.clone().unwrap_or_else(|| {
        let loot = win(me, &raid, met.as_ref(), &lesson, &gems, &report);
        if let Some(met) = &met {
            suffer(world.edit(&met.id).expect("the dungeon is locked"), me, met, loot.stars, raid.picks, report.run(&raid));
        }
        loot
    });
    let rushed = waited.zip(ritual::left(me)).map_or(0, |(before, after)| (before - after).round() as i64);
    let spins = raid.spins;
    if spin(me, &mut raid, &loot, &gems, guild::percent(world, &me.id, Bonus::Stolen)) {
        if let Some(house) = met.as_ref().and_then(|met| world.edit(&met.id)) {
            lose_gem(house, me, &met.as_ref().expect("there is a dungeon").gems[loot.aim], loot.chance);
        }
    } else if raid.spins > spins && met.is_some() {
        ritual::feed(me, gems[loot.aim].value, spins);
    }
    if let Some(siege) = met.as_ref().and_then(|met| world.edit(&met.id)).and_then(|house| house.siege.as_mut()) {
        siege.until = now() + SPIN_TIME; // the wheel may still be spun
    }
    // 2 loot in the box, 3 gems in the rival's totem, 6 the gem's socket, 10 lock picks for a flawless run, 12 how many seconds closer the ritual
    // end is: the client will show this at home, 17 Star Master, 18 chance
    // The wheel appears only if 3 and 6 are present
    let mut bag = sack(loot.gold, loot.xp);
    bag.set(4, Maybe(raid.gem.as_ref().map(|gem| vec![user::gem(gem, false)])));
    let mut out = msg! { 1 => user::after_raid(world, me), 2 => msg! { 1 => "raid", 3 => vec![bag] }, 10 => loot.lock_picks, 12 => rushed, 17 => stars::message(me), 18 => loot.chance };
    if raid.spins > 0 {
        out.set(3, gems.iter().map(|gem| dungeon::gem(gem.socket, gem.value, gem.colour, false)).collect::<Vec<_>>());
        out.set(6, gems[loot.aim].socket);
        if raid.gem.is_none() {
            out.set(5, if raid.free { 0 } else { rush::spin_price(me, raid.spins - 1) }); // 0 is the "Free" button
        }
    }
    raid.loot = Some(loot);
    me.raid = Some(raid);
    msg! { answer::RAID_RESULT => out }
}
