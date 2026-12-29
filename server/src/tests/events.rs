//! Tournaments, big events of the week and rare events.

use super::*;
use crate::account::MazeRun;
use crate::fair::{Card, Joe, Step, Vault};
use crate::game::events::{self, joe};
use crate::game::rare::{self, festival, fever};
use crate::game::{bazaar, cards, maze as labyrinth, rush, stars};
use crate::game::tournament;
use crate::rules::events::joe::Face;
use crate::rules::events::{BOOSTERS, EVENTS, Event, LEVEL, MOST, chest, prizes, realm as mystic, stage, turns};
use crate::rules::rare::{RARES, Rare, current};
use crate::rules::bazaar::Ware;
use crate::rules::rush::{self as weekend, Cut, RUSHES, Rush};
use crate::rules::tournament::{CONTESTS, contest_named, latest};

/// A person who is already invited to events.
fn guest(world: &mut World, name: &str) -> Phone {
    let phone = Phone::grown(world, name, 4, &[500, 400, 300]);
    let me = phone.me(world);
    (me.level, me.orbs) = (9, 5000);
    phone
}

/// Starts an event, takes the daily gift and fills tickets up to the limit.
fn go(world: &mut World, phone: &mut Phone, event: Event) {
    events::start(world, event, 2.0 * DAY);
    phone.login(world);
    let me = phone.me(world);
    assert_eq!((me.fair.event, me.fair.tickets), (Some(event), 0));
    let note = events::gift(me).expect("gift of the day").id.clone();
    user::open_parcel(me, &note);
    assert_eq!(me.fair.tickets, event.spec().gift.min(MOST));
    me.fair.tickets = MOST;
}

#[test]
fn big_events_come_twice_a_week_in_turn() {
    let friday = 20_812.0 * DAY; // 25 December 2026
    let (now, next) = turns(friday + 60.0);
    assert_eq!((now.event, now.starts, now.ends), (Event::Realm, friday, friday + 3.0 * DAY));
    assert_eq!((next.event, next.starts, next.ends), (Event::Maze, friday + 4.0 * DAY, friday + 6.0 * DAY));
    let mut moment = friday - 70.0 * DAY;
    for _ in 0..30 {
        let (one, two) = turns(moment);
        let place = |event| EVENTS.iter().position(|one| *one == event).unwrap();
        assert_eq!(place(two.event), (place(one.event) + 1) % EVENTS.len());
        assert!(one.starts <= moment && one.ends < two.starts);
        moment = two.starts;
    }
}

#[test]
fn rare_events_and_tournaments_keep_their_days() {
    let day = |number: f64| (number + 0.5) * DAY;
    let year: Vec<Option<Rare>> = (20_819..20_819 + 365).map(|n| current(day(f64::from(n))).map(|(rare, ..)| rare)).collect(); // the year 2027 from the first of January
    assert_eq!(year.iter().filter(|rare| **rare == Some(Rare::Craze)).count(), 30);
    assert_eq!(year.iter().filter(|rare| **rare == Some(Rare::Fever)).count(), 12);
    assert_eq!((year[19], year[20], year[29], year[30]), (None, Some(Rare::Craze), Some(Rare::Craze), None));
    assert!(RARES.iter().all(|rare| Rare::named(rare.id()) == Some(*rare)));
    let (first, starts) = latest(20_812.0 * DAY + 10.0 * HOUR);
    assert_eq!(starts, 20_812.0 * DAY + 9.0 * HOUR);
    let _ = first;
    // Over twelve weeks all tasks go by
    let turn = (starts / (84.0 * DAY)).floor() * 84.0 * DAY;
    let all: BTreeSet<&str> = (0..200).map(|week| latest(turn + f64::from(week) * 7.0 * DAY).0.id).collect();
    assert_eq!(all.len(), CONTESTS.len());
}

/// Holidays come on their days even without a single person, and what was started ends on time.
#[test]
fn feasts_come_by_the_calendar() {
    let mut world = world(0);
    world.quiet.feast = false;
    let year = 20_819.0 * DAY; // 1 January 2027
    let mut seen: Vec<(String, (i64, i64), (i64, i64))> = vec![];
    for day in 0..366 {
        clock::at(year + (f64::from(day) + 0.5) * DAY, || {
            crate::game::calendar(&mut world);
            let slot = world.feast.as_ref().unwrap();
            assert_eq!(slot.closed, now() >= slot.ends);
            if !slot.closed && seen.last().is_none_or(|(what, ..)| *what != slot.what) {
                seen.push((slot.what.clone(), clock::date(slot.starts), clock::date(slot.ends)));
            }
        });
    }
    let shown: Vec<_> = seen.iter().map(|(what, starts, ends)| (what.as_str(), *starts, *ends)).collect();
    assert_eq!(shown, [("winter", (12, 19), (1, 4)), ("love", (2, 7), (2, 17)), ("birthday", (2, 19), (3, 1)), ("summer", (6, 19), (7, 5)), ("winter", (12, 19), (1, 4))]);
}

/// Bots take part in every event like people: they pay, lose, score points, and at the end the best get prizes.
#[test]
fn bots_play_every_big_event() {
    for event in EVENTS {
        let mut world = world(40);
        for n in 0..40 {
            bots::create(&mut world, None, 500 + n * 900, LEVEL + n / 5, 2);
        }
        let start = now();
        events::start(&mut world, event, 2.0 * DAY);
        while bots::advance(&mut world, start + 1.9 * DAY) {}
        let mut points: Vec<i64> = world.bots().map(|bot| bot.fair.points).collect();
        points.sort_unstable();
        let stages: Vec<i64> = world.bots().map(|bot| bot.fair.stage).collect();
        println!("{event:?}: points {points:?}, stages up to {}", stages.iter().max().unwrap());
        assert!(world.bots().all(|bot| bot.orbs >= 0 && bot.gold >= 0 && bot.fair.tickets >= 0 && bot.fair.tickets < 200));
        assert!(world.bots().all(|bot| bot.fair.joe.is_none() && bot.fair.vault.is_none() && bot.fair.tower.is_none() && bot.fair.maze.is_none()));
        if event == Event::Vault {
            continue; // there are neither points nor a championship there
        }
        assert!(points.iter().filter(|points| **points > 0).count() > 10, "{event:?}: {points:?}");
        // As soon as the event ends, the best get prizes and the tickets burn
        let best = world.bots().max_by_key(|bot| bot.fair.points).unwrap().clone();
        clock::at(start + 2.0 * DAY + 1.0, || {
            events::turn(&mut world);
            let one = world.edit(&best.id).unwrap();
            let prize = one.parcels.iter().find_map(|note| match &note.what { What::Champion { champion, prizes, .. } => Some((*champion, prizes.clone())), _ => None });
            assert_eq!(prize, Some((1, prizes(event, best.fair.group, 1)[0].wares.clone())));
        });
    }
}

// --- the week's events as the phone sees them ---
#[test]
fn living_totem_gives_runes_for_stars_and_a_dead_thief_loses_them() {
    let mut world = world(1);
    let mut phone = guest(&mut world, "Ann");
    go(&mut world, &mut phone, Event::Tower);
    let turn = |phone: &mut Phone, world: &mut World, order: Msg| phone.ask(world, 132, 109, order).sub(fields::TOWER).clone();
    let start = turn(&mut phone, &mut world, msg! { 1 => 1 });
    assert!(start.sub(1).sub(1).msgs(1).count() > 2, "{start:?}");
    assert_eq!(phone.me(&mut world).fair.tickets, MOST - 10);
    let first = phone.me(&mut world).fair.tower.clone().unwrap();
    turn(&mut phone, &mut world, msg! { 1 => 5 });
    let run = phone.me(&mut world).fair.tower.clone().unwrap();
    assert_eq!((run.floor, run.runes, run.bag.len()), (1, first.prize, 1), "three stars mean all the runes");
    // Died: from here on only for orbs and in another dungeon
    phone.me(&mut world).fair.tower.as_mut().unwrap().health = 1;
    turn(&mut phone, &mut world, msg! { 1 => 6 });
    turn(&mut phone, &mut world, msg! { 1 => 4 });
    assert!(phone.me(&mut world).fair.tower.is_some(), "the dead carry no runes away");
    let orbs = phone.me(&mut world).orbs;
    turn(&mut phone, &mut world, msg! { 1 => 10 });
    let again = phone.me(&mut world).fair.tower.clone().unwrap();
    assert_eq!((again.floor, again.health, phone.me(&mut world).orbs), (1, 150, orbs - 5));
    assert_ne!(again.place.unwrap().room, run.place.unwrap().room);
    let out = turn(&mut phone, &mut world, msg! { 1 => 4 });
    let note = out.msgs(3).next().expect("a parcel with runes").text(1).to_owned();
    phone.ask(&mut world, 39, 41, msg! { 1 => note });
    let me = phone.me(&mut world);
    assert_eq!((me.fair.points, me.fair.filled, me.fair.tower.is_none()), (run.runes, run.runes, true));
}

fn card(x: i64, y: i64, face: Face) -> Card {
    Card { x, y, rank: 1, face, open: false, seen: false, known: false, lit: false }
}

#[test]
fn joe_opens_neighbours_and_guards_lock_everything_around() {
    let mut world = world(1);
    let mut phone = guest(&mut world, "Ann");
    go(&mut world, &mut phone, Event::Joe);
    let table = phone.ask(&mut world, 176, 132, msg! { 1 => 2 }).sub(fields::JOE).clone();
    assert_eq!((table.msgs(2).count(), phone.me(&mut world).fair.tickets), (24, MOST), "they pay when the cards are shuffled");
    phone.ask(&mut world, 176, 132, msg! { 1 => 3 });
    let me = phone.me(&mut world);
    assert_eq!(me.fair.tickets, MOST - 5);
    let point = |x, y| card(x, y, Face::Points(20));
    let mut cards: Vec<Card> = (0..4).flat_map(|y| (0..6).map(move |x| (x, y))).map(|(x, y)| point(x, y)).collect();
    cards[6].face = Face::Enemy(9); // place 0, 1
    cards[12].face = Face::Trap(11); // place 0, 2
    cards[23].face = Face::Exit;
    me.fair.joe = Some(Joe { level: 1, paid: true, health: 80, cards, ..Joe::default() });
    assert!(joe::touch(me, 1, 0).is_none(), "it starts from the left edge");
    assert!(joe::touch(me, 0, 0).is_some() && joe::touch(me, 1, 1).is_none() && joe::touch(me, 1, 0).is_some(), "no opening along a diagonal");
    assert_eq!((me.fair.points, me.fair.joe.as_ref().unwrap().health), (40, 78));
    joe::touch(me, 0, 1);
    assert_eq!(me.fair.joe.as_ref().unwrap().health, 77);
    assert!([(0, 2), (1, 1), (2, 0)].iter().map(|(x, y)| joe::touch(me, *x, *y).is_some()).eq([false, false, true]), "a guard also holds the diagonal neighbours");
    joe::touch(me, 0, 1);
    joe::touch(me, 0, 2);
    assert_eq!(me.fair.joe.as_ref().unwrap().health, 77 - 1 - 9 - 12, "a guard hits for its number, a cannon for one more");
    let orbs = me.orbs;
    assert!(joe::leave(me) && me.orbs == orbs - 15 && me.fair.joe.is_none(), "leaving without a key costs orbs");
}

#[test]
fn vault_guard_takes_everything_unless_fed() {
    let mut world = world(1);
    let mut phone = guest(&mut world, "Ann");
    go(&mut world, &mut phone, Event::Vault);
    let turn = |phone: &mut Phone, world: &mut World, order: Msg| phone.ask(world, 134, 111, order).sub(fields::VAULT).clone();
    turn(&mut phone, &mut world, msg! { 1 => 1 });
    let (gold, orbs) = (Ware::Gold(3000), phone.me(&mut world).orbs);
    let chests = vec![Some(gold.clone()), None, Some(gold.clone()), Some(gold.clone())];
    phone.me(&mut world).fair.vault = Some(Vault { step: Step::Room, room: 3, chests: chests.clone(), aim: 0, twice: true, ..Vault::default() });
    turn(&mut phone, &mut world, msg! { 1 => 2, 2 => 2 });
    let run = phone.me(&mut world).fair.vault.clone().unwrap();
    assert_eq!((run.bag, run.room, phone.me(&mut world).orbs), (vec![Ware::Gold(6000)], 4, orbs - 10), "doubled for orbs");
    phone.me(&mut world).fair.vault = Some(Vault { step: Step::Room, room: 4, chests, aim: 1, bag: vec![gold.clone()], ..Vault::default() });
    turn(&mut phone, &mut world, msg! { 1 => 2 });
    turn(&mut phone, &mut world, msg! { 1 => 5 });
    assert_eq!(phone.me(&mut world).fair.vault.as_ref().unwrap().step, Step::Guard, "no leaving a guard with the loot");
    turn(&mut phone, &mut world, msg! { 1 => 3 });
    let run = phone.me(&mut world).fair.vault.clone().unwrap();
    assert_eq!((run.step, run.chests.len(), run.chests.iter().all(Option::is_some), phone.me(&mut world).orbs), (Step::Room, 3, true, orbs - 25));
    // On the hidden floor the chests hold the same as was shown on the closed ones
    let shown = loop {
        phone.me(&mut world).fair.vault = Some(Vault { step: Step::Room, room: 4, chests: vec![Some(gold.clone())], ..Vault::default() });
        turn(&mut phone, &mut world, msg! { 1 => 2 });
        if let Some(run) = phone.me(&mut world).fair.vault.clone().filter(|run| run.step == Step::Offer) { break run }
    };
    turn(&mut phone, &mut world, msg! { 1 => 8, 2 => 3 });
    let run = phone.me(&mut world).fair.vault.clone().unwrap();
    assert!(run.step == Step::Hidden && run.chests == shown.chests && run.chests.len() == 4 && run.chests.iter().all(Option::is_some));
    let out = turn(&mut phone, &mut world, msg! { 1 => 5 });
    assert_eq!((out.msgs(2).count(), phone.me(&mut world).fair.vault.is_none()), (1, true));
}

#[test]
fn catacombs_pay_for_five_skulls_and_only_to_the_living() {
    let mut world = world(1);
    let mut phone = guest(&mut world, "Ann");
    go(&mut world, &mut phone, Event::Maze);
    let turn = |phone: &mut Phone, world: &mut World, order: Msg| phone.ask(world, 142, 114, order).sub(fields::CATACOMBS).clone();
    let road = turn(&mut phone, &mut world, msg! { 1 => 1 });
    assert!(road.sub(1).msgs(1).count() >= 3 && phone.me(&mut world).fair.tickets == MOST - 10);
    let lay = phone.me(&mut world).fair.maze.as_ref().unwrap().skulls.concat().iter().filter(|(_, kind)| *kind == 1).count() as i64;
    turn(&mut phone, &mut world, msg! { 1 => 2, 2 => vec![msg! { 1 => 1, 2 => 999 }], 3 => 100 });
    let run = phone.me(&mut world).fair.maze.clone().unwrap();
    assert_eq!((run.mark, run.found[0], run.health), (1, lay, 150), "no more than there was can be collected; past the mark they heal");
    phone.me(&mut world).fair.maze.as_mut().unwrap().found = [11, 5, 4, 0];
    let out = turn(&mut phone, &mut world, msg! { 1 => 7 });
    assert_eq!((out.msgs(3).count(), phone.me(&mut world).fair.maze.is_none()), (3, true), "two white chests and a purple one");
    turn(&mut phone, &mut world, msg! { 1 => 1 });
    turn(&mut phone, &mut world, msg! { 1 => 4 });
    let orbs = phone.me(&mut world).orbs;
    for price in [10, 10, 15] {
        let before = phone.me(&mut world).orbs;
        turn(&mut phone, &mut world, msg! { 1 => 5 });
        assert_eq!(phone.me(&mut world).orbs, before - price);
        turn(&mut phone, &mut world, msg! { 1 => 4 });
    }
    assert!(phone.me(&mut world).orbs < orbs);
    phone.me(&mut world).parcels.clear();
    turn(&mut phone, &mut world, msg! { 1 => 7 });
    assert!(phone.me(&mut world).parcels.is_empty() && phone.me(&mut world).fair.maze.is_none());
}

#[test]
fn mystic_realm_counts_each_sample_once_and_fills_flasks() {
    let mut world = world(1);
    let mut phone = guest(&mut world, "Ann");
    go(&mut world, &mut phone, Event::Realm);
    let turn = |phone: &mut Phone, world: &mut World, order: Msg| phone.ask(world, 183, 137, order).sub(fields::REALM).clone();
    turn(&mut phone, &mut world, msg! { 1 => 1 });
    assert_eq!(phone.me(&mut world).fair.tickets, MOST);
    turn(&mut phone, &mut world, msg! { 1 => 2 });
    turn(&mut phone, &mut world, msg! { 1 => 3 });
    let lay = mystic::map(phone.me(&mut world).fair.starts).1;
    let blue: Vec<i64> = lay.iter().zip(2..).filter(|((_, kind), _)| *kind == 1).map(|(_, number)| number).take(12).collect();
    turn(&mut phone, &mut world, msg! { 1 => 5, 5 => blue[..5].to_vec(), 7 => 20_000 });
    let orbs = phone.me(&mut world).orbs;
    let shown = turn(&mut phone, &mut world, msg! { 1 => 6 });
    assert_eq!((shown.int(10), phone.me(&mut world).orbs), (Some(40_000), orbs - 15), "time goes on");
    assert_eq!(shown.msgs(4).filter(|thing| thing.int(1) == Some(45)).count(), lay.len() - 5);
    turn(&mut phone, &mut world, msg! { 1 => 3 });
    let out = turn(&mut phone, &mut world, msg! { 1 => 4, 5 => blue.clone(), 7 => 40_000 });
    let me = phone.me(&mut world);
    assert_eq!((me.fair.points, me.fair.realm.as_ref().unwrap().flasks[0], out.msgs(16).count()), (12, (2, 1), 1));
    // Vessels fill up before the player's eyes once: on re-entry there is nothing left to add
    let gain = |shown: &Msg| shown.msgs(8).next().unwrap().sub(5).int(1);
    let after = turn(&mut phone, &mut world, msg! { 1 => 7 });
    let again = turn(&mut phone, &mut world, msg! { 1 => 1 });
    assert_eq!((gain(&out), gain(&after), gain(&again)), (Some(12), Some(12), Some(0)));
    let bars = |shown: &Msg, field| shown.msgs(field).map(|flask| flask.sub(4).clone()).collect::<Vec<_>>();
    assert_eq!(bars(&again, 8), bars(&again, 9));
    // Everything on the map is reachable: there is a path from the entrance to every sample
    for map in &rules().maps.realms {
        let wall = |x: i64, y: i64| map.room.get(y as usize).and_then(|row| row.as_bytes().get(x as usize)).is_none_or(|cell| *cell == b'#');
        let (mut seen, mut queue) = (BTreeSet::new(), vec![(map.start[0] / 128, map.start[1] / 128)]);
        while let Some((x, y)) = queue.pop() {
            if !wall(x, y) && seen.insert((x, y)) {
                queue.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
            }
        }
        let lost = map.spots.iter().filter(|spot| !seen.contains(&(spot[0] / 128, spot[1] / 128))).count();
        assert_eq!(lost, 0, "samples in a wall: {lost} of {}", map.spots.len());
    }
}

#[test]
fn booster_raises_points_and_the_bar_pays_on_the_way() {
    let mut world = world(1);
    let mut phone = guest(&mut world, "Ann");
    go(&mut world, &mut phone, Event::Joe);
    let offers = |me: &Account| shop::offers(me).into_iter().filter(|offer| offer.id.starts_with("booster")).map(|offer| (offer.id.clone(), offer.orbs().unwrap())).collect::<Vec<_>>();
    for (step, (_, price, _)) in BOOSTERS.iter().enumerate() {
        let known = offers(phone.me(&mut world));
        assert_eq!(known, [(format!("booster{step}"), *price)], "steps are bought in order");
        phone.ask(&mut world, 138, 104, msg! { 1 => &known[0].0 });
    }
    let me = phone.me(&mut world);
    assert!(offers(me).is_empty() && me.fair.boost == 3 && me.fair.tickets == MOST + 30);
    events::score(me, Event::Joe, 60);
    assert_eq!((me.fair.points, me.fair.filled, me.parcels.iter().filter(|note| matches!(note.what, What::Mark { full: false, .. })).count()), (120, 120, 1));
    events::score(me, Event::Joe, 70);
    assert_eq!((me.fair.points, me.fair.filled, me.fair.stage), (260, 260 - stage(Event::Joe, 0), 1));
    let count = chest(Event::Joe, 0, 9).count;
    assert!(me.parcels.iter().any(|note| matches!(&note.what, What::Mark { full: true, prizes, .. } if prizes.len() == count)));
    me.fair.ends = now() - 1.0;
    events::score(me, Event::Joe, 1000);
    assert_eq!(me.fair.points, 260, "no points after the end");
}

// --- tournaments ---
#[test]
fn tournament_counts_only_its_own_goal() {
    let mut world = world(1);
    let mut phone = guest(&mut world, "Ann");
    let stone = |colour| crate::account::Stone { socket: 0, value: 100, colour };
    for (id, score) in [("gold", 500), ("raids", 2), ("stars", 5), ("flawless", 1), ("three_stars", 1), ("stones", 3), ("red", 2), ("green", 0), ("streak", 2)] {
        tournament::start(&mut world, contest_named(id).unwrap(), DAY);
        phone.login(&mut world);
        let me = phone.me(&mut world);
        assert_eq!((me.cup.contest.as_str(), me.cup.score), (id, 0));
        // Two gems in a row, then a dungeon without a gem, a dungeon not completed, and one more gem
        for (stars, flawless, colour) in [(3, true, Some(1)), (2, false, Some(2)), (0, false, None), (0, false, Some(1))] {
            if let Some(colour) = colour { tournament::robbed(me, &stone(colour)); }
            tournament::raided(me, if stars > 0 { 250 } else { 0 }, stars, flawless);
        }
        assert_eq!(me.cup.score, score, "{id}");
        assert_eq!(phone.ask(&mut world, 78, 15, Msg::default()).sub(fields::TOURNAMENT).sub(3).int(5), Some(score));
    }
    tournament::stop(&mut world);
    let me = phone.me(&mut world);
    let cups: Vec<(usize, i64)> = me.parcels.iter().filter_map(|note| match &note.what { What::Cup { place, score, .. } => Some((*place, *score)), _ => None }).collect();
    assert!(cups.contains(&(1, 2)), "{cups:?}");
}

// --- rare events ---
#[test]
fn guild_insanity_is_done_together_and_paid_to_everyone() {
    let mut world = world(0);
    let (mut ann, mut bob) = (guildsman(&mut world, "Ann", &[500, 400, 300]), guildsman(&mut world, "Bob", &[900, 100, 100]));
    for phone in [&ann, &bob] {
        (phone.me(&mut world).level, phone.me(&mut world).orbs) = (9, 5000);
    }
    let join = |world: &mut World, phone: &Phone, name: &str| assert!(world.with(&phone.id, |world, me| guild::join(world, me, name)).unwrap());
    ann.ask(&mut world, 52, 63, msg! { 1 => "Owls", 2 => 1, 3 => 7, 4 => 0, 5 => "ru" });
    let name = world.guild_of(&ann.id).expect("guild").0.clone();
    join(&mut world, &bob, &name);
    rare::start(&mut world, Rare::Craze, 3.0 * DAY);
    let (place, need) = (0, 6);
    let first = &mut world.guilds.get_mut(&name).unwrap().craze.tasks[place];
    (first.kind, first.need, first.size) = (crate::rules::goals::Goal::Stones, need, 2);
    ann.login(&mut world);
    bob.login(&mut world);
    let shown = ann.ask(&mut world, 192, 141, msg! { 1 => 1 }).sub(fields::CRAZE).clone();
    assert_eq!((shown.msgs(1).count(), shown.sub(4).msgs(4).count(), shown.sub(6).msgs(4).count()), (9, 30, 30));
    // One started, another finished for orbs
    *bob.me(&mut world).counts.entry("stones".into()).or_default() += need / 2;
    bob.login(&mut world);
    assert_eq!(world.guilds[&name].craze.tasks[place].done, need / 2);
    let orbs = ann.me(&mut world).orbs;
    ann.ask(&mut world, 192, 141, msg! { 1 => 5, 2 => place.to_string() });
    assert_eq!(ann.me(&mut world).orbs, orbs - rules::rare::craze::hurry(2, need - need / 2, need));
    ann.ask(&mut world, 192, 141, msg! { 1 => 3 });
    ann.ask(&mut world, 192, 141, msg! { 1 => 4, 2 => place.to_string() });
    assert_eq!((world.guilds[&name].craze.stars, ann.me(&mut world).guest.share.stars), (900, 900), "one and a half times more with the Pass");
    let next = &mut world.guilds.get_mut(&name).unwrap().craze.tasks[place + 1];
    next.done = next.need;
    ann.ask(&mut world, 192, 141, msg! { 1 => 4, 2 => (place + 1).to_string() });
    bob.login(&mut world);
    let prizes = |me: &Account| me.parcels.iter().filter(|note| matches!(note.what, What::Craze { .. })).count();
    assert_eq!((prizes(ann.me(&mut world)), prizes(bob.me(&mut world))), (2, 1), "a milestone for everyone, and one more track with the Pass");
    let rows = bob.ask(&mut world, 194, 142, Msg::default()).sub(fields::CRAZE_MEMBERS).clone();
    assert_eq!((rows.msgs(1).count(), rows.sub(2).int(1)), (2, Some(2)));
    // Whoever joined later gets nothing for old milestones
    let mut cat = guildsman(&mut world, "Cat", &[100, 100, 100]);
    cat.me(&mut world).level = 9;
    world.guilds.get_mut(&name).unwrap().craze.passed[0] -= 10.0;
    join(&mut world, &cat, &name);
    cat.login(&mut world);
    assert_eq!(prizes(cat.me(&mut world)), 0);
}

#[test]
fn golden_fever_shows_rich_gems_while_it_burns() {
    let mut world = world(1);
    let mut phone = guest(&mut world, "Ann");
    rare::start(&mut world, Rare::Fever, 2.0 * DAY);
    phone.login(&mut world);
    let mut ask = |world: &mut World, action: i64| { phone.ask(world, 149, 117, msg! { 1 => action }).sub(fields::FEVER).clone() };
    ask(&mut world, 6);
    ask(&mut world, 1);
    let burning = ask(&mut world, 4);
    assert!(burning.int(1) == Some(60 - 5 - 7) || !burning.0.is_empty());
    let me = phone.me(&mut world);
    assert_eq!(me.guest.fever.sticks, 48);
    assert!(((me.guest.fever.until - now()) / 60.0).round() == 10.0 && !fever::extend(&mut Account::default()));
    clock::at(now() + 11.0 * 60.0, || {
        assert!(!fever::begin(me), "the sphere rests after the Fever");
        assert!(fever::cut(me));
    });
    clock::at(me.guest.ends + 1.0, || assert!(!fever::take_gift(me) && !fever::begin(me)));
}

#[test]
fn colour_festival_adds_a_quarter_to_a_ritual_of_its_colour() {
    let mut world = world(1);
    let phone = guest(&mut world, "Ann");
    let me = phone.me(&mut world);
    (me.ritual, me.totem.level) = (None, 4);
    rare::start(&mut world, Rare::Festival(3), 2.0 * DAY);
    let mut me = world.accounts.remove(&phone.id).unwrap();
    rare::settle(&mut world, &mut me);
    let paint = |me: &mut Account, colours: [i64; 3]| {
        let cells = me.cell_count();
        me.gems = colours.iter().enumerate().map(|(n, colour)| Gem { slot: cells + n as i64, value: 1000, colour: *colour }).collect();
    };
    for (colours, bonus) in [([3, 3, 3], 750), ([3, 3, 1], 0), ([1, 1, 1], 0)] {
        paint(&mut me, colours);
        assert_eq!(festival::bonus(&me), bonus, "{colours:?}");
    }
    paint(&mut me, [3, 3, 3]);
    assert!(ritual::begin(&mut me));
    ritual::finish_now(&mut me);
    let (_, won) = ritual::collect(&mut me, 0).unwrap();
    assert!(won.value >= 3750 && me.guest.won == 750, "{} {}", won.value, me.guest.won);
}

/// Weekend events come on Saturdays one after another and change exactly what they promise.
#[test]
fn weekend_events_change_what_they_promise() {
    let week = 7.0 * DAY;
    let saturday = (now() / week).floor() * week + 2.0 * DAY; // a week counted from the start of 1970 begins on Thursday
    let all: Vec<Rush> = (0..10).filter_map(|n| weekend::current(saturday + f64::from(n) * week)).map(|(spec, ..)| spec.rush).collect();
    assert!(RUSHES.iter().all(|spec| all.contains(&spec.rush) && weekend::named(spec.id).is_some_and(|one| one.rush == spec.rush)));
    let (spec, starts, ends) = weekend::current(saturday + HOUR).unwrap();
    assert_eq!((starts, ends), (saturday, saturday + spec.hours as f64 * HOUR));
    assert!(weekend::current(saturday - 1.0).is_none() && weekend::current(saturday + 2.0 * DAY).is_none());

    let mut world = world(0);
    let mut ann = guest(&mut world, "Ann");
    let begin = |world: &mut World, ann: &mut Phone, rush: Rush| {
        rush::start(world, RUSHES.iter().find(|spec| spec.rush == rush).unwrap(), DAY);
        ann.login(world);
    };
    // Mine: without Anya twenty minutes passed, ten of them accumulated twice as fast, and this shows even after the event has ended
    let speed = ann.me(&mut world).castle_value(rules::castle::MINE_SPEED) as f64;
    ann.me(&mut world).mine = Stock { left: 0.0, at: now() - 1200.0 };
    world.rush = Some(crate::world::Slot { what: "mine".into(), starts: now() - 900.0, ends: now() - 300.0, closed: true });
    ann.login(&mut world);
    let grown = ann.me(&mut world).mine_gold();
    assert!((grown - speed / 2.0).abs() < 1.0, "{grown} at speed {speed}");
    // Discounts: an hour of speed-up is not 9 orbs but 8, a wheel respin not 5 but 3
    begin(&mut world, &mut ann, Rush::Sale);
    let sale = rush::config(&world).sub(159).clone();
    let shown: Vec<_> = (1..=4).map(|row| sale.sub(1).sub(row).int(2)).collect();
    assert_eq!((shown, sale.sub(1).sub(1).int(1), sale.sub(1).sub(3).ints(1)[..3].to_vec()), (vec![Some(10), Some(10), Some(40), Some(10)], Some(8), vec![3, 6, 12]));
    assert!(sale.int(3).is_some_and(|left| left > 86_000_000));
    let me = ann.me(&mut world);
    assert_eq!((rush::speed_up_price(me, Cut::Work, 3600.0), rush::spin_price(me, 1), rush::price(me, Cut::Item, 10), rush::price(me, Cut::Card, 250)), (8, 6, 9, 250));
    begin(&mut world, &mut ann, Rush::Respins);
    let me = ann.me(&mut world);
    assert_eq!((rush::speed_up_price(me, Cut::Ritual, 3600.0), rush::spin_price(me, 0)), (9, 3));
    // A news item announces the event, and goes away with it
    assert_eq!(rush::news(&world).unwrap().title, "@NEWS_2_57_RESPINS_TITLE");
    rush::stop(&mut world);
    assert!(rush::news(&world).is_none() && rush::config(&world).0.is_empty());
    ann.login(&mut world);
    assert_eq!(rush::spin_price(ann.me(&mut world), 0), 5);
    // The card is half price
    begin(&mut world, &mut ann, Rush::Cards);
    ann.me(&mut world).orbs = 500;
    assert!(cards::buy(ann.me(&mut world), "golden_card") && ann.me(&mut world).orbs == 0);
    // Maze: tears and the wheel are doubled
    begin(&mut world, &mut ann, Rush::Maze);
    let me = ann.me(&mut world);
    (me.tears, me.maze) = (0, Some(MazeRun::default()));
    labyrinth::finish(me, 3);
    assert_eq!((me.tears, rush::config(&world).msgs(132).last().unwrap().int(2)), (30, Some(30)));
    // Bazaar: the counter is new at once, and special wares turn up on it
    let special = |me: &Account| me.bazaar.lots.iter().any(|lot| matches!(lot.ware, Ware::Unique(54 | 55 | 9, 1)));
    let old = ann.me(&mut world).bazaar.at;
    begin(&mut world, &mut ann, Rush::Bazaar);
    assert!(ann.me(&mut world).bazaar.at > old);
    assert!((0..30).any(|_| {
        bazaar::refill(ann.me(&mut world));
        special(ann.me(&mut world))
    }));
    // Star Master asks for less, and the rarest sector holds an amulet
    ann.me(&mut world).stars = Stars { had: 4, until: 0.0 };
    begin(&mut world, &mut ann, Rush::Stars);
    let me = ann.me(&mut world);
    assert_eq!(me.stars.had, 4); // before, they were not enough, and now they wait, as they should
    me.stars = Stars::default();
    stars::gain(me, 3);
    assert_eq!((stars::message(me).int(3), stars::message(me).msgs(5).next().unwrap().sub(2).int(7)), (Some(3), Some(9)));
    assert!(stars::spin(me).is_some());
    // Costume Master: outfits in the rare sectors, and the one that comes up is yours
    begin(&mut world, &mut ann, Rush::Costumes);
    let me = ann.me(&mut world);
    let own = me.costumes.len();
    for _ in 0..200 {
        me.stars = Stars { had: rules::stars::NEEDED, until: now() + 10.0 };
        stars::spin(me).unwrap();
    }
    assert!(me.costumes.len() > own + 5 && me.costumes.iter().collect::<BTreeSet<_>>().len() == me.costumes.len());
    // Ticketfall: the booster gets twice the tickets
    go(&mut world, &mut ann, Event::Joe);
    begin(&mut world, &mut ann, Rush::Tickets);
    let me = ann.me(&mut world);
    let had = me.fair.tickets;
    events::add_booster(me);
    assert_eq!(me.fair.tickets, had + 20);
}

/// The server owner starts and stops events with commands and edits a player's score in them, and bots are not affected.
#[test]
fn host_runs_events_and_edits_scores() {
    let mut world = world(0);
    let ann = guest(&mut world, "Ann");
    let (server, folder) = server(world, "events");
    let run = |name: &str, args: Value| commands::run(&server, name, &commands::Args(args.as_object().unwrap().clone()));
    for (name, id, quiet) in [("fair", "joe", "no events"), ("rare", "fever", "no rare events"), ("feast", "summer", "no festival"), ("rush", "sale", "no weekend event"), ("cup", CONTESTS[0].id, "no tournament")] {
        assert!(run(name, json!({"what": "wine"})).is_err());
        assert!(run(name, json!({"what": id, "hours": 0})).is_err());
        assert!(run(name, json!({"what": id, "hours": 5})).unwrap().contains("hours: 5"));
        assert_eq!(run(name, json!({"what": "stop"})).unwrap(), quiet);
        run(name, json!({"what": id, "hours": 5})).unwrap();
    }
    let mut phone = ann;
    phone.login(&mut server.world());
    run("set", json!({"account": phone.id, "tickets": 7, "points": 1200, "booster": 2, "sticks": 9, "score": 55, "coins": {"2": 30}, "postcards": {"36": 2}})).unwrap();
    let me = server.world().accounts[&phone.id].clone();
    assert_eq!((me.fair.tickets, me.fair.points, me.fair.boost, me.guest.fever.sticks, me.cup.score), (7, 1200, 2, 9, 55));
    assert_eq!((me.party.coins, me.party.cards, me.party.chosen), ([0, 0, 30, 0], vec![36], vec![36]));
    // What the owner started goes on after a server restart too
    server.store.save_all(&mut server.world()).unwrap();
    let saved = crate::store::Store::open(&folder).unwrap().load().unwrap();
    let running = |world: &World| [&world.fair, &world.rare, &world.feast, &world.rush, &world.cup].map(|slot| slot.as_ref().map(|slot| (slot.what.clone(), slot.closed)));
    assert_eq!(running(&saved), running(&server.world()));
    assert!(running(&saved).iter().all(|slot| matches!(slot, Some((_, false)))));
    assert!(run("set", json!({"account": phone.id, "booster": BOOSTERS.len() + 1})).is_err());
    ["fair", "rare", "feast", "rush", "cup"].iter().for_each(|name| drop(run(name, json!({"what": "stop"})).unwrap()));
    for (field, value) in [("tickets", json!(1)), ("points", json!(1)), ("booster", json!(1)), ("sticks", json!(1)), ("score", json!(1)), ("coins", json!({"0": 1})), ("postcards", json!({"36": 1}))] {
        assert!(run("set", json!({"account": phone.id, field: value})).unwrap_err().contains("now"), "{field}");
    }
    let _ = std::fs::remove_dir_all(folder);
}

/// Postcard festival: bought, left in a robbed dungeon, got souvenirs and exchanged them for a gift.
#[test]
fn cards_are_left_in_robbed_houses() {
    use crate::game::{feast, shop};
    use crate::rules::feast::{CHOSEN, DAILY, FEASTS, FOR_HOST, FOR_MARK, prize, price, rarity, title};
    let mut world = world(0);
    // Each holiday has its own days, and the postcards, costume and pictures exist in the game
    for one in &FEASTS {
        let deck = one.deck();
        assert!(deck.iter().all(|card| !title(*card).is_empty()) && deck.iter().collect::<BTreeSet<_>>().len() == deck.len());
        assert!((price(&deck, deck[0]) == 0) && deck[1..].iter().all(|card| price(&deck, *card) > 0) && deck.is_sorted_by(|a, b| rarity(*a) <= rarity(*b)));
        assert!(crate::rules::costumes::costume(one.costume).is_some());
        assert!(one.coins.iter().all(|coin| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../content/feast/{}.png", coin.picture)).exists()), "{}", one.id);
    }
    let mut ann = guest(&mut world, "Ann");
    let bob = guest(&mut world, "Ben");
    feast::start(&mut world, &FEASTS[0], 3600.0);
    for id in [&ann.id, &bob.id] {
        world.with(id, |world, me| feast::settle(world, me));
    }
    // The daily gift is taken once, a postcard is bought with snowballs
    let daily = |me: &Account| shop::offers(me).into_iter().find(|offer| offer.id.starts_with("feast-day")).map(|offer| offer.id);
    let me = ann.me(&mut world);
    let gift = daily(me).unwrap();
    let shown = ann.ask(&mut world, 205, 151, msg! { 1 => &gift, 2 => "FEAST" }).sub(fields::USER).clone();
    assert!(daily(ann.me(&mut world)).is_none() && ann.me(&mut world).party.coins == [DAILY, 0, 0, 0]);
    assert_eq!(shown.msgs(121).map(|coin| coin.int(4).unwrap()).collect::<Vec<_>>(), [DAILY, 0, 0, 0]);
    assert!(shown.msgs(126).any(|tab| tab.text(1) == "FEAST" && tab.text(3).ends_with("/feast/snowball.png")));
    let deck = FEASTS[0].deck();
    let card = |kind: i64, card: i64, rival: &str| msg! { 1 => kind, 2 => format!("CARD_{card}"), 3 => 0, 4 => rival };
    ann.ask(&mut world, 197, 145, card(3, deck[0], "")); // the first is free
    ann.ask(&mut world, 197, 145, card(3, deck[1], ""));
    ann.ask(&mut world, 197, 145, card(3, deck[2], "")); // not enough for this one any more
    assert_eq!((ann.me(&mut world).party.cards.clone(), ann.me(&mut world).party.coins[0]), (deck[..2].to_vec(), DAILY - price(&deck, deck[1])));
    ann.ask(&mut world, 197, 145, card(4, deck[1], ""));
    // A postcard cannot be left without a stolen gem
    assert!(ann.ask(&mut world, 197, 145, card(6, deck[1], &bob.id)).sub(fields::POSTCARDS).list(1).is_empty());
    let met = raid::face(&world.accounts[&ann.id], &world.accounts[&bob.id]);
    let me = ann.me(&mut world);
    raid::begin(me, Target::Rival(Box::new(met)), false);
    me.raid.as_mut().unwrap().gem = Some(Gem { slot: 0, value: 400, colour: 1 });
    let sent = ann.ask(&mut world, 197, 145, card(6, deck[1], &bob.id)).sub(fields::POSTCARDS).clone();
    assert_eq!(sent.msgs(1).next().and_then(|note| note.int(2)), Some(96));
    assert!(ann.ask(&mut world, 197, 145, card(6, deck[1], &bob.id)).sub(fields::POSTCARDS).list(1).is_empty(), "once per raid");
    let coins = ann.me(&mut world).party.coins;
    assert!(prize(deck[1]).iter().all(|(coin, count)| coins[*coin] == *count));
    // The owner sees it at home and takes it down
    let house = bob.me(&mut world);
    assert_eq!((house.postcards.len(), house.postcards[0].from.as_str(), house.postcards[0].card), (1, "Ann", deck[1]));
    assert_eq!(feast::message(house).unwrap().msgs(3).count(), 1);
    feast::pick(house, deck[1]);
    assert_eq!((house.postcards.len(), house.party.coins[0]), (0, FOR_HOST));
    // Souvenirs are exchanged for gifts, and no more than three postcards can be taken along
    let me = ann.me(&mut world);
    (me.party.coins, me.orbs) = ([0, 100, 100, 130], 0);
    for offer in shop::offers(me).into_iter().filter(|offer| offer.id.starts_with("feast") && offer.orbs().is_none()) {
        assert!(shop::purchase(me, &offer.id), "{}", offer.id);
    }
    assert!(me.costumes.contains(&FEASTS[0].costume.to_owned()) && me.orbs == 30 && !shop::purchase(me, "feast-4"));
    me.party.cards.clone_from(&deck);
    deck.iter().for_each(|card| feast::choose(me, *card));
    assert_eq!(me.party.chosen, deck[deck.len() - CHOSEN..]);
    let before = me.party.coins[0];
    let Some(Ware::Coin(0, count)) = feast::for_mark(me) else { panic!("no souvenirs for a mark") };
    crate::game::bazaar::give(me, &Ware::Coin(0, count));
    assert_eq!(me.party.coins[0], before + FOR_MARK);
    // After the holiday everything disappears
    feast::stop(&mut world);
    world.with(&ann.id, |world, me| feast::settle(world, me));
    let me = ann.me(&mut world);
    assert!(feast::message(me).is_none() && feast::for_mark(me).is_none() && shop::offers(me).iter().all(|offer| !offer.id.starts_with("feast")));
}
