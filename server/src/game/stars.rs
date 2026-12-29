//! Star Master: stars for raids and a wheel of fortune on the map.

use super::{answer, bazaar, rush};
use crate::account::{Account, Stars};
use crate::clock::{DAY, now};
use crate::msg;
use crate::proto::Msg;
use crate::rules::bazaar::Ware;
use crate::rules::stars::{self as spec, BEST, GRACE, NEEDED, RARE, WAIT};
use crate::rules::{costumes::Way, hall::AMULET, rules, rush::{FEWER_STARS, Rush}};
use crate::world::World;

const SPIN: i64 = 1; // and 2: the window was opened when the time was almost up
const PARCEL: i64 = 55;
const WHEEL: i64 = 2; // and 1 is the former window without a wheel

/// Collected stars do not wait long.
pub fn settle(me: &mut Account) {
    if me.stars.had >= needed(me) && now() > me.stars.until {
        me.stars = Stars::default();
    }
}

/// Stars for a successful raid.
pub fn gain(me: &mut Account, stars: i64) {
    let had = me.stars.had;
    me.stars.had = (had + stars).min(needed(me)).max(had);
    if had < needed(me) && me.stars.had >= needed(me) {
        wait(me);
    }
}

/// There are enough collected stars as of this moment.
pub fn wait(me: &mut Account) {
    me.stars.until = now() + WAIT;
}

/// How many stars the wheel asks for now.
pub fn needed(me: &Account) -> i64 {
    if rush::runs(me, Rush::Stars) { FEWER_STARS } else { NEEDED }
}

/// The wheel for this thief. "Costume Master!" puts outfits they do not have yet into the rare sectors, and the Star Master event puts the
/// Legendary Amulet into the rarest one.
fn wheel(me: &Account) -> [(i64, Ware); 10] {
    let mut wheel = spec::wheel(me.level);
    if rush::runs(me, Rush::Costumes) {
        let mut outfits: Vec<_> = rules().costumes.iter().filter(|one| one.way == Way::Orbs && !me.costumes.contains(&one.id)).collect();
        let first = me.rush.as_ref().map_or(0, |slot| (slot.starts / DAY) as usize) % outfits.len().max(1);
        outfits.rotate_left(first);
        wheel.iter_mut().filter(|(rank, _)| *rank == RARE).zip(outfits).for_each(|((_, ware), one)| *ware = Ware::Costume(one.id.clone()));
    }
    if rush::runs(me, Rush::Stars) {
        wheel.iter_mut().filter(|(rank, _)| *rank == BEST).for_each(|(_, ware)| *ware = Ware::Unique(AMULET, 1));
    }
    wheel
}

/// Spins the wheel: the sector that came up and the prize, already credited.
pub fn spin(me: &mut Account) -> Option<(usize, Ware)> {
    settle(me);
    if me.stars.had < needed(me) {
        return None;
    }
    me.stars = Stars::default();
    let wheel = wheel(me);
    let place = spec::spin(&wheel);
    let prize = wheel[place].1.clone();
    bazaar::give(me, &prize);
    Some((place, prize))
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 and 2 how many stars there are, 3 how many are needed, 4 without ads, 5 sectors {1 rarity, 2 prize}, 6 in how many ms they vanish,
/// 7 window kind.
pub fn message(me: &Account) -> Msg {
    let sectors = wheel(me).iter().map(|(rank, ware)| msg! { 1 => *rank, 2 => bazaar::reward(ware) }).collect::<Vec<_>>();
    let left = ((me.stars.until - now()).max(0.0) * 1000.0) as i64;
    msg! { 1 => me.stars.had, 2 => me.stars.had, 3 => needed(me), 4 => true, 5 => sectors, 6 => left, 7 => WHEEL }
}

/// The reply is a parcel: 30 prize, 37 sector. It is needed only for the wheel and the window: the prize is already credited.
pub fn turn(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let won = if ask.sub(143).int(1) == Some(SPIN) {
        spin(me)
    } else {
        me.stars.until = me.stars.until.max(now() + GRACE);
        None
    };
    let parcels = won.map(|(place, prize)| msg! { 1 => format!("stars-{}", now()), 2 => PARCEL, 30 => bazaar::reward(&prize), 37 => place });
    msg! { answer::PARCELS => msg! { 1 => parcels.into_iter().collect::<Vec<_>>() } }
}
