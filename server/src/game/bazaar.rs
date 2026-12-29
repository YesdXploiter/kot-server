//! Bazaar: take an item, throw it away or replace it for orbs.

use super::{answer, costumes, feast, gems, rush, user};
use crate::account::{Account, Gem, Lot};
use crate::clock::now;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::bazaar::{self as spec, EVERY, LOTS, SPELLS, SWAP, Ware};
use crate::rules::rush::Rush;
use crate::rules::secret::SUNS_MOST;
use crate::rules::totem::{POTION_TEXTS, REWARD_POTIONS};
use crate::world::World;

// What to do with the item
const CLAIM: i64 = 1;
const REJECT: i64 = 2;
const REPLACE: i64 = 4; // and 3 - just show the stall
// State of a place
const OPEN: i64 = 1;
const EMPTY: i64 = 2;
pub const PARCEL: i64 = 71;
// Reward kinds
const MONEY: i64 = 2;
const POTION: i64 = 3;
const ARTIFACT: i64 = 4;
const GEM: i64 = 5;
const UNIQUE: i64 = 6;
const COSTUME: i64 = 9;
const SPELL: i64 = 16;
const COIN: i64 = 31;

/// A new item, one not yet on the stall.
fn fresh(me: &Account) -> Lot {
    let special = rush::runs(me, Rush::Bazaar);
    let mut drawn = (0..20).map(|_| spec::draw(me.level, special));
    let first = drawn.next().expect("there are twenty goods");
    let (rank, ware) = drawn.find(|(_, ware)| !me.bazaar.lots.iter().any(|lot| lot.ware.is_like(ware))).unwrap_or(first);
    Lot { rank, ware, gone: false }
}

/// Lays out new goods on empty places when the time comes. Untouched ones stay on.
pub fn settle(me: &mut Account) {
    if now() - me.bazaar.at < EVERY {
        return;
    }
    me.bazaar.at = now();
    me.bazaar.lots.retain(|lot| !lot.gone);
    while me.bazaar.lots.len() < LOTS {
        let lot = fresh(me);
        me.bazaar.lots.push(lot);
    }
}

/// Everything on the stall is new, without waiting for the time.
pub fn refill(me: &mut Account) {
    me.bazaar.at = 0.0;
    me.bazaar.lots.clear();
    settle(me);
}

pub fn give(me: &mut Account, ware: &Ware) {
    match ware {
        Ware::Gold(gold) => me.add_gold(*gold),
        Ware::Orbs(orbs) => me.orbs += orbs,
        Ware::Emeralds(emeralds) => me.emeralds += emeralds,
        Ware::Tears(tears) => me.tears += tears,
        Ware::Suns(suns) => me.suns.common = (me.suns.common + suns).min(SUNS_MOST),
        Ware::Strong(suns) => me.suns.strong += suns,
        Ware::Picks(picks) => me.add_picks(*picks),
        Ware::Potion(name, count) => *me.potions.entry(name.clone()).or_default() += count,
        Ware::Spell(id, minutes) => {
            let until = now() + me.spells.left(id) + *minutes as f64 * 60.0;
            me.spells.until.insert(id.clone(), until);
        }
        Ware::Costume(id) => costumes::gain(me, id),
        Ware::Glory(glory) => me.glory += glory,
        Ware::Artifact(kind, count) => *me.artifacts.entry(*kind).or_default() += count,
        Ware::Unique(kind, count) => *me.hall.uniques.entry(*kind).or_default() += count,
        Ware::Gem { value, colour } => drop(gems::store(me, *value, *colour)),
        Ware::Coin(coin, count) => feast::give(me, *coin, *count),
    }
}

pub fn claim(me: &mut Account, place: usize) -> Option<Ware> {
    let lot = me.bazaar.lots.get_mut(place).filter(|lot| !lot.gone)?;
    lot.gone = true;
    let ware = lot.ware.clone();
    give(me, &ware);
    Some(ware)
}

pub fn reject(me: &mut Account, place: usize) {
    if let Some(lot) = me.bazaar.lots.get_mut(place) {
        lot.gone = true;
    }
}

pub fn replace(me: &mut Account, place: usize) -> bool {
    let done = me.bazaar.lots.get(place).is_some_and(|lot| lot.gone) && me.pay_orbs(SWAP);
    if done {
        me.bazaar.lots[place] = fresh(me);
    }
    done
}

// --- requests --------------------------------------------------------------------------------------------------------
fn left(me: &Account) -> i64 {
    ((me.bazaar.at + EVERY - now()).max(0.0) * 1000.0) as i64
}

pub fn reward(ware: &Ware) -> Msg {
    match ware {
        Ware::Gold(gold) => msg! { 1 => MONEY, 2 => *gold, 3 => 1 },
        Ware::Orbs(orbs) => msg! { 1 => MONEY, 2 => *orbs, 3 => 2 },
        Ware::Emeralds(emeralds) => msg! { 1 => MONEY, 2 => *emeralds, 3 => 4 },
        Ware::Tears(tears) => msg! { 1 => MONEY, 2 => *tears, 3 => 3 },
        Ware::Suns(suns) => msg! { 1 => MONEY, 2 => *suns, 3 => 7 },
        Ware::Strong(suns) => msg! { 1 => MONEY, 2 => *suns, 3 => 8 },
        Ware::Picks(picks) => msg! { 1 => MONEY, 2 => *picks, 3 => 6 },
        Ware::Potion(name, count) => msg! { 1 => POTION, 2 => *count, 4 => Maybe(REWARD_POTIONS.iter().position(|one| one == name).map(|n| n + 1)) },
        Ware::Spell(id, minutes) => msg! { 1 => SPELL, 2 => *minutes, 14 => id },
        Ware::Costume(id) => msg! { 1 => COSTUME, 2 => 1, 9 => id },
        Ware::Glory(glory) => msg! { 1 => MONEY, 2 => *glory, 3 => 5 },
        Ware::Artifact(kind, count) => msg! { 1 => ARTIFACT, 2 => *count, 5 => *kind },
        Ware::Unique(kind, count) => msg! { 1 => UNIQUE, 2 => *count, 7 => *kind },
        Ware::Coin(coin, count) => msg! { 1 => COIN, 2 => *count, 28 => coin + 1 },
        Ware::Gem { value, colour } => msg! { 1 => GEM, 2 => 1, 6 => user::gem(&Gem { slot: 0, value: *value, colour: *colour }, false) },
    }
}

/// Several rewards together.
pub fn rewards(wares: &[Ware]) -> Msg {
    msg! { 1 => true, 2 => wares.iter().map(reward).collect::<Vec<_>>() }
}

/// Caption under an item. The game has no captions of its own.
fn caption(ware: &Ware) -> &'static str {
    match ware {
        Ware::Gold(_) => "@GOLD_SHORT_DESC_BAZAAR",
        Ware::Orbs(_) => "@ORBS_SHORT_DESC_BAZAAR",
        Ware::Emeralds(_) => "Emeralds",
        Ware::Tears(_) => "Crystal Tears",
        Ware::Picks(_) => "@LOCK_PICKS",
        Ware::Potion(name, _) => POTION_TEXTS.iter().find(|(id, ..)| id == name).map_or("", |(_, title, _)| title),
        Ware::Costume(_) => "Costume",
        Ware::Unique(..) => "Unique gem",
        Ware::Suns(_) | Ware::Strong(_) | Ware::Glory(_) | Ware::Artifact(..) | Ware::Gem { .. } | Ware::Coin(..) => "", // the Bazaar does not have them
        Ware::Spell(name, _) => SPELLS.iter().find(|(id, _)| id == name).map_or("", |(_, text)| text),
    }
}

/// Player record: 1 how many items are still there, 2 in how many ms new ones come, 3 how many were taken (with us always 0).
pub fn message(me: &Account) -> Msg {
    msg! { 1 => me.bazaar.lots.iter().filter(|lot| !lot.gone).count(), 2 => left(me), 3 => 0 }
}

/// 1 what to do, 2 place counting from zero. The game deducts the orbs for a replacement itself. Reply: 1 stall {1 places {1 item, 2 state, 3
/// frame, 4 caption}, 2 in how many ms new ones come, 3 how many were taken}, 2 parcels. A parcel is needed only for the window: the item is
/// already credited.
pub fn change(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(118);
    let place = order.int(2).and_then(|place| usize::try_from(place).ok()).unwrap_or(LOTS);
    let claimed = if order.int(1) == Some(CLAIM) { claim(me, place) } else { None };
    match order.int(1) {
        Some(REJECT) => reject(me, place),
        Some(REPLACE) => drop(replace(me, place)),
        _ => {}
    }
    let lots = me.bazaar.lots.iter().map(|lot| msg! { 1 => reward(&lot.ware), 2 => if lot.gone { EMPTY } else { OPEN }, 3 => lot.rank, 4 => caption(&lot.ware) });
    let counter = msg! { 1 => lots.collect::<Vec<_>>(), 2 => left(me), 3 => 0 };
    let parcels = claimed.iter().map(|ware| msg! { 1 => format!("bazaar-{}", now()), 2 => PARCEL, 30 => reward(ware) });
    msg! { answer::BAZAAR => msg! { 1 => counter, 2 => parcels.collect::<Vec<_>>() }, answer::FRESH => Maybe(claimed.is_some().then_some(true)) }
}
