//! Stocks and purchases.

use serde_json::Value;

use crate::account::{Account, Bazaar};
use crate::clock::{HOUR, now};
use crate::control::commands::Answer;
use crate::control::grouped;
use crate::game::{bazaar, feast, hall};
use crate::rules::{self, daily, feast::COINS, friends, hall as halls, quests as tasks, spells::{self as magic, Spell}, throne, totem as totems};
use crate::world::World;
use super::*;

pub const SPELL_HOURS: i64 = 240; // for how long a temporary spell or a boost can be switched on

pub(super) fn gold(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.gold = whole(value, "Gold", 0, me.gold_most())?;
    Ok(format!("gold {}", grouped(me.gold)))
}

pub(super) fn orbs(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.orbs = whole(value, "Orbs", 0, rules::ORBS_MOST)?;
    Ok(format!("orbs {}", grouped(me.orbs)))
}

pub(super) fn emeralds(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.emeralds = whole(value, "Emeralds", 0, halls::EMERALDS_MOST)?;
    Ok(format!("emeralds {}", grouped(me.emeralds)))
}

pub(super) fn tears(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.tears = whole(value, "Tears", 0, rules::TEARS_MOST)?;
    Ok(format!("tears {}", grouped(me.tears)))
}

pub(super) fn key(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.quests.parts = whole(value, "Key parts", 0, tasks::PARTS)?;
    Ok(format!("key parts {}", me.quests.parts))
}

/// How much is done in the quest at this place.
pub(super) fn quests(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let list = me.quests.list.clone();
    let open = |slot: &str| list.iter().find(|quest| quest.slot.to_string() == slot && quest.state.is_open());
    for (slot, have) in counts(value, "Quests", 0, |slot| open(slot).map(|quest| quest.need))? {
        let quest = me.quests.list.iter_mut().find(|quest| quest.slot.to_string() == slot && quest.state.is_open()).expect("the place is checked");
        quest.have = 0;
        quest.advance(have);
    }
    Ok("quests changed".into())
}

pub(super) fn picks(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let left = whole(value, "Lock Picks", 0, THINGS_MOST)?;
    me.set_picks(left);
    Ok(format!("lock picks {left}"))
}

/// How many days of the week are collected. The next one can be taken if nothing was taken today yet.
pub(super) fn days(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.daily.days = whole(value, "Days of the week", 0, daily::WEEK - 1)?;
    me.daily.last = me.daily.last.max(tasks::day(now()) - 1);
    Ok(format!("days of the week {}", me.daily.days))
}

pub(super) fn weeks(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.daily.weeks = whole(value, "Weekly keys", 0, THINGS_MOST)?;
    Ok(format!("weekly keys {}", me.daily.weeks))
}

pub(super) fn artifacts(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let number = |kind: &str| kind.parse().ok().filter(|kind| throne::ARTIFACTS.contains(kind));
    for (kind, count) in counts(value, "Artifacts", 0, |kind| number(kind).map(|_| THINGS_MOST))? {
        me.artifacts.insert(number(&kind).expect("the kind is checked"), count);
    }
    Ok("artifacts changed".into())
}

pub(super) fn potions(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let known = |name: &str| totems::POTIONS.iter().any(|(_, potion)| *potion == name).then_some(THINGS_MOST);
    me.potions.extend(counts(value, "Potions", 0, known)?);
    Ok("potions changed".into())
}

pub(super) fn tokens(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.tokens = whole(value, "Friend tokens", 0, friends::TOKENS - 1)?;
    Ok(format!("tokens {}", me.tokens))
}

pub(super) fn glory(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.glory = whole(value, "Honor", 0, GLORY_MOST)?;
    Ok(format!("honor {}", me.glory))
}

/// Treasure Hall rating. The artifacts for it appear on their own.
pub(super) fn vault(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    me.hall.rating = whole(value, "Treasure Hall rating", 0, VAULT_MOST)?;
    Ok(format!("Treasure Hall {}", grouped(me.hall.rating)))
}

/// How many artifacts are waiting in the Treasure Hall.
pub(super) fn spheres(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let names = SPHERES.map(|(name, ..)| name);
    for (name, count) in counts(value, "Treasure Hall artifacts", 0, |name| names.contains(&name).then_some(THINGS_MOST))? {
        let sphere = SPHERES.iter().find(|(known, ..)| *known == name).expect("the name is checked").2;
        me.hall.taken[sphere as usize] = hall::earned(me, sphere) - count;
    }
    Ok("Treasure Hall artifacts changed".into())
}

/// Festival souvenirs by kind.
pub(super) fn coins(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    feast::settle(world, me);
    feast::running(me).ok_or("There is no postcard festival now")?;
    for (coin, count) in counts(value, "Souvenirs", 0, |coin| coin.parse::<usize>().ok().filter(|coin| *coin < COINS).map(|_| POINTS_MOST))? {
        me.party.coins[coin.parse::<usize>().expect("checked above")] = count;
    }
    Ok("festival souvenirs changed".into())
}

/// Festival postcards: 0 none, 1 owned, 2 takes it along.
pub(super) fn postcards(world: &mut World, me: &mut Account, value: &Value) -> Answer {
    feast::settle(world, me);
    let deck = feast::running(me).ok_or("There is no postcard festival now")?.deck();
    for (card, have) in counts(value, "Postcards", 0, |card| card.parse().ok().filter(|card| deck.contains(card)).map(|_| 2))? {
        let card = card.parse().expect("checked above");
        me.party.cards.retain(|own| *own != card);
        me.party.chosen.retain(|own| *own != card);
        if have > 0 {
            me.party.cards.push(card);
        }
        if have == 2 {
            feast::choose(me, card);
        }
    }
    Ok("festival postcards changed".into())
}

/// Lays out new goods at the Bazaar.
pub(super) fn new_goods(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    if value != &Value::Bool(true) {
        return Err("Bazaar: all that can be done is to lay out new goods".into());
    }
    me.bazaar = Bazaar::default();
    bazaar::settle(me);
    Ok("new goods in the Bazaar".into())
}

pub(super) fn uniques(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    let number = |kind: &str| kind.parse().ok().filter(|kind| (1..=halls::UNIQUES).contains(kind));
    for (kind, count) in counts(value, "Unique gems", 0, |kind| number(kind).map(|_| THINGS_MOST))? {
        me.hall.uniques.insert(number(&kind).expect("the kind is checked"), count);
    }
    me.hall.uniques.retain(|_, count| *count > 0);
    Ok("unique gems changed".into())
}

/// Level of a permanent spell, or how many more hours a temporary one lasts.
pub(super) fn spells(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    for (id, count) in counts(value, "Spells", 0, |id| magic::spell(id).map(spell_most))? {
        if magic::spell(&id).is_some_and(|spell| spell.lasting) {
            me.spells.levels.insert(id, count);
        } else {
            me.spells.until.insert(id, now() + count as f64 * HOUR);
        }
    }
    me.spells.levels.retain(|_, level| *level > 0);
    let learnt = |id: &str| me.spells.levels.get(id) == Some(&magic::LEVELS);
    me.spells.until.retain(|id, until| *until > now() && magic::spell(id).is_some_and(|spell| !spell.lasting || learnt(id)));
    Ok("spells changed".into())
}

/// How many more hours the permanent spells are boosted.
pub(super) fn boosts(_: &mut World, me: &mut Account, value: &Value) -> Answer {
    for (id, count) in counts(value, "Boosts", 0, |id| magic::spell(id).filter(|spell| spell.lasting).map(|_| SPELL_HOURS))? {
        if count > 0 && me.spells.levels.get(&id) != Some(&magic::LEVELS) {
            return Err(format!("\"{}\": only a fully learnt spell can be boosted", magic::spell(&id).expect("checked").title));
        }
        me.spells.until.insert(id, now() + count as f64 * HOUR);
    }
    me.spells.until.retain(|_, until| *until > now());
    Ok("boosts changed".into())
}

pub fn spell_most(spell: &Spell) -> i64 {
    if spell.lasting { magic::LEVELS } else { SPELL_HOURS }
}
