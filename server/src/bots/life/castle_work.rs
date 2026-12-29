//! Castle and trap layout.

use crate::account::Account;
use crate::bots::{Deed, strength};
use crate::game::{home, raid};
use crate::luck;
use crate::rules::{bots as spec, castle as castles, dungeon};
use super::*;

/// How the lock picking ended: attempts, lock picks spent and whether the lock opened.
#[derive(Default)]
pub struct Lock {
    pub tries: i64,
    pub picks: i64,
    pub opened: bool,
}

/// There is only one real keyhole, and on a false one the pick may survive.
pub fn pick_lock(bot: &mut Account, door: i64) -> Lock {
    let (price, needed) = (castles::pick_price(door), luck::between(1, castles::lock_holes(door)));
    let mut lock = Lock::default();
    while !lock.opened && bot.picks() >= price {
        lock.tries += 1;
        lock.opened = lock.tries == needed;
        if lock.opened || !bot.lucky(castles::LOCKPICKER) {
            bot.spend_picks(price);
            lock.picks += price;
        }
        if let Some(find) = raid::find_in_lock().filter(|_| !lock.opened) {
            raid::take(bot, find);
        }
    }
    lock
}

/// How much weaker the home is than its owner. Zero if there is no reason to change it.
pub(super) fn weakness(bot: &Account) -> f64 {
    let skill = bot.script.as_ref().map_or(0.0, |script| script.skill);
    let gap = spec::builds(skill) - home::difficulty(bot).unwrap_or(f64::MAX);
    if gap < spec::WEAK { 0.0 } else { gap }
}

/// Places harder traps. Like a person, a bot can save the home only by completing it itself, and that is harder when tired.
pub fn do_edit(bot: &mut Account) -> f64 {
    let own = dungeon::parse(&home::current(bot).0);
    let (now_is, wanted) = (home::difficulty(bot).unwrap_or(f64::MAX), spec::builds(script(bot).skill));
    let here = dungeon::plans().filter(|(house, set, _)| house.bare.room == own.room && *set == bot.trap_set).map(|(_, _, plan)| plan);
    let better = here.filter(|plan| plan.difficulty > now_is && plan.difficulty < wanted + spec::WEAK);
    let Some(plan) = better.max_by(|a, b| a.difficulty.total_cmp(&b.difficulty)) else { return 1.0 };
    if luck::chance((-spec::deaths(strength::strength(bot), plan.difficulty)).exp()) {
        home::arrange(bot, &plan.dungeon, Some(plan.difficulty));
    } else if luck::chance(spec::STUBBORN) {
        script(bot).todo.insert(0, Deed::Edit);
    }
    luck::uniform(40.0, 150.0)
}
