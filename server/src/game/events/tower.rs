//! Living Totem. The server counts deaths and health, and the game says how the thief got through the dungeon.

use super::{open, ticket};
use crate::account::{Account, What};
use crate::clock::now;
use crate::fair::Tower;
use crate::game::{answer, bazaar};
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::bazaar::Ware;
use crate::rules::events::tower::{FLOORS, GO_ON, HEALTH, SKIP, place, price, prize, runes, traps};
use crate::rules::events::{Event, MOST};
use crate::rules::{dungeon, raid as spec, totem, traps::damage, traps::is_trap};
use crate::world::World;

const ROOMS: usize = 6; // this many last rooms do not repeat

fn play(me: &mut Account) -> Option<&mut Tower> {
    me.fair.tower.as_mut().filter(|tower| tower.place.is_some())
}

pub fn begin(me: &mut Account) -> bool {
    let done = open(me, Event::Tower) && me.fair.tower.is_none() && ticket(me);
    if done {
        me.fair.tower = Some(Tower::default());
        enter(me, 0);
    }
    done
}

fn enter(me: &mut Account, floor: i64) {
    let level = me.level;
    let tower = me.fair.tower.as_mut().expect("a run is on");
    let place = place(floor, level, &tower.rooms);
    tower.rooms.push(place.room.clone());
    tower.rooms.drain(..tower.rooms.len().saturating_sub(ROOMS));
    (tower.floor, tower.place, tower.health) = (floor, Some(place), HEALTH);
    (tower.traps, tower.prize, tower.ware) = (traps(floor, level), runes(floor), Some(prize(floor, level)));
    tower.potions.clear();
}

/// Dungeon completed: runes for the stars and an item from the chest, and the next one follows.
pub fn pass(me: &mut Account) {
    let Some(tower) = play(me).filter(|tower| tower.health > 0) else { return };
    let share = spec::star_share(spec::stars(tower.health, HEALTH));
    tower.runes += ((tower.prize as f64 * share) as i64).max(1);
    let ware = tower.ware.take();
    tower.bag.extend(ware);
    let floor = tower.floor + 1;
    if floor < FLOORS { enter(me, floor) } else { tower.place = None }
}

/// A trap of this kind killed the thief, and with no kind the thief killed themselves.
pub fn die(me: &mut Account, kind: Option<i64>) {
    let Some(tower) = play(me).filter(|tower| tower.health > 0) else { return };
    let kinds: Vec<i64> = tower.place.iter().flat_map(|place| &place.objects).map(|thing| i64::from(thing[0])).filter(|kind| is_trap(*kind)).collect();
    let all = kinds.len().max(1) as i64;
    let middle = (kinds.iter().map(|kind| damage(*kind, tower.traps)).sum::<i64>() + all - 1) / all;
    tower.health = (tower.health - kind.map_or(middle, |kind| damage(kind, tower.traps))).max(0);
    tower.deaths += 1;
}

/// After death: play on, but in a different dungeon.
pub fn revive(me: &mut Account) -> bool {
    let Some((floor, times)) = play(me).filter(|tower| tower.health == 0).map(|tower| (tower.floor, tower.revived)) else { return false };
    let done = me.pay_orbs(price(&GO_ON, times));
    if done {
        enter(me, floor);
        play(me).expect("a run is on").revived += 1;
    }
    done
}

pub fn skip(me: &mut Account) -> bool {
    let Some((floor, times)) = play(me).filter(|tower| tower.health > 0).map(|tower| (tower.floor, tower.skipped)) else { return false };
    let done = me.pay_orbs(price(&SKIP, times));
    if done {
        enter(me, floor);
        play(me).expect("a run is on").skipped += 1;
    }
    done
}

/// Switches on a potion for this dungeon or returns it to the bag.
fn potion(me: &mut Account, number: i64, on: bool) {
    let Some(id) = totem::POTIONS.iter().find(|(kind, _)| *kind == number).map(|(_, id)| *id) else { return };
    let used = play(me).is_some_and(|tower| tower.potions.contains(&number));
    let count = me.potions.entry(id.into()).or_default();
    match on {
        true if !used && *count > 0 => *count -= 1,
        false if used => *count += 1,
        _ => return,
    }
    let Some(tower) = play(me) else { return };
    if on { tower.potions.push(number) } else { tower.potions.retain(|one| *one != number) }
}

/// Leave with the runes and everything that lay next to them.
pub fn leave(me: &mut Account) {
    if let Some(Tower { runes: points, bag: loot, .. }) = me.fair.tower.take_if(|tower| tower.place.is_none() || tower.health > 0).filter(|tower| tower.runes > 0) {
        me.parcel(format!("tower-{}", now()), What::Loot { loot, event: Event::Tower, points });
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 2 entry price, 3-5 prices of skip, "Revive" and "Next dungeon" by number of previous times (crashes without them), 6 show the rune bag, 7
/// gifted amethysts, 10 share of runes for an ad, 12 and 13 whether these buttons exist, 14 how many amethysts there can be, 15 price of a
/// missing one.
pub fn config(when: Msg) -> Msg {
    let spec = Event::Tower.spec();
    let prices = |prices: &[i64]| (0..).zip(prices).map(|(times, price)| msg! { 1 => times, 2 => *price }).collect::<Vec<_>>();
    msg! {
        1 => when, 2 => spec.price, 3 => prices(&SKIP), 4 => prices(&GO_ON), 5 => prices(&GO_ON), 6 => true, 7 => spec.gift, 8 => 0, 10 => 0.0, 12 => false, 13 => true, 14 => MOST, 15 => spec.orbs, 17 => "", 18 => 0, 19 => false,
    }
}

const OUT: i64 = 1;
const RUNS: i64 = 2;
const OVER: i64 = 5;

/// 1 amethysts, 2 runes bar, 3 run, 4 daily gift waiting, 6 amethysts for an ad. Run: 1 what is going on, 2 dungeon number counting from zero,
/// 3 how many in all, 4 and 6 health, 5 collected, 8 share for an ad, 9 deaths, 10 switched-on potions, 11 how many times revived, 13 how many
/// times skipped.
pub fn profile(me: &Account) -> Msg {
    let start = Tower::default();
    let tower = me.fair.tower.as_ref().unwrap_or(&start);
    let state = if tower.place.is_some() { RUNS } else if tower.runes > 0 { OVER } else { OUT };
    let run = msg! {
        1 => state, 2 => tower.floor, 3 => FLOORS, 4 => tower.health, 5 => sack(tower.runes, &tower.bag), 6 => HEALTH, 8 => false, 9 => tower.deaths, 10 => tower.potions.clone(), 11 => tower.revived,
        13 => tower.skipped,
    };
    msg! { 1 => me.fair.tickets, 2 => super::bar(me, Event::Tower), 3 => run, 4 => super::gift(me).is_some(), 5 => super::modifier(me), 6 => false }
}

/// Runes and, separately, the items next to them.
fn sack(runes: i64, bag: &[Ware]) -> Msg {
    msg! { 1 => super::points_reward(Event::Tower, runes), 2 => bazaar::rewards(bag) }
}

/// Field 109: 1 what to do, 2 kind of the trap that killed, 3 and 4 which potions to switch on and off. Reply: 1 dungeon {1 the dungeon itself,
/// 2 trap level, 3 its runes}, 2 event, 3 parcels.
pub fn turn(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(109);
    match order.int(1) {
        Some(1) => drop(begin(me)),
        Some(3) => drop(skip(me)),
        Some(4 | 12) => leave(me),
        Some(5) => pass(me),
        Some(6) => die(me, order.int(2)),
        Some(7) => {
            order.ints(3).into_iter().for_each(|number| potion(me, number, true));
            order.ints(4).into_iter().for_each(|number| potion(me, number, false));
        }
        Some(9) => me.fair.tower = None,
        Some(10) => drop(revive(me)),
        _ => {}
    }
    let place = me.fair.tower.as_ref().and_then(|tower| {
        let bag: Vec<Ware> = tower.ware.iter().cloned().collect();
        tower.place.as_ref().map(|place| msg! { 1 => dungeon::message(place), 2 => tower.traps, 3 => sack(tower.prize, &bag) })
    });
    msg! { answer::TOWER => msg! { 1 => Maybe(place), 2 => profile(me), 3 => super::parcels(me, Event::Tower) } }
}

pub fn bar(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    msg! { answer::PARCELS => msg! { 1 => super::marks(me, Event::Tower) } }
}
