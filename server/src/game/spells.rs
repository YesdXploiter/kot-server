//! Spells: what the thief has learned, what is still active and how it helps.

use super::{answer, blessings, guild, hall, user};
use crate::account::{Account, What};
use crate::clock::now;
use crate::luck;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::blessings::God;
use crate::rules::spells::{self as spec, Effect, LEVELS, Power, SPELLS, Spell};
use crate::rules::totem;
use crate::world::World;

const LEARN: i64 = 113; // request for a new level
pub const LESSON: i64 = 37; // in it "Unstoppable Thief" is taught for free

/// What can be bought: a level of a permanent one, or a day of a temporary one or of a boost.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Level(i64),
    Day,
}

/// The next purchase. A day is taken anew when the previous one is running out.
fn next(me: &Account, spell: &Spell) -> Option<Step> {
    let level = me.spells.levels.get(spell.id).copied().unwrap_or(0);
    if spell.lasting && level < LEVELS { Some(Step::Level(level + 1)) } else { (me.spells.left(spell.id) <= spec::RENEW).then_some(Step::Day) }
}

/// Its price: emeralds and unique gems.
fn price(me: &Account, spell: &Spell, step: Step) -> (i64, Vec<(i64, i64)>) {
    match step {
        Step::Level(level) => (spell.emeralds(level), spell.gems(level)),
        Step::Day if spell.lasting => (spec::BOOST_EMERALDS, spell.boost_gems()),
        Step::Day if spell.effect == Effect::Skip && !me.learned(LESSON) => (0, vec![]),
        Step::Day => (spell.emeralds(1), spell.gems(1)),
    }
}

/// How many emeralds a day costs, if it is not a level being bought.
pub fn day_price(me: &Account, spell: &Spell) -> Option<i64> {
    next(me, spell).filter(|step| *step == Step::Day).map(|step| price(me, spell, step).0)
}

pub fn affordable(me: &Account, spell: &Spell) -> bool {
    next(me, spell).is_some_and(|step| {
        let (emeralds, gems) = price(me, spell, step);
        me.emeralds >= emeralds && gems.iter().all(|(kind, count)| me.hall.uniques.get(kind).is_some_and(|own| own >= count))
    })
}

/// Learns a spell, raises its level, boosts or extends it.
pub fn learn(me: &mut Account, id: &str) -> bool {
    let Some(spell) = spec::spell(id).filter(|spell| hall::opened(me) && affordable(me, spell)) else { return false };
    let step = next(me, spell).expect("checked");
    let (emeralds, gems) = price(me, spell, step);
    me.emeralds -= emeralds;
    for (kind, count) in gems {
        *me.hall.uniques.get_mut(&kind).expect("checked") -= count;
    }
    me.hall.uniques.retain(|_, count| *count > 0);
    match step {
        Step::Level(level) => drop(me.spells.levels.insert(id.into(), level)),
        Step::Day => drop(me.spells.until.insert(id.into(), now() + me.spells.left(id) + spec::DAY)),
    }
    true
}

/// Whether the spell triggered this time: the bonus and an on-screen notice about it.
pub fn strike(me: &mut Account, effect: Effect) -> Option<f64> {
    let power = me.power(effect).filter(|power| luck::chance(power.chance))?;
    me.sparks.insert(effect, power);
    Some(power.bonus)
}
/// The same in percent, 0: did not trigger.
pub fn percent(me: &mut Account, effect: Effect) -> i64 {
    strike(me, effect).map_or(0, |bonus| (bonus * 100.0).round() as i64)
}

/// Percent of the wizards for a gem of this colour.
pub fn wizards(me: &Account, colour: i64) -> i64 {
    let bonus: f64 = [spec::wizard_of(colour), Effect::Every].into_iter().filter_map(|effect| me.power(effect)).map(|power| power.bonus).sum();
    (bonus * 100.0).round() as i64
}

/// Rating of the stolen gem for the thief. `bonus` is percent from the guild.
pub fn stolen(me: &mut Account, value: i64, colour: i64, bonus: i64) -> i64 {
    let (sure, lucky) = (bonus + wizards(me, colour) + blessings::percent(me, God::Rating), percent(me, Effect::Stolen));
    if let Some(spark) = me.sparks.get_mut(&Effect::Stolen) {
        spark.bonus = lucky as f64 / (100 + sure + lucky) as f64; // under the gem the client writes this share of its rating
    }
    guild::raise(value, sure + lucky)
}

/// A successful raid: some potions may remain, and there can be an extra reward.
pub fn after_win(me: &mut Account, potions: &[String]) {
    for potion in potions {
        if strike(me, Effect::Potions).is_some() {
            *me.potions.entry(potion.clone()).or_default() += 1;
        }
    }
    if strike(me, Effect::Find).is_some() {
        let (mut found, mut orbs, mut emeralds, mut potion) = (0, 0, 0, None);
        match luck::below(4) {
            0 => found = 500 * me.level,
            1 => orbs = 3,
            2 => emeralds = 5,
            _ => potion = Some(totem::POTIONS[luck::below(totem::POTIONS.len())].1.to_owned()),
        }
        me.stolen += 1; // only for the sake of a new parcel name
        me.parcel(format!("found{}", me.stolen), What::Found { found, orbs, emeralds, potion });
    }
}

/// The builder's work is shorter by this many minutes, but no less than a minute.
pub fn shorten(me: &mut Account, effect: Effect, seconds: f64) -> f64 {
    match strike(me, effect) {
        Some(minutes) => (seconds - minutes * 60.0).max(seconds.min(60.0)),
        None => seconds,
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// The bonus for display. The client multiplies it by a hundred, so minutes, tears and items are sent as hundredths.
fn shown(effect: Effect, power: Power) -> f64 {
    if matches!(effect, Effect::Upgrades | Effect::Traps | Effect::Maze | Effect::Items) { power.bonus / 100.0 } else { power.bonus }
}
fn strength(spell: &Spell, power: Power) -> Msg {
    msg! { 1 => shown(spell.effect, power), 2 => power.chance }
}

/// 1 permanent {3 level, 4 last level, 5 strength, 6 boost}, 2 temporary {6}. Field 6 holds the strength and how much longer, ms.
pub fn message(me: &Account) -> Msg {
    let known = SPELLS.iter().filter(|spell| spell.lasting).filter_map(|spell| me.spells.levels.get(spell.id).map(|level| (spell, *level)));
    let burning = |spell: &Spell, power| Some(me.spells.left(spell.id)).filter(|left| *left > 0.0).map(|left| strength(spell, power).with(3, (left * 1000.0) as i64));
    msg! {
        1 => known.map(|(spell, level)| msg! { 1 => spell.id, 2 => spell.effect as i64, 3 => level, 4 => LEVELS, 5 => strength(spell, spell.power(level)),
            6 => Maybe(burning(spell, spell.boosted())) }).collect::<Vec<_>>(),
        2 => SPELLS.iter().filter(|spell| !spell.lasting).filter_map(|spell| burning(spell, spell.power(1)).map(|power| msg! { 1 => spell.id, 2 => spell.effect as i64, 3 => 1, 4 => 1, 6 => power })).collect::<Vec<_>>(),
    }
}

/// What triggered during this request.
pub fn sparks(me: &mut Account) -> Vec<Msg> {
    std::mem::take(&mut me.sparks).into_iter().map(|(effect, power)| msg! { 1 => effect as i64, 2 => shown(effect, power), 3 => power.chance }).collect()
}

/// 113 learn or upgrade, 114 boost, 115 take for a day. The client deducts the price itself when it receives the new list. If it did not work
/// out, the whole player comes instead.
pub fn buy(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let id = ask.sub(104).text(1);
    let wanted = spec::spell(id).is_some_and(|spell| day_price(me, spell).is_some() == (ask.int(1) != Some(LEARN)));
    if wanted && learn(me, id) { msg! { answer::SPELLS => message(me) } } else { user::fresh(world, me) }
}

/// Setting 165: 1 how long before the end a temporary one can be bought again, ms; 2 permanent, 3 temporary {1 id, 2 effect,
/// 3 {1 name, 2 text}, 4 levels of a permanent one, 5 the only level of a temporary one or the boost of a permanent one}. A level
/// {1 price, 2 strength, 3 duration, ms, 4 XP}. Without field 5 on a temporary one the client crashes.
pub fn config() -> Msg {
    let row = |spell: &Spell, emeralds: i64, gems, power| msg! { 1 => msg! { 1 => msg! { 5 => emeralds }, 2 => hall::uniques(gems) }, 2 => strength(spell, power), 4 => 0 };
    let level = |spell: &Spell, level: i64| row(spell, spell.emeralds(level), spell.gems(level), spell.power(level));
    let day = |spell: &Spell| if spell.lasting { row(spell, spec::BOOST_EMERALDS, spell.boost_gems(), spell.boosted()) } else { level(spell, 1) }.with(3, (spec::DAY * 1000.0) as i64);
    let list = |lasting| SPELLS.iter().filter(|spell| spell.lasting == lasting).map(|spell| msg! {
        1 => spell.id, 2 => spell.effect as i64, 3 => msg! { 1 => spell.title, 2 => spell.text },
        4 => if lasting { (1..=LEVELS).map(|n| level(spell, n)).collect() } else { vec![] },
        5 => day(spell), 6 => true }).collect::<Vec<_>>();
    msg! { 1 => (spec::RENEW * 1000.0) as i64, 2 => list(true), 3 => list(false) }
}
