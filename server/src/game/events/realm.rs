//! Mystic Realm. The thief collects samples in the game, and at the end the game says which ones.

use sim::Dungeon;

use super::{open, ticket};
use crate::account::{Account, What};
use crate::clock::now;
use crate::fair::{Realm, Stage};
use crate::game::answer;
use crate::msg;
use crate::proto::Msg;
use crate::rules::dungeon;
use crate::rules::events::realm::{BIRD, BOSS, CALM, HEALTH, KINDS, POINTS, REVIVE, TIME, TRAPS, flask, map, prizes};
use crate::rules::events::{Event, MOST};
use crate::world::World;

const SAMPLE: i64 = 45; // item kind
const FIRST: usize = 2; // items start from this number: the game skips the first one

fn realm(me: &mut Account) -> &mut Realm {
    me.fair.realm.get_or_insert_default()
}

pub fn begin(me: &mut Account) -> bool {
    let done = open(me, Event::Realm) && realm(me).stage == Stage::Out && ticket(me);
    if done {
        let realm = realm(me);
        (realm.stage, realm.left, realm.revived) = (Stage::Ready, TIME, 0);
        realm.found.clear();
    }
    done
}

/// Tapped to start: the time is running.
pub fn run(me: &mut Account) -> bool {
    let done = realm(me).stage == Stage::Ready;
    if done {
        realm(me).stage = Stage::Runs;
    }
    done
}

/// Back at the event button. What is not saved is lost.
pub fn quit(me: &mut Account) {
    realm(me).stage = Stage::Out;
}

/// Numbers of all samples on the map, as the game calls them.
pub fn samples(me: &Account) -> Vec<i64> {
    (0..map(me.fair.starts).1.len()).map(|sample| (FIRST + sample) as i64).collect()
}

/// Records the samples the thief reached: each one once per go.
fn gather(me: &mut Account, samples: &[i64], passed: i64) {
    let all = map(me.fair.starts).1.len() as i64;
    let realm = realm(me);
    for sample in samples.iter().map(|number| number - FIRST as i64).filter(|number| (0..all).contains(number)) {
        if !realm.found.contains(&sample) {
            realm.found.push(sample);
        }
    }
    realm.left = (realm.left - passed.max(0)).max(0);
}

/// Time is up: the samples go into the championship and into the flasks, and full flasks give a reward.
pub fn finish(me: &mut Account, samples: &[i64], passed: i64) {
    if realm(me).stage != Stage::Runs {
        return;
    }
    gather(me, samples, passed);
    let (level, lay) = (me.level, map(me.fair.starts).1);
    let realm = realm(me);
    let mut counts = [0; KINDS];
    realm.found.iter().for_each(|sample| counts[lay[*sample as usize].1 as usize - 1] += 1);
    (realm.stage, realm.before, realm.counts) = (Stage::Done, realm.flasks, counts);
    let mut won = vec![];
    for (kind, count) in counts.into_iter().enumerate() {
        let (filled, number) = &mut realm.flasks[kind];
        *filled += count;
        while *filled >= flask(kind, *number) {
            *filled -= flask(kind, *number);
            won.push((kind, *number));
            *number += 1;
        }
    }
    me.fair.points += super::boosted(me, counts.iter().zip(POINTS).map(|(count, points)| count * points).sum());
    // The game shows one parcel of each kind at a time
    for kind in 0..KINDS {
        let mut bag = vec![];
        won.iter().filter(|(one, _)| *one == kind).flat_map(|(_, number)| prizes(kind, *number, level)).for_each(|ware| super::put(&mut bag, ware));
        if !bag.is_empty() {
            me.parcel(format!("realm-{kind}-{}", now()), What::Flask { flask: kind as i64 + 1, prizes: bag });
        }
    }
}

pub fn die(me: &mut Account, samples: &[i64], passed: i64) {
    if realm(me).stage == Stage::Runs {
        gather(me, samples, passed);
        realm(me).stage = Stage::Dead;
    }
}

/// Revive: health is full, samples are intact, and the time keeps running.
pub fn rise(me: &mut Account) -> bool {
    let (stage, times) = (realm(me).stage, realm(me).revived);
    let done = stage == Stage::Dead && me.pay_orbs(price(times));
    if done {
        let realm = realm(me);
        (realm.stage, realm.revived) = (Stage::Ready, times + 1);
    }
    done
}
fn price(times: usize) -> i64 {
    REVIVE[times.min(REVIVE.len() - 1)]
}

/// The thief is at the event button again. The game cannot resume an unfinished go: if it has not started, the eyes are returned.
fn come_back(me: &mut Account) {
    let realm = realm(me);
    if realm.stage == Stage::Ready && realm.revived == 0 && realm.found.is_empty() {
        me.fair.tickets += Event::Realm.spec().price;
    }
    let realm = self::realm(me);
    // The game has already shown how the flasks filled: right after a go it comes here by another path, via `quit`
    (realm.stage, realm.before, realm.counts) = (Stage::Out, realm.flasks, [0; KINDS]);
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 2 entry price, 3 price of a missing eye, 4 how many there can be, 5 health, 6 trap level, 7 for how many ms they go out, 10 boss level, 14
/// gifted eye, 15 for an ad, 16 points for samples, 17 pictures (usual), 18 there is a championship.
pub fn config(when: Msg) -> Msg {
    let spec = Event::Realm.spec();
    let points: Vec<Msg> = (1..).zip(POINTS).map(|(kind, points)| msg! { 1 => kind, 2 => points }).collect();
    msg! { 1 => when, 2 => spec.price, 3 => spec.orbs as f64, 4 => MOST, 5 => HEALTH, 6 => TRAPS, 7 => CALM, 10 => BOSS, 14 => spec.gift, 15 => 0, 16 => points, 17 => "PACK_MYSTIC_REALM", 18 => true }
}

/// 1 eyes, 2 daily gift waiting.
pub fn profile(me: &Account) -> Msg {
    msg! { 1 => me.fair.tickets, 2 => super::gift(me).is_some(), 5 => super::modifier(me) }
}

/// Walls as bits, 32 at a time.
fn walls(room: &[String]) -> Vec<i64> {
    let cells: Vec<bool> = room.iter().flat_map(|row| row.bytes()).map(|cell| cell == b'#').collect();
    cells.chunks(32).map(|part| i64::from(part.iter().enumerate().fold(0u32, |word, (bit, wall)| word | u32::from(*wall) << bit) as i32)).collect()
}

/// Field 137: 1 what to do, 5 numbers of collected samples, 7 how many ms have passed. Reply: 1 and 2 map size, 3 walls, 4 items, 5 what is
/// going on, 6 eyes, 8 flasks now {1 kind, 2 collected, 3 points, 4 bar, 5 {1 added, 2 was}}, 9 the same before the go, 10 and 11 how much is
/// left and in all, ms, 12 price to revive, 13 boss number, 14 and 15 ads, 16 flask rewards, 17 what the boss bird is like.
pub fn turn(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(137);
    let (samples, passed) = (order.ints(5), order.int(7).unwrap_or(0));
    match order.int(1) {
        Some(1) => come_back(me),
        Some(2) => drop(begin(me)),
        Some(3) => drop(run(me)),
        Some(4) => finish(me, &samples, passed),
        Some(5) => die(me, &samples, passed),
        Some(6) => drop(rise(me)),
        Some(7) => quit(me),
        _ => {}
    }
    let (map, lay) = map(me.fair.starts);
    let realm = realm(me).clone();
    let mut things = vec![msg! { 1 => dungeon::DOOR, 2 => map.start[0], 3 => map.start[1], 4 => 0 }];
    let number = FIRST + lay.len();
    things.extend(lay.iter().enumerate().filter(|(n, _)| !realm.found.contains(&(*n as i64))).map(|(n, (spot, kind))| msg! { 1 => SAMPLE, 2 => spot[0], 3 => spot[1], 4 => FIRST + n, 16 => *kind }));
    let traps = Dungeon { room: vec![], objects: map.traps.iter().chain([&map.boss]).cloned().collect(), way: vec![] };
    things.extend(dungeon::message(&traps).msgs(1).enumerate().map(|(n, trap)| trap.clone().with(4, number + n)));
    let flasks = |list: &[(i64, i64); KINDS]| -> Vec<Msg> {
        (0..KINDS).map(|kind| {
            let ((filled, number), count) = (list[kind], realm.counts[kind]);
            msg! { 1 => kind + 1, 2 => count, 3 => count * POINTS[kind], 4 => msg! { 1 => filled, 2 => flask(kind, number) }, 5 => msg! { 1 => count, 2 => realm.before[kind].0 } }
        }).collect()
    };
    let parcels: Vec<Msg> = me.parcels.iter().filter(|note| matches!(note.what, What::Flask { .. })).map(super::super::user::parcel).collect();
    msg! {
        answer::REALM => msg! {
            1 => map.room.len(), 2 => map.room[0].len(), 3 => walls(&map.room), 4 => things, 5 => realm.stage as i64, 6 => me.fair.tickets, 8 => flasks(&realm.flasks), 9 => flasks(&realm.before), 10 => realm.left, 11 => TIME,
            12 => price(realm.revived), 13 => number + map.traps.len(), 14 => 0, 15 => false, 16 => parcels, 17 => msg! { 1 => BIRD.0, 2 => BIRD.1, 3 => BIRD.2 },
        }
    }
}
