//! Loot: what the thief gets and what the owner loses.

use std::collections::BTreeSet;

use crate::account::{Account, LogEntry, Loot, Met, Raid, Run, Stone, Theft};
use crate::clock::now;
use crate::game::{blessings, events, gems as storage, home, quests, ritual, rush, skins, spells, stars, theft, throne, tournament, user};
use crate::luck;
use crate::proto::Msg;
use crate::rules::raid::*;
use crate::rules::{blessings::God, castle, dungeon, quests::Goal, skins::Perk, spells::Effect};
use super::*;

/// Another's dungeon is passed: spells and the Tree take effect, and quests count it.
pub fn passed(me: &mut Account, gold: i64, stars: i64, crystals: i64, flawless: bool, potions: &[String]) {
    me.count("raids", 1);
    me.count("gold", gold);
    me.count("stars", stars);
    me.count("flawless", i64::from(flawless));
    me.count("crystals", crystals);
    me.count("sober", i64::from(potions.is_empty()));
    tournament::raided(me, gold, stars, flawless);
    events::raided(me);
    stars::gain(me, stars);
    spells::after_win(me, potions);
    ritual::rush(me, me.castle_value(castle::BERSERKER) as f64);
    for (goal, amount) in [(Goal::Gold, gold), (Goal::Dungeons, 1), (Goal::ThreeStars, i64::from(stars == 3)), (Goal::Flawless, i64::from(flawless))] {
        quests::add(me, goal, amount);
    }
}

/// A gem is stolen: its rating and colour are as they were with the owner.
pub fn robbed(me: &mut Account, stone: &Stone) {
    tournament::robbed(me, stone);
    for (what, amount) in [("stones", 1), ("stolen rating", stone.value)] {
        me.count(what, amount);
        me.count(&format!("{what} {}", stone.colour), amount);
    }
    for (goal, amount) in [(Goal::Stones, 1), (Goal::Rating, stone.value), (Goal::Colour(stone.colour), 1)] {
        quests::add(me, goal, amount);
    }
}

/// Loss, skulls, shield and a defence log entry.
pub fn suffer(house: &mut Account, thief: &Account, met: &Met, stars: i64, picks: i64, run: Run) {
    let gold = ((met.own as f64 * star_share(stars)) as i64).min(house.gold);
    let index = house.totem.level - 1;
    let off: BTreeSet<i64> = run.off.into_iter().chain(asleep(met)).collect();
    house.add_gold(-gold);
    home::bury(house, &run.deaths);
    protect(house);
    let entry = LogEntry {
        n: house.log_next, thief: thief.id.clone(), name: thief.name.clone(), level: thief.level, throne: throne::last(thief).0.into(),
        costume: thief.costume.clone(), at: now(), gold, stars, picks, deaths: run.deaths.len() as i64, ways: run.ways,
        dungeon: met.dungeon.clone(), levels: met.traps.clone(), index, potions: run.potions, off: off.into_iter().collect(), theft: None, chance: None, avenged: false,
    };
    house.log_next += 1;
    house.log.push(entry);
    house.log.drain(..house.log.len().saturating_sub(LOG_MOST));
}

/// The stolen gem disappears from the totem, and the ritual is paused. `chance` is the chance with which the thief succeeded. `false`: the gem
/// is no longer there.
pub fn lose_gem(house: &mut Account, thief: &Account, stone: &Stone, chance: f64) -> bool {
    let cells = house.cell_count();
    let Some(place) = house.gems.iter().position(|gem| gem.slot >= cells && (gem.value, gem.colour) == (stone.value, stone.colour)) else {
        return false;
    };
    house.gems.remove(place);
    ritual::pause(house);
    house.stolen += 1;
    let id = format!("theft{}", house.stolen);
    house.thefts.push(Theft { id: id.clone(), value: stone.value, colour: stone.colour, at: now(), thief: Some(thief.id.clone()), ..Theft::default() });
    house.log.iter_mut().rev().find(|entry| entry.thief == thief.id).into_iter().for_each(|entry| (entry.theft, entry.chance) = (Some(id.clone()), Some(chance)));
    let log = &house.log;
    house.thefts.retain(|theft| theft.thief.is_none() || log.iter().any(|entry| entry.theft.as_ref() == Some(&theft.id))); // retrieval is possible while the entry exists
    if spells::strike(house, Effect::Rescue).is_some() {
        theft::give_back(house, &id, theft::Saver::Spell, 0);
    }
    true
}

fn protect(house: &mut Account) {
    house.shield = house.shield.max(now() + SHIELD);
}

/// The thief's addition to the chance of stealing a gem, percent: throne, blessing and door.
pub(super) fn skill(me: &Account) -> i64 {
    throne::step(me).gem + blessings::percent(me, God::Chance) + skins::perk(me, Perk::Steal)
}

/// Which gem to spin the wheel for and with what chance.
pub fn odds(me: &mut Account, met: &Met, stars: i64) -> (usize, f64) {
    let (throne, values) = (throne::step(me), met.gems.iter().map(|gem| gem.value).collect::<Vec<_>>());
    let aim = aim(&values, throne.best + skins::perk(me, Perk::Best));
    let guard = if values.get(aim) == values.iter().max() { met.guard } else { 0 };
    let extra = skill(me) + spells::percent(me, Effect::Attack);
    (aim, steal_chance((met.chance - guard as f64 / 100.0).max(0.0), stars, extra))
}

/// How much gold is carried out of the dungeon: the blessing and doors add to the throne.
pub fn riches(me: &Account, met: &Met, stars: i64, potions: &[String]) -> i64 {
    haul(met.gold, stars, potions, throne::step(me).gold + blessings::percent(me, God::Gold) + skins::perk(me, Perk::Gold))
}

/// Credits the loot for a passed dungeon.
pub(super) fn win(me: &mut Account, raid: &Raid, met: Option<&Met>, lesson: &Msg, gems: &[Stone], report: &Report) -> Loot {
    let (stars, throne) = (stars(report.health, throne::health(me)), throne::step(me));
    let place = met.map_or_else(|| lesson.sub(5).clone(), |met| dungeon::unpack(&met.dungeon));
    let crystals = place.msgs(1).filter(|thing| thing.int(1) == Some(dungeon::CRYSTAL)).count().min(report.crystals.len());
    let gold = met.map_or_else(|| haul(lesson.int(2).unwrap_or(0), stars, &raid.potions, throne.gold), |met| riches(me, met, stars, &raid.potions));
    let (aim, chance) = match met {
        Some(met) => odds(me, met, stars),
        None => (aim(&gems.iter().map(|gem| gem.value).collect::<Vec<_>>(), throne.best), steal_chance(STEAL_CHANCE, stars, throne.gem)),
    };
    let loot = Loot {
        stars, gold, xp: met.map_or(0, |_| stars * STAR_XP) + crystals as i64, // in the tutorial, as in the original, only crystals
        lock_picks: if report.deaths == 0 { raid.picks } else { 0 }, chance, aim,
    };
    me.add_gold(loot.gold);
    user::add_experience(me, loot.xp, loot.lock_picks);
    if met.is_some() {
        me.rival = None; // robbed, look for another from now on
        passed(me, loot.gold, stars, crystals as i64, report.deaths == 0, &raid.potions);
    } else {
        me.count("gold", loot.gold);
    }
    loot
}

/// A wheel spin. `true`: the gem has just come up. `bonus` is percent from the guild.
pub(super) fn spin(me: &mut Account, raid: &mut Raid, loot: &Loot, gems: &[Stone], bonus: i64) -> bool {
    let (Some(stone), None) = (gems.get(loot.aim), &raid.gem) else { return false };
    if raid.spins > 0 && !me.pay_orbs(if raid.free { 0 } else { rush::spin_price(me, raid.spins - 1) }) {
        return false;
    }
    raid.spins += 1;
    let won = if raid.free { raid.spins >= LESSON_WIN_SPIN } else { luck::chance(loot.chance) };
    if won {
        let value = spells::stolen(me, stone.value, stone.colour, bonus);
        robbed(me, stone);
        raid.gem = Some(storage::store(me, value, stone.colour));
    }
    won
}
