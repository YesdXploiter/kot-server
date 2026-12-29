//! Leagues, seasons and the King's throne.

use super::*;

#[test]
fn friends_share_a_league_table_and_the_season_pays_everyone() {
    let mut world = world(0);
    let (ann, bob) = (Phone::new(&mut world, "Ann"), Phone::new(&mut world, "Bob"));
    let table = world.tables[&league_game::table_of(&world, &world.accounts[&ann.id]).unwrap()].clone();
    assert!(table.members.contains(&ann.id) && table.members.contains(&bob.id));
    assert_eq!(table.members.len(), league::SIZE);
    ann.me(&mut world).gems = vec![Gem { slot: 0, value: 60_000, colour: 1 }];
    clock::at(table.ends + 1.0, || {
        crate::game::league::close_due(&mut world);
        let places: Vec<_> = [&ann, &bob].map(|phone| match &world.accounts[&phone.id].parcels.last().unwrap().what {
            crate::account::What::League { place, .. } => *place,
            other => panic!("{other:?}"),
        }).into();
        assert_eq!(places[0], 1);
        assert!(places[1] > 10);
        assert_eq!((world.accounts[&ann.id].league_number(), world.accounts[&bob.id].league_number()), (2, 1));
        let tables = [&ann, &bob].map(|phone| league_game::table_of(&world, &world.accounts[&phone.id]).unwrap());
        assert_ne!(tables[0], tables[1]);
        assert!(tables.iter().all(|table| world.tables[table].members.len() == league::SIZE));
    });
}

/// The King of Kings throne goes to the winner of the last league and passes to the next one. Everyone sees the King's name.
#[test]
fn the_king_keeps_the_throne_until_another_one_wins() {
    let mut world = world(0);
    let (mut ann, mut bob) = (Phone::new(&mut world, "Ann"), Phone::new(&mut world, "Bob"));
    let ends = world.tables.values().next().unwrap().ends;
    let enter = |phone: &Phone, world: &mut World, ends: f64| {
        world.with(&phone.id, league_game::leave);
        phone.me(world).league = Some(crate::account::League { number: league::count(), season: 9, started: now(), ends, from: 0, last: None, table: None });
        world.with(&phone.id, league_game::settle);
    };
    enter(&ann, &mut world, ends);
    enter(&bob, &mut world, ends);
    let king = |phone: &mut Phone, world: &mut World| phone.ask(world, 54, 9, Msg::default()).sub(fields::LEAGUE).sub(4).text(2).to_owned();
    let throne = |phone: &mut Phone, world: &mut World| {
        let user = phone.login(world).sub(5).clone();
        (user.sub(15).msgs(16).map(|own| own.text(1).to_owned()).collect::<Vec<_>>(), user.flag(73), user.int(44).unwrap())
    };
    let (king_has, plain) = ((vec!["outfit_true_king".to_owned()], true, 400), (vec!["outfit_default".to_owned()], false, 40));
    assert_eq!((king(&mut bob, &mut world), throne(&mut ann, &mut world)), (String::new(), plain.clone()));
    ann.me(&mut world).gems = vec![Gem { slot: 0, value: 90_000_000, colour: 1 }];
    clock::at(ends + 1.0, || {
        league_game::close_due(&mut world);
        assert_eq!((king(&mut bob, &mut world).as_str(), throne(&mut ann, &mut world), throne(&mut bob, &mut world)), ("Ann", king_has.clone(), plain.clone()));
        // The league result window itself shows the crown: separate parcels would repeat it
        let me = ann.me(&mut world);
        assert!(me.costumes.contains(&"true_king".to_owned()) && !me.parcels.iter().any(|note| matches!(&note.what, What::Throne { .. } | What::Costume { .. })));
    });
    bob.me(&mut world).gems = vec![Gem { slot: 0, value: 95_000_000, colour: 1 }];
    let next = ann.me(&mut world).league.as_ref().unwrap().ends;
    enter(&bob, &mut world, next); // dropped out of the last league: we put him back
    clock::at(next + 1.0, || {
        league_game::close_due(&mut world);
        assert_eq!((king(&mut ann, &mut world).as_str(), throne(&mut bob, &mut world), throne(&mut ann, &mut world)), ("Bob", king_has, plain));
    });
}

/// The last league badge above one's own table opens the King of Kings table.
#[test]
fn everyone_can_look_at_the_table_of_kings() {
    let mut world = world(100);
    let mut ann = Phone::grown(&mut world, "Ann", 4, &[500, 400]);
    let bob = Phone::grown(&mut world, "Bob", 4, &[500]);
    world.with(&ann.id, league_game::settle);
    world.with(&bob.id, |world, me| league_game::transfer(world, me, league::count()));
    let mut table = |world: &mut World, kind| ann.ask(world, kind, 9, Msg::default()).sub(fields::LEAGUE).clone();
    let (own, kings) = (table(&mut world, 54), table(&mut world, 81));
    assert_eq!((own.text(3), kings.text(3)), (league::league(world.accounts[&ann.id].league_number()).id.as_str(), league::league(league::count()).id.as_str()));
    let points: Vec<i64> = kings.msgs(1).filter_map(|row| row.int(5)).collect();
    assert!(points.len() > 1 && points.is_sorted_by(|a, b| a >= b) && !kings.msgs(1).any(|row| row.sub(1).text(1) == ann.id));
}

/// A new league comes together with the player's record, not in the middle of it: otherwise the new neighbours sit under the old name.
#[test]
fn a_new_league_never_shows_under_the_old_name() {
    let mut world = world(60);
    let mut ann = Phone::grown(&mut world, "Ann", 4, &[500, 400, 300]);
    ann.login(&mut world);
    let league = |phone: &mut Phone, world: &mut World| phone.ask(world, 54, 9, Msg::default()).sub(fields::LEAGUE).text(3).to_owned();
    let known = ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).text(39).to_owned();
    let old = league(&mut ann, &mut world);
    assert_eq!(known, old);
    ann.me(&mut world).gems[0].value = league::goal(1, 0.0).unwrap();
    assert_eq!(league(&mut ann, &mut world), old); // the game has not re-read the record yet
    assert!(ann.ask(&mut world, 8, 14, Msg::default()).flag(fields::FRESH));
    let user = ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).clone();
    assert!(user.text(39) != old && user.msgs(26).any(|note| note.int(2) == Some(49)));
    assert_eq!(league(&mut ann, &mut world), user.text(39));
    assert!(!ann.ask(&mut world, 8, 14, Msg::default()).flag(fields::FRESH));
    // The rating is enough for three leagues at once: the player is in the last one at once, and the rewards for all passed ones are in one window
    let me = ann.me(&mut world);
    let number = me.league_number();
    me.parcels.clear();
    me.gems[0].value = me.league_goal(number + 2).unwrap();
    let prizes = (number..number + 3).map(|passed| league::prize(passed, 1)).fold((0, 0), |sum, one| (sum.0 + one.gold, sum.1 + one.orbs));
    let user = ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).clone();
    let windows: Vec<_> = user.msgs(26).filter(|note| note.int(2) == Some(49)).map(|note| note.msgs(3).next().unwrap().sub(2).clone()).collect();
    assert_eq!((ann.me(&mut world).league_number(), windows.len()), (number + 3, 1));
    assert_eq!((windows[0].int(1).unwrap(), windows[0].int(2).unwrap()), prizes);
}

#[test]
fn god_leagues_count_what_was_earned_this_season() {
    let mut world = world(0);
    let (ann, bob) = (Phone::grown(&mut world, "Ann", 4, &[9_000_000]), Phone::grown(&mut world, "Bob", 4, &[5_000_000]));
    for phone in [&ann, &bob] {
        world.with(&phone.id, |world, me| league_game::transfer(world, me, league::BY_GROWTH));
    }
    let above = |world: &World, one: &Phone, other: &Phone| league_game::place(world, &world.accounts[&one.id]) < league_game::place(world, &world.accounts[&other.id]);
    bob.me(&mut world).gems[0].value += 2_000_000;
    ann.me(&mut world).gems[0].value += 1_000_000;
    assert!(above(&world, &bob, &ann), "Ann has more gems, but Bob gained more during the season");
    // Everyone starts a season from zero, bots too
    let table = league_game::table_of(&world, &world.accounts[&ann.id]);
    assert!(world.bots().filter(|bot| league_game::table_of(&world, bot) == table).all(|bot| bot.league_points() == 0));
    for phone in [&ann, &bob] {
        world.with(&phone.id, |world, me| league_game::transfer(world, me, league::BY_GROWTH - 1));
    }
    assert!(above(&world, &ann, &bob), "lower down the gems themselves count");
}

#[test]
fn upper_leagues_are_worth_fighting_for() {
    let mut world = world(100);
    let phone = Phone::grown(&mut world, "Thief", 4, &[60_000, 60_000, 60_000]);
    phone.me(&mut world).league = Some(crate::account::League { number: 4, season: 4, started: now(), ends: now() + 3.0 * DAY, from: 0, last: Some(3), table: None });
    world.with(&phone.id, league_game::settle);
    phone.off(&mut world);
    let (start, table) = (now(), phone.me(&mut world).league.as_ref().unwrap().table.unwrap());
    let ratings = |world: &World| {
        let mut all: Vec<i64> = world.tables[&table].members.iter().filter(|id| **id != phone.id).map(|id| world.accounts[id].rating()).collect();
        all.sort_unstable_by_key(|rating| -rating);
        all
    };
    let before = ratings(&world);
    println!("{before:?}");
    assert!(before[0] < league::goal(4, now() + 3.0 * DAY).unwrap() && before[league::SIZE - 2] >= league::least(4), "{before:?}");
    for hour in 1..71 {
        while bots::advance(&mut world, start + f64::from(hour) * HOUR) {}
    }
    println!("{:?}", ratings(&world));
}

/// Bots are the same players: each has their own place at the table, their own seasons and promotions, whether a person is around or not.
#[test]
fn every_bot_has_a_seat_and_seasons_go_on_without_people() {
    let mut world = world(100);
    let ann = Phone::grown(&mut world, "Ann", 4, &[60_000, 60_000, 60_000]);
    world.with(&ann.id, |world, me| league_game::transfer(world, me, 5));
    while bots::advance(&mut world, now() + 1.0) {}
    let last = league::count();
    world.with(&ann.id, |world, me| league_game::transfer(world, me, last));
    let seated = |world: &World| {
        let mut seats: Vec<&Id> = world.tables.values().flat_map(|table| &table.members).collect();
        seats.sort_unstable();
        assert!(seats.windows(2).all(|pair| pair[0] != pair[1]), "nobody holds two places");
        assert!(world.tables.iter().all(|(id, table)| (1..=league::SIZE).contains(&table.members.len()) && table.members.iter().all(|one| {
            let league = world.accounts[one].league.as_ref().unwrap();
            (league.table, league.number, league.ends) == (Some(*id), table.league, table.ends)
        })));
        assert!(world.bots().all(|bot| seats.binary_search(&&bot.id).is_ok()));
    };
    seated(&world);
    let top = league_game::table_of(&world, &world.accounts[&ann.id]).unwrap();
    assert_eq!(world.tables[&top].members.len(), league::SIZE);
    // The person left for good, and the King of Kings table plays on
    crate::game::login::delete(&mut world, &ann.id);
    assert_eq!((world.tables[&top].league, world.tables[&top].members.len()), (last, league::SIZE - 1));
    let (before, ends) = (world.bots().map(|bot| (bot.id.clone(), bot.league_number())).collect::<BTreeMap<_, _>>(), world.tables.values().map(|table| table.ends).fold(0.0, f64::max));
    clock::at(ends + 1.0, || league_game::close_due(&mut world));
    seated(&world);
    assert!(crate::game::throne::king(&world).is_some_and(Account::is_bot), "the best bot of the last league is the King of Kings");
    let moved = |wanted: fn(i64, i64) -> bool| world.bots().filter(|bot| before.get(&bot.id).is_some_and(|was| wanted(*was, bot.league_number()))).count();
    let (up, down, all) = (moved(|was, is| is == was + 1), moved(|was, is| is == was - 1), before.len());
    assert!((all / 10..all * 2 / 3).contains(&up) && (1..=8).contains(&down), "up {up}, down {down} of {all}");
}

#[test]
fn a_seat_at_a_half_empty_table_counts_like_one_at_a_full_table() {
    world(0);
    let steps = |members: usize| (1..=members).map(|place| league::prize(5, league_game::full_place(place, members)).step).sum::<i64>();
    assert_eq!((1..=league::SIZE).map(|place| league_game::full_place(place, league::SIZE)).collect::<Vec<_>>(), (1..=league::SIZE).collect::<Vec<_>>());
    assert_eq!((steps(25), steps(12), steps(6), steps(1)), (4, 2, 1, 0));
}
