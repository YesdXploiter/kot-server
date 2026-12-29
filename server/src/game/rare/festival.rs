//! Color Festival. The bonus goes into the gem of a ritual that is both started and finished during the festival.

use super::running;
use crate::account::Account;
use crate::clock::now;
use crate::game::ritual;
use crate::msg;
use crate::proto::Msg;
use crate::rules::rare::Rare;
use crate::rules::rare::festival::{GEMS, SHARE, fits, number};

/// How much rating the festival will add to the gem of this ritual or of one that can be started now.
pub fn bonus(me: &Account) -> i64 {
    let Some(Rare::Festival(wanted)) = me.guest.rare else { return 0 };
    let begun = me.ritual.as_ref().map_or(now(), |ritual| ritual.begun);
    let ends = now() + ritual::left(me).unwrap_or_else(|| ritual::length(me));
    let ends = me.ritual.as_ref().and_then(|ritual| Some(ritual.started? + ritual.length)).unwrap_or(ends);
    let gems: Vec<_> = me.socket_gems().collect();
    let good = begun >= me.guest.starts && ends <= me.guest.ends && me.totem_spec().sockets == GEMS as i64 && fits(wanted, &gems.iter().map(|gem| gem.colour).collect::<Vec<_>>());
    if good { (gems.iter().map(|gem| gem.value).sum::<i64>() as f64 * SHARE) as i64 } else { 0 }
}

/// A bot puts gems of the needed colour into the totem if there are enough for all sockets. Gems are rating and place, from best to worst.
pub fn prefer(bot: &Account, stored: &mut Vec<(i64, i64)>) {
    let Some(Rare::Festival(wanted)) = running(bot).filter(|_| bot.totem_spec().sockets == GEMS as i64 && bot.socket_gems().next().is_none()) else { return };
    let colour = |slot: i64| bot.gems.iter().find(|gem| gem.slot == slot).map_or(0, |gem| gem.colour);
    let of = |one: i64| stored.iter().copied().filter(|(_, slot)| colour(*slot) == one).collect::<Vec<_>>();
    let best = (1..=5).filter(|one| wanted == 0 || *one == wanted).map(of).filter(|gems| gems.len() >= GEMS);
    if let Some(gems) = best.max_by_key(|gems| gems.iter().take(GEMS).map(|(value, _)| *value).sum::<i64>()) {
        *stored = gems;
    }
}

/// 3 task {2 kind: 1 any of one colour, 2 this colour, 3 colour, 4 how many gems, 5 bonus}.
pub fn config(when: Msg, colour: i64) -> Msg {
    let kind = if colour == 0 { 1 } else { 2 };
    msg! { 1 => when, 2 => 0, 3 => msg! { 1 => 0, 2 => kind, 3 => number(colour.max(1)), 4 => GEMS, 5 => SHARE } }
}

/// 1 how much rating has already been received, 2 is the festival open.
pub fn profile(me: &Account) -> Msg {
    msg! { 1 => me.guest.won, 2 => true }
}
