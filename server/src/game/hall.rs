//! The Treasure Hall and the Collection: emeralds, the rating of saved gems, artifacts for it and the unique gems inside.

use super::{guild, ritual, spells, user};
use crate::account::{Account, What};
use crate::msg;
use crate::proto::Msg;
use crate::rules::{hall as spec, hall::Sphere, spells::Effect, totem::COLOURS};
use crate::world::World;

pub fn opened(me: &Account) -> bool {
    me.totem.level >= spec::DUNGEON || me.hall.rating > 0
}

/// Emeralds for the ritual that produced a gem with this rating.
pub fn emeralds(me: &Account, value: i64) -> i64 {
    if opened(me) { spec::emeralds(value) } else { 0 }
}

/// Gives a gem to the Treasure Hall for emeralds. The gem disappears, its rating remains. Free in the tutorial.
pub fn seal(me: &mut Account, slot: i64) -> bool {
    let Some(place) = me.gems.iter().position(|gem| gem.slot == slot) else { return false };
    let value = me.gems[place].value;
    let price = if me.learned(spec::LESSON) { spec::price(value) } else { 0 };
    if !opened(me) || ritual::holds(me, slot) || me.emeralds < price {
        return false;
    }
    me.emeralds -= price;
    let gem = me.gems.remove(place);
    let value = guild::raise(value, spells::percent(me, Effect::Saved));
    if me.hall.rating == 0 {
        me.hall.since = me.totem.level;
    }
    me.hall.rating += value;
    me.count("kept rating", value);
    if value >= spec::PERFECT {
        me.hall.perfect += 1;
    } else if value >= spec::BIG {
        *me.hall.big.entry(gem.colour).or_default() += 1;
    }
    true
}

/// How many such artifacts are due for the saved gems.
pub fn earned(me: &Account, sphere: Sphere) -> i64 {
    match sphere {
        Sphere::Common => spec::earned(me.hall.rating),
        Sphere::Perfect => me.hall.big.values().sum::<i64>() + me.hall.perfect,
    }
}

/// How many of them are not opened yet.
pub fn waiting(me: &Account, sphere: Sphere) -> i64 {
    (earned(me, sphere) - me.hall.taken[sphere as usize]).max(0)
}

/// Opens an artifact. Its gems get into the Collection when the player closes the window with them.
pub fn open(me: &mut Account, sphere: Sphere) -> bool {
    let ready = waiting(me, sphere) > 0;
    if ready {
        me.hall.taken[sphere as usize] += 1;
        me.parcel(format!("sphere{}-{}", sphere as usize, me.hall.taken[sphere as usize]), What::Sphere { uniques: sphere.draw() });
    }
    ready
}

/// Buys an artifact for orbs.
pub fn purchase(me: &mut Account, id: &str) -> bool {
    let Some(one) = spec::CASES.iter().find(|one| one.id == id).filter(|one| opened(me) && me.pay_orbs(one.orbs)) else { return false };
    deliver(me, one.id);
    true
}

/// Sends an artifact with gems.
pub fn deliver(me: &mut Account, id: &str) {
    let one = spec::CASES.iter().find(|one| one.id == id).expect("there is such an artifact");
    me.hall.bought += 1;
    me.parcel(format!("case{}", me.hall.bought), What::Case { case: one.id.into(), inside: one.draw() });
}

pub fn keep(me: &mut Account, uniques: &[i64]) {
    uniques.iter().for_each(|kind| *me.hall.uniques.entry(*kind).or_default() += 1);
}

// --- requests --------------------------------------------------------------------------------------------------------
pub fn uniques(list: impl IntoIterator<Item = (i64, i64)>) -> Vec<Msg> {
    list.into_iter().map(|(kind, count)| msg! { 1 => kind, 2 => count }).collect()
}

/// Gems of a million and up by colour, and separately how many are perfect.
pub fn big(me: &Account) -> (Vec<Msg>, i64) {
    let count = |colour: i64| me.hall.big.get(&colour).copied().unwrap_or(0);
    ((1..=COLOURS.len() as i64).map(|colour| msg! { 1 => colour, 2 => count(colour) }).collect(), me.hall.perfect)
}

/// 1 saved rating, 2 big gems, 3 perfect ones, 4 unique ones, 5 and 6 ordinary and perfect artifacts, 7 the rating past which none are given.
pub fn message(me: &Account) -> Option<Msg> {
    let (big, perfect) = big(me);
    opened(me).then(|| msg! { 1 => me.hall.rating, 2 => big, 3 => perfect, 4 => uniques(me.hall.uniques.clone()),
        5 => waiting(me, Sphere::Common), 6 => waiting(me, Sphere::Perfect), 7 => 0 })
}

pub fn save(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    seal(me, ask.sub(81).int(1).unwrap_or(-1));
    user::fresh(world, me)
}

pub fn buy(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    purchase(me, ask.sub(104).text(1));
    user::fresh(world, me)
}

pub fn open_common(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    open(me, Sphere::Common);
    user::fresh(world, me)
}

pub fn open_perfect(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    open(me, Sphere::Perfect);
    user::fresh(world, me)
}
