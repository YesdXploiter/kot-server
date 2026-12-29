//! Daily reward: the button and window on the map.

use super::{answer, user};
use crate::account::Account;
use crate::clock::now;
use crate::luck;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::daily::{self as spec, DAYS, DOUBLE, Gift, WEEK};
use crate::rules::quests::day;
use crate::world::World;

const TOMORROW: i64 = -1;

/// How many days of this week are collected. A missed day starts the week over, the keys stay.
pub fn days(me: &Account) -> i64 {
    if day(now()) - me.daily.last > 1 { 0 } else { me.daily.days }
}

fn taken(me: &Account) -> bool {
    me.daily.last == day(now())
}

/// Claims today's reward: what is in it and how many times bigger than usual it is. For the last key - the contents of the chest.
pub fn collect(me: &mut Account) -> Option<(Gift, i64)> {
    if taken(me) || me.level < spec::LEVEL {
        return None;
    }
    let done = days(me);
    (me.daily.days, me.daily.last) = ((done + 1) % WEEK, day(now()));
    let (gift, times) = match DAYS.get(done as usize) {
        Some(gift) => (*gift, if luck::chance(DOUBLE) { 2 } else { 1 }),
        None => {
            let (keys, locks) = spec::chest(me.daily.weeks);
            me.daily.weeks += 1;
            (if keys + 1 == locks { spec::inside(locks, me.level) } else { Gift::default() }, 1)
        }
    };
    let gift = gift.times(times);
    me.add_gold(gift.gold);
    me.add_picks(gift.picks);
    (me.orbs, me.emeralds, me.tears) = (me.orbs + gift.orbs, me.emeralds + gift.emeralds, me.tears + gift.tears);
    if let Some((name, count)) = gift.potion {
        *me.potions.entry(name.into()).or_default() += count;
    }
    Some((gift, times))
}

/// 1 week {1 how many days are collected, 2 which one can be claimed now}, 2 chest {1 keys inserted, 2 locks}.
pub fn message(me: &Account) -> Msg {
    let (done, (keys, locks)) = (days(me), spec::chest(me.daily.weeks));
    msg! { 1 => msg! { 1 => done, 2 => if taken(me) { TOMORROW } else { done } }, 2 => msg! { 1 => keys, 2 => locks } }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 player, 2 what was received, 3 how many times more than usual. There is no reward for a key alone.
pub fn take(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let (gift, times) = collect(me).unwrap_or((Gift::default(), 1));
    let reward = gift.reward();
    msg! { answer::DAILY => msg! { 1 => user::info(world, me), 2 => Maybe((!reward.0.is_empty()).then_some(reward)), 3 => times } }
}
