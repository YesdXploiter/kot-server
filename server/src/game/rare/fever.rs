//! Gem Fever. While it is on, `raid` puts expensive gems into others' totems, and the owners lose nothing from it.

use super::{ms, running};
use crate::account::{Account, Met};
use crate::clock::now;
use crate::game::answer;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::league;
use crate::rules::rare::Rare;
use crate::rules::rare::fever::{CUT, EVERY, EXTEND, GIFT, PART, REST, SOLD, START, bait, bands};
use crate::world::World;

// States
const RESTS: i64 = 1;
const READY: i64 = 2;
const RUNS: i64 = 3;

/// What is going on and how many seconds it will last.
fn state(me: &Account) -> (i64, f64) {
    let (fever, now) = (&me.guest.fever, now());
    if fever.until > now {
        (RUNS, fever.until - now)
    } else if fever.rests > now {
        (RESTS, fever.rests - now)
    } else {
        (READY, 0.0)
    }
}
pub fn is_on(me: &Account) -> bool {
    running(me) == Some(Rare::Fever) && state(me).0 == RUNS
}

fn pay(me: &mut Account, sticks: i64) -> bool {
    let done = running(me) == Some(Rare::Fever) && me.guest.fever.sticks >= sticks;
    if done {
        me.guest.fever.sticks -= sticks;
    }
    done
}

pub fn begin(me: &mut Account) -> bool {
    let done = state(me).0 == READY && pay(me, START);
    if done {
        (me.guest.fever.until, me.guest.fever.rests) = (now() + PART, now() + PART + REST);
        me.rival = None; // a rival found earlier does not have expensive gems yet
    }
    done
}
pub fn extend(me: &mut Account) -> bool {
    let done = state(me).0 == RUNS && pay(me, EXTEND);
    if done {
        me.guest.fever.until += PART;
        me.guest.fever.rests += PART;
    }
    done
}
pub fn cut(me: &mut Account) -> bool {
    let done = state(me).0 == RESTS && pay(me, CUT);
    if done {
        me.guest.fever.rests -= PART;
    }
    done
}

/// Gift: the next one comes a day after this one was taken. Extra wands are lost.
pub fn take_gift(me: &mut Account) -> bool {
    let done = running(me) == Some(Rare::Fever) && me.guest.fever.gift <= now() && me.guest.fever.sticks < GIFT;
    if done {
        me.guest.fever.sticks = GIFT;
        me.guest.fever.gift = now() + EVERY;
    }
    done
}

fn gems(me: &Account) -> [(i64, i64); 4] {
    bands(me.level, league::worth(me.league_number()))
}

/// Replaces the rival's gems with expensive ones. The owner has no such gems, so they have nothing to lose.
pub fn enrich(me: &Account, met: &mut Met) {
    if let Some(gems) = Some(met.sockets).filter(|_| is_on(me)).and_then(|sockets| bait(gems(me), sockets)) {
        met.gems = gems;
    }
}

/// How a bot plays the Fever: takes the gift, turns it on before raids and extends it while there are wands.
pub fn play(bot: &mut Account) {
    take_gift(bot);
    match state(bot) {
        (READY, _) => drop(begin(bot)),
        (RUNS, left) if left < PART / 3.0 => drop(extend(bot)),
        _ => {}
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 2 gems {1 from which level, 2 four kinds {1 from, 2 to}}, 3 wand limit, 4 timings {1 launch {1 ms, 3 price}, 2 extension {1 ms, 3 price},
/// 3 rest shortening {1 ms, 3 price}}; the client does not read the rest there.
pub fn config(when: Msg, me: Option<&Account>) -> Msg {
    let step = |price: i64| msg! { 1 => ms(PART), 2 => ms(PART), 3 => price };
    let gems = me.map_or_else(|| bands(1, 0.0), gems).map(|(least, most)| msg! { 1 => least, 2 => most }).to_vec();
    msg! { 1 => when, 2 => vec![msg! { 1 => 0, 2 => gems }], 3 => GIFT, 4 => msg! { 1 => step(START), 2 => step(EXTEND), 3 => step(CUT), 4 => ms(REST), 5 => ms(EVERY), 6 => GIFT } }
}

/// 1 wands, 2 {1 state, 2 how many ms are left, 3 can it be extended or shortened, 4 ad}, 3 gift {1 how much is there, 2 in how many ms the
/// next one comes: on zero the client asks endlessly}.
pub fn profile(me: &Account) -> Msg {
    let ((state, left), fever) = (state(me), &me.guest.fever);
    let gift = if fever.gift <= now() { (GIFT, EVERY) } else { (0, fever.gift - now()) };
    msg! { 1 => fever.sticks, 2 => msg! { 1 => state, 2 => ms(left).max(1), 3 => true, 4 => false }, 3 => msg! { 1 => gift.0, 2 => ms(gift.1).max(1) } }
}

/// Field 117: 1 what to do. The reply is the whole state, and without it the client closes the window.
pub fn turn(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    match ask.sub(117).int(1) {
        Some(1) => drop(begin(me)),
        Some(2) => drop(cut(me)),
        Some(4) => drop(extend(me)),
        Some(6) => drop(take_gift(me)),
        _ => {}
    }
    let state = (running(me) == Some(Rare::Fever)).then(|| profile(me));
    msg! { answer::FEVER => Maybe(state) }
}

/// Wands from the shop: there can be more than the limit.
pub fn stock(me: &mut Account) {
    me.guest.fever.sticks += SOLD.0;
}
