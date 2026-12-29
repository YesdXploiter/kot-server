//! A raid from the door to the defence log.

use super::*;

/// Every attempt in the replay ends as recorded: with death, at the chest or with nothing, if the thief got stuck and left.
fn replay_is_true(me: &Account) {
    let entry = me.log.last().unwrap();
    let mut place = crate::rules::dungeon::parse(&crate::rules::dungeon::unpack(&entry.dungeon));
    entry.off.iter().for_each(|number| place.objects[*number as usize] = vec![0]);
    let gang = entry.potions.iter().any(|name| name == totem::GANG_POTION);
    for (n, way) in entry.ways.iter().enumerate() {
        let way: Vec<i32> = way.iter().map(|pause| *pause as i32).collect();
        let end = if gang { sim::replay_gang(&place, &way) } else { sim::replay(&place, &way) }.end;
        let died = matches!(end, sim::End::Died(_));
        assert_eq!((died, end == sim::End::Won), ((n as i64) < entry.deaths, n as i64 >= entry.deaths && entry.stars > 0), "attempt {n}: {end:?}");
    }
}

#[test]
fn rivals_never_show_more_gems_than_their_totem_has_eyes() {
    let mut world = world(0);
    let mut most = [0; 5];
    for n in 0..300 {
        let id = bots::create(&mut world, None, 300 + n * 200, 1 + n / 40, 2);
        let met = raid::look(&world.accounts[&id]);
        let most = &mut most[met.index.min(4) as usize];
        *most = met.gems.iter().map(|gem| gem.socket + 1).max().unwrap_or(0).max(*most);
    }
    assert!(most[0] <= 1 && most[1..] == [2, 2, 3, 3], "{most:?}"); // with the first totem bots rarely get caught
}

#[test]
fn friend_robs_friend() {
    let mut world = world(0);
    let (victim, mut thief) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    let refused = thief.ask(&mut world, 12, 13, msg! { 1 => &victim.id, 2 => 1 });
    assert!(!refused.sub(fields::ATTACK).flag(1) || matches!(thief.me(&mut world).raid.as_ref().unwrap().target, Target::Lesson));
    victim.off(&mut world);
    let result = thief.rob(&mut world, &victim.id, true).sub(fields::RAID_RESULT).clone();
    assert!(result.sub(2).msgs(3).next().unwrap().sub(2).int(1).unwrap() > 1500);
    // While the thief is at the wheel, the owner is not let in; then she sees the log, the replay and the shield
    let mut victim = victim;
    assert_eq!(victim.login(&mut world).sub(fields::LOGIN).int(1), Some(1));
    clock::at(now() + 120.0, || {
        let info = victim.login(&mut world).sub(5).clone();
        assert!(info.int(5).unwrap() > 1800, "shield {:?}", info.int(5));
        assert!(info.sub(4).int(1).unwrap() < 10_000);
        let raids = victim.ask(&mut world, 5, 6, Msg::default()).sub(fields::NEW_RAIDS).clone();
        assert_eq!(raids.msgs(2).next().unwrap().text(1), "Bob");
        // The "Your dungeon was raided by:" window holds only four, and those who stole a gem come first in it
        let me = victim.me(&mut world);
        let raid = me.log.last().unwrap().clone();
        me.log.extend((1..=6).map(|n| LogEntry { n: raid.n + n, name: format!("Thief {n}"), theft: Some("theft".to_owned()).filter(|_| n == 2), ..raid.clone() }));
        let raids = victim.ask(&mut world, 5, 6, Msg::default()).sub(fields::NEW_RAIDS).clone();
        assert_eq!(raids.msgs(2).map(|one| one.text(1).to_owned()).collect::<Vec<_>>(), ["Thief 2", "Thief 6", "Thief 5", "Thief 4"]);
        assert_eq!(victim.ask(&mut world, 5, 6, Msg::default()).sub(fields::NEW_RAIDS).msgs(2).count(), 0);
        victim.me(&mut world).log.truncate(1);
        let row = victim.ask(&mut world, 25, 14, Msg::default()).sub(fields::LOG).msgs(1).next().unwrap().clone();
        assert_eq!((row.text(25), row.int(7), row.flag(11)), (thief.id.as_str(), Some(1), true));
        let replay = victim.ask(&mut world, 24, 26, msg! { 1 => row.int(1).unwrap() }).sub(fields::REPLAY).clone();
        assert_eq!(replay.msgs(2).count(), 2);
    });
    // Under a shield one cannot be robbed a second time
    victim.off(&mut world);
    assert_eq!(world.refusal(&world.accounts[&victim.id], &world.accounts[&thief.id]), Some(raids::UNDER_SHIELD));
}

#[test]
fn refilled_picks_cost_orbs_and_flawless_raid_returns_them_all() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 2, &[500, 400]);
    let most = {
        let me = ann.me(&mut world);
        me.orbs = castle::REFILL_PRICE;
        me.set_picks(1);
        me.castle_value(castle::PICKS_MOST)
    };
    let refill = |ann: &mut Phone, world: &mut World| ann.ask(world, 21, 14, Msg::default()).has(fields::ERROR);
    assert!(!refill(&mut ann, &mut world));
    assert_eq!((ann.me(&mut world).orbs, ann.me(&mut world).picks()), (0, most));
    ann.me(&mut world).set_picks(1);
    refill(&mut ann, &mut world); // no orbs left
    assert_eq!(ann.me(&mut world).picks(), 1);
}

/// The limit applies only to what accumulated by itself. What was given as a present the game gets separately and spends first.
#[test]
fn gifted_picks_stay_above_the_limit() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 2, &[]);
    let me = ann.me(&mut world);
    let most = me.castle_value(castle::PICKS_MOST);
    me.set_picks(most - 2);
    me.add_picks(5);
    assert_eq!((me.picks(), me.spare_picks), (most + 3, 3));
    let me = me.clone();
    assert_eq!(clock::at(now() + DAY, || me.picks()), most + 3); // no more accumulates by itself
    let info = ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).clone();
    assert_eq!((info.sub(8).int(1), info.int(60)), (Some(most), Some(3)));
    let me = ann.me(&mut world);
    me.spend_picks(4);
    assert_eq!((me.picks(), me.spare_picks), (most - 1, 0));
}

#[test]
fn search_removes_own_shield() {
    let mut world = world(0);
    let (_victim, mut thief) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    thief.me(&mut world).shield = now() + DAY;
    thief.ask(&mut world, 6, 8, Msg::default());
    assert_eq!(thief.me(&mut world).shield, 0.0, "the client no longer shows it either");
}

#[test]
fn attack_removes_own_shield_and_failed_raid_gives_one() {
    let mut world = world(0);
    let (victim, mut thief) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    victim.off(&mut world);
    thief.me(&mut world).shield = now() + DAY;
    thief.rob(&mut world, &victim.id, false);
    assert_eq!(thief.me(&mut world).shield, 0.0);
    let house = victim.me(&mut world);
    assert_eq!((house.log.len(), house.log[0].stars, house.gold, house.skulls.as_ref().unwrap().count), (1, 0, 10_000, 1));
    assert!(house.siege.is_none() && house.shield > now() + raids::SHIELD - 5.0);
}

/// Left a locked lock or exited the dungeon: the dungeon is free at once, no need to wait.
#[test]
fn a_thief_who_leaves_frees_the_house_at_once() {
    let mut world = world(0);
    let (victim, mut thief) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    victim.off(&mut world);
    let start = |thief: &mut Phone, world: &mut World| {
        world.with(&thief.id, |world, me| raid::meet(world, me, &victim.id, 0));
        thief.ask(world, 12, 13, msg! { 1 => &victim.id, 2 => 1 });
        thief.ask(world, 16, 17, Msg::default());
        assert!(victim.me(world).siege.is_some());
    };
    start(&mut thief, &mut world);
    thief.ask(&mut world, 17, 14, Msg::default());
    assert!(victim.me(&mut world).siege.is_none() && victim.me(&mut world).log.is_empty() && thief.me(&mut world).raid.is_none());
    start(&mut thief, &mut world);
    thief.ask(&mut world, 51, 14, Msg::default());
    assert!(victim.me(&mut world).siege.is_some(), "the run is not over yet");
    thief.ask(&mut world, 3, 12, msg! { 3 => true, 4 => 0, 5 => 40 });
    assert!(victim.me(&mut world).siege.is_some(), "spins the roulette");
    thief.ask(&mut world, 51, 14, Msg::default());
    assert!(victim.me(&mut world).siege.is_none() && victim.me(&mut world).log.len() == 1);
}

#[test]
fn won_gem_finds_a_place_in_a_full_storage() {
    let mut world = world(0);
    let phone = Phone::grown(&mut world, "Thief", 3, &[]);
    let me = phone.me(&mut world);
    let cells = me.cell_count();
    me.gems = (0..cells).map(|slot| Gem { slot, value: 1_000 + slot * 100, colour: 1 }).collect();
    let sockets = me.totem_spec().sockets;
    assert!(sockets > 1);
    let first = store(me, 5_000, 2); // the sockets are empty: into the totem
    assert_eq!((first.slot, me.gems.len() as i64), (cells, cells + 1));
    for _ in 1..sockets {
        store(me, 5_000, 2);
    }
    let purse = me.gold;
    (me.totem.broken, me.gems.last_mut().unwrap().slot) = ((0..7).collect(), 100);
    assert_eq!(store(me, 10, 2).slot, -1, "no gems go into a destroyed totem");
    (me.totem.broken, me.gems.last_mut().unwrap().slot, me.gold) = (vec![], cells + sockets - 1, purse);
    let next = store(me, 7_000, 3); // and it is taken there too: in place of the weakest
    assert_eq!((next.slot, me.gems.len() as i64, me.gold - purse), (0, cells + sockets, sell_price(1_000)));
    assert_eq!(store(me, 10, 3).slot, -1); // it is itself the weakest of all
    assert!(me.gems.len() as i64 == cells + sockets && !me.gems.iter().any(|gem| gem.value == 10));
}

/// The preview promises the same chance the wheel is then spun with: the game multiplies it by the share of stars.
#[test]
fn preview_shows_the_chance_of_the_roulette() {
    let mut world = world(0);
    let (victim, thief) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    for steps in [1, 12, 25] {
        crate::game::throne::reach(thief.me(&mut world), steps);
        let met = raid::face(&world.accounts[&thief.id], &world.accounts[&victim.id]);
        let shown = raid::met_message(&world, &world.accounts[&thief.id], &met).real(17).unwrap();
        for stars in 1..=3 {
            let seen = (shown * raids::star_share(stars)).clamp(raids::CHANCE_LEAST, raids::CHANCE_MOST);
            assert!((raid::odds(thief.me(&mut world), &met, stars).1 - seen).abs() < 1e-6, "{steps} {stars}");
        }
    }
}

#[test]
fn full_storage_does_not_hide_the_roulette() {
    let mut world = world(0);
    let (victim, mut thief) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    victim.off(&mut world);
    let me = thief.me(&mut world);
    me.gems = (0..me.cell_count() + me.totem_spec().sockets).map(|slot| Gem { slot, value: 100 + slot, colour: 1 }).collect();
    let house = victim.id.clone();
    let won = thief.rob(&mut world, &house, true).sub(fields::RAID_RESULT).clone();
    assert_eq!((won.msgs(3).count(), won.int(6).is_some()), (2, true));
}

#[test]
fn unfinished_raid_shows_the_way_and_shields_the_house() {
    let mut world = world(0);
    let (victim, mut thief) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    victim.off(&mut world);
    let house = victim.id.clone();
    let lost = thief.rob(&mut world, &house, false).sub(fields::RAID_RESULT).clone();
    let way = crate::game::home::current(&world.accounts[&house]).1;
    assert_eq!((lost.sub(11).ints(1), way.is_empty()), (way, false));
    // The game was closed in the middle of a run: for the owner it is the same as a failed attack
    victim.me(&mut world).shield = 0.0;
    world.with(&thief.id, |world, me| raid::meet(world, me, &house, 0));
    thief.ask(&mut world, 12, 13, msg! { 1 => &house, 2 => 1 });
    thief.ask(&mut world, 16, 17, Msg::default());
    assert!(victim.me(&mut world).siege.is_some());
    thief.login(&mut world);
    let house = victim.me(&mut world);
    assert!(house.siege.is_none() && house.shield > now() && house.log.len() == 2);
}

#[test]
fn stolen_gem_is_logged_and_can_be_returned() {
    let mut world = world(0);
    let (mut victim, mut thief) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    victim.off(&mut world);
    thief.me(&mut world).orbs = 1_000_000;
    let house = victim.id.clone();
    thief.rob(&mut world, &house, true);
    for _ in 0..500 {
        if thief.me(&mut world).raid.as_ref().unwrap().gem.is_some() {
            break;
        }
        thief.me(&mut world).orbs = 1_000_000;
        thief.ask(&mut world, 3, 12, msg! { 1 => &house, 3 => true, 4 => 0, 5 => 60 });
    }
    let owner = victim.me(&mut world);
    assert_eq!((owner.gems.len(), owner.thefts.len(), owner.log.len(), ritual::runs(owner)), (1, 1, 1, false));
    assert_eq!(owner.log[0].theft.as_ref(), Some(&owner.thefts[0].id));
    assert!((owner.shield - now() - raids::SHIELD).abs() < 60.0);
    let theft = owner.thefts[0].id.clone();
    clock::at(now() + 120.0, || {
        victim.login(&mut world);
        let place = victim.ask(&mut world, 73, 72, msg! { 1 => &theft }).sub(fields::RIVAL).clone();
        // A one-eyed totem with one gem, although the thief has more eyes; gold in the chest
        assert_eq!((place.text(7), place.msgs(13).count(), place.int(16), place.int(21)), ("Bob", 1, Some(1), Some(0)));
        assert!(world.accounts[&thief.id].totem_spec().sockets > 1);
        let (chest, purse, rich) = (place.int(2).unwrap(), victim.me(&mut world).gold, world.accounts[&thief.id].gold);
        assert!(chest > 0);
        victim.ask(&mut world, 12, 13, msg! { 1 => &theft, 2 => 5 });
        let bag = victim.ask(&mut world, 4, 73, msg! { 3 => true, 4 => 0, 5 => 60 }).sub(fields::RAID_RESULT).sub(2).msgs(3).next().unwrap().clone();
        assert_eq!((bag.sub(2).int(1), victim.me(&mut world).gold - purse), (Some(chest), chest));
        assert_eq!(world.accounts[&thief.id].gold, rich); // the thief lost nothing
        assert!(victim.me(&mut world).thefts[0].tried);
    });
}

#[test]
fn ordered_raid_ends_as_ordered() {
    let mut world = world(40);
    let phone = Phone::grown(&mut world, "Thief", 2, &[500, 400]);
    phone.off(&mut world);
    world.with(&phone.id, |world, me| bots::orders::order(world, me, None, Wish { won: Some(true), gem: GemWish::Take, ..Wish::default() })).unwrap().unwrap();
    for _ in 0..8 {
        if phone.me(&mut world).order.as_ref().is_some_and(|order| order.ready.is_some()) {
            break;
        }
        let task = bots::orders::next_rehearsal(&mut world).unwrap();
        let runs = task.play();
        task.finish(&mut world, runs);
    }
    bots::orders::obey(&mut world);
    let until = phone.me(&mut world).siege.as_ref().unwrap().until;
    while bots::advance(&mut world, until + 1.0) {}
    let me = phone.me(&mut world);
    assert!(me.siege.is_none());
    assert_eq!((me.log.len(), me.thefts.len(), me.relogin), (1, 1, true));
    assert!(me.log[0].stars > 0);
}

#[test]
fn raid_goes_as_the_host_wants() {
    let mut world = world(40);
    let phone = Phone::grown(&mut world, "Thief", 2, &[500, 400]);
    phone.off(&mut world);
    let bot = world.bots().next().unwrap().id.clone();
    let (server, folder) = server(world, "wish");
    let ask = |args: Value| commands::run(&server, "raid", &commands::Args(args.as_object().unwrap().clone()));
    for (args, why) in [
        (json!({"account": phone.id, "deaths": 7}), "Deaths"), (json!({"account": phone.id, "minutes": 0}), "Minutes"),
        (json!({"account": phone.id, "potions": ["wine"]}), "There is no potion"), (json!({"account": phone.id, "deaths": 0, "outcome": "fail"}), "can't be failed"),
    ] {
        assert!(ask(args).unwrap_err().contains(why), "{why}");
    }
    for (args, won, deaths, potions) in [
        (json!({"deaths": 0, "minutes": 7, "tries": 2, "potions": []}), true, 0, 0),
        (json!({"outcome": "win", "deaths": 2, "potions": ["boost_disable_trap", "boost_gold"]}), true, 2, 2),
        (json!({"outcome": "fail", "deaths": 1, "potions": ["boost_clones"]}), false, 1, 1),
    ] {
        for house in [&phone.id, &bot] {
            let mut order = args.clone();
            order["account"] = json!(house);
            server.world().edit(house).unwrap().siege = None;
            ask(order).unwrap();
            while let Some(task) = Some(()).filter(|_| server.world().accounts[house].order.as_ref().is_some_and(|order| order.ready.is_none()))
                .and_then(|_| bots::orders::next_rehearsal(&mut server.world())) {
                let played = task.play();
                task.finish(&mut server.world(), played);
            }
            let mut world = server.world();
            bots::orders::obey(&mut world);
            let siege = world.accounts[house].siege.clone().unwrap();
            if let Some(minutes) = args.get("minutes") {
                assert_eq!((siege.until - siege.at).round(), minutes.as_f64().unwrap() * 60.0);
            }
            clock::at(siege.until, || world.with(house, |world, me| raid::finish_siege(world, me, false)));
            let entry = world.accounts[house].log.last().unwrap().clone();
            assert_eq!((entry.stars > 0, entry.deaths, entry.potions.len()), (won, deaths, potions), "{args}");
            replay_is_true(&world.accounts[house]);
        }
    }
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn bot_can_be_sent_to_rob_a_bot() {
    let mut world = world(0);
    bots::create::add(&mut world, 5, &[1]);
    let ids: Vec<Id> = world.bots().map(|bot| bot.id.clone()).collect();
    let (house, thief) = (&ids[0], &ids[1]);
    let send = |world: &mut World, won| {
        world.edit(house).unwrap().gold = 5_000;
        world.with(house, |world, me| bots::orders::order(world, me, Some(thief.clone()), Wish { won: Some(won), gem: GemWish::Leave, ..Wish::default() })).unwrap().unwrap();
        world.accounts[house].siege.as_ref().unwrap().until
    };
    // An interrupted raid changes nothing
    world.edit(house).unwrap().shield = 0.0;
    let before = (world.accounts[thief].gold, world.accounts[house].log.len());
    send(&mut world, true);
    world.edit(house).unwrap().siege = None;
    assert_eq!((world.accounts[house].gold, world.accounts[thief].gold, world.accounts[house].log.len()), (5_000, before.0, before.1));
    for won in [false, true] {
        let until = send(&mut world, won);
        assert!(until > now() && until < now() + raids::LOCK_LIMIT);
        assert!(!world.online(&world.accounts[house]) && world.online(&world.accounts[thief]));
        clock::at(until, || world.with(house, |world, me| raid::finish_siege(world, me, false)));
        let me = &world.accounts[house];
        assert_eq!((me.gold < 5_000, me.shield > until, me.siege.is_none()), (won, true, true));
        let entry = me.log.last().unwrap();
        assert_eq!((&entry.thief, entry.stars > 0, me.relogin), (thief, won, true)); // a bot has the same log as a person
    }
    // The end comes by itself, even if the owner does not log in for a long time
    let until = send(&mut world, true);
    bots::plan(&mut world, house, until + DAY);
    while bots::advance(&mut world, until + 1.0) {}
    assert!(world.accounts[house].siege.is_none() && world.accounts[house].gold < 5_000);
}

/// Revenge: a gem worth more than 50 000 reaches the thief as a ten-thousand one, and the owner loses it entirely.
#[test]
fn revenge_brings_a_smaller_gem() {
    let mut world = world(0);
    let phone = Phone::grown(&mut world, "Thief", 6, &[60_000, 400, 300]);
    let me = phone.me(&mut world);
    assert!(me.ritual.is_none(), "the first levels must not have such a gem in a ritual");
    me.level = 10;
    assert!(ritual::begin(me));
    let mut met = raid::look(me);
    assert_eq!(met.shown().iter().map(|stone| stone.value).collect::<Vec<_>>(), [60_000, 400, 300]);
    met.revenge = true;
    assert_eq!(met.shown().iter().map(|stone| stone.value).collect::<Vec<_>>(), [10_000, 400, 300]);
    assert_eq!(met.gems[0].value, 60_000);
}

#[test]
fn friend_returns_the_gem_its_owner_could_not() {
    let mut world = world(0);
    let (mut ann, mut bob) = (Phone::grown(&mut world, "Ann", 2, &[500]), Phone::grown(&mut world, "Bob", 2, &[]));
    let thief = Phone::grown(&mut world, "Thief", 2, &[]);
    friends_of(&mut ann, &mut world, 2, &bob.id);
    friends_of(&mut bob, &mut world, 4, &ann.id);
    let stolen = Theft { id: "theft7".into(), value: 700, colour: 3, at: now() - 60.0, thief: Some(thief.id.clone()), ..Theft::default() };
    ann.me(&mut world).thefts.push(stolen);
    let help = |phone: &mut Phone, world: &mut World| {
        phone.ask(world, 71, 71, Msg::default()).sub(fields::HELP).msgs(1).cloned().collect::<Vec<_>>()
    };
    assert!(help(&mut bob, &mut world).is_empty()); // the owner has not tried herself yet
    ann.me(&mut world).thefts[0].tried = true;
    let row = help(&mut bob, &mut world)[0].clone();
    assert_eq!((row.sub(2).text(1), row.sub(4).int(1), row.flag(8)), (ann.id.as_str(), Some(700), true));
    assert!(!help(&mut ann, &mut world)[0].flag(8));
    // Goes to the thief and spins the wheel until the gem comes up
    let name = row.text(1).to_owned();
    let place = bob.ask(&mut world, 73, 72, msg! { 1 => &name, 2 => &ann.id }).sub(fields::RIVAL).clone();
    assert_eq!((place.text(7), place.msgs(13).count()), ("Thief", 1));
    bob.ask(&mut world, 12, 13, msg! { 1 => &name, 2 => 4 });
    for _ in 0..500 {
        bob.me(&mut world).orbs = 1_000_000;
        bob.ask(&mut world, 4, 73, msg! { 3 => true, 4 => 0, 5 => 60 });
        if bob.me(&mut world).raid.is_none() {
            break;
        }
    }
    assert!(bob.me(&mut world).gems.is_empty());
    let owner = ann.me(&mut world);
    assert!(owner.gems.iter().any(|gem| (gem.value, gem.colour) == (700, 3) && gem.slot < totem::STORAGE));
    assert_eq!((owner.thefts[0].saver.as_ref(), owner.thefts[0].helpers.as_slice()), (Some(&bob.id), &[bob.id.clone()][..]));
    let info = ann.login(&mut world).sub(5).clone();
    let note = info.msgs(26).find(|note| note.int(2) == Some(19)).expect("the window about a retrieved gem").clone();
    assert_eq!(note.text(17), "Bob");
    ann.ask(&mut world, 39, 41, msg! { 1 => note.text(1) });
    assert_eq!(ann.me(&mut world).gems.len(), 2);
    let row = help(&mut bob, &mut world)[0].clone();
    assert_eq!((row.sub(6).text(2), row.flag(8), row.msgs(7).count()), ("Bob", false, 0)); // the rescuer is not among those who failed
    assert_eq!(row.sub(6).get(3), None, "without a guild there is a face instead of a crest");
    assert_eq!(bob.login(&mut world).sub(5).int(85), Some(1)); // a gem returned to a friend is seen in the profile too
    bob.me(&mut world).gold = 300_000;
    bob.me(&mut world).league = Some(crate::account::League { number: 2, season: 2, started: now(), ends: now() + DAY, from: 0, last: None, table: None });
    world.with(&bob.id, |world, me| guild::found(world, me, "Owls", 7, 0, "ru")).unwrap().unwrap();
    assert_eq!(help(&mut bob, &mut world)[0].sub(6).int(3), Some(7));
    // And in the retrieval window there is an emblem instead of a face
    let of = world.banner_of(&bob.id);
    let saver = world.accounts[&bob.id].clone();
    let owner = ann.me(&mut world);
    owner.thefts.push(Theft { id: "theft8".into(), value: 100, colour: 1, ..Theft::default() });
    theft::give_back(owner, "theft8", theft::Saver::Friend(&saver, of), 0);
    let info = ann.login(&mut world).sub(5).clone();
    assert_eq!(info.msgs(26).find(|note| note.text(1) == "returned-theft8").unwrap().sub(15).int(2), Some(7));
}

/// Defence log: it shows with what chance the gem was stolen, and a returned one can no longer be gone after.
#[test]
fn defence_log_shows_the_chance_and_forgets_a_returned_gem() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 4, &[500, 400, 300]);
    let thief = bots::create(&mut world, None, 900, 5, 2);
    let me = ann.me(&mut world);
    me.siege = Some(crate::account::Siege { thief, name: "Thief".into(), at: now() - 60.0, until: now() - 1.0, picks: 3, gem: GemWish::Take,
        run: Some(Run { won: true, health: 30, ticks: vec![900], ways: vec![vec![5]], ..Run::default() }) });
    let row = |phone: &mut Phone, world: &mut World| {
        phone.login(world);
        phone.ask(world, 25, 9, Msg::default()).sub(fields::LOG).msgs(1).next().unwrap().clone()
    };
    let shown = row(&mut ann, &mut world);
    let chance = if let Some(crate::proto::Value::Real(chance)) = shown.get(20) { *chance } else { 0.0 };
    assert!((0.05..1.0).contains(&chance), "{chance}");
    assert_eq!((shown.flag(9), shown.int(18)), (true, Some(5)));
    ann.me(&mut world).thefts[0].returned = true;
    // The "Retrieve" button disappears at once: a fresh log comes with the result of the trip too
    let help = ann.ask(&mut world, 71, 9, Msg::default());
    let shown = help.sub(fields::LOG).msgs(1).next().unwrap();
    assert_eq!((shown.flag(9), shown.int(18), shown.get(24)), (false, Some(0), None));
    // The same with "Revenge"
    ann.me(&mut world).log[0].theft = None;
    assert_eq!(row(&mut ann, &mut world).int(18), Some(3));
    ann.me(&mut world).log[0].avenged = true;
    assert_eq!(row(&mut ann, &mut world).int(18), Some(0));
}
