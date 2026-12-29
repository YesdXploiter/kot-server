//! The server owner's control panel: edits, conflicts with the game, order on the server.

use super::*;

const MAINTENANCE: Option<i64> = Some(1000);

/// The server may be cut off at any second: both sides have the same thing on disk.
#[test]
fn deed_is_saved_with_everyone_it_touches() {
    let mut world = world(1);
    let phone = Phone::grown(&mut world, "Thief", 2, &[500]);
    let bot = world.bots().next().unwrap().id.clone();
    let (server, folder) = server(world, "deed");
    server.save().unwrap();
    commands::run(&server, "friend", &commands::Args(json!({"account": phone.id, "who": bot}).as_object().unwrap().clone())).unwrap();
    let saved = Store::open(&folder).unwrap().load().unwrap();
    assert!(saved.accounts[&phone.id].friends.contains_key(&bot) && saved.accounts[&bot].friends.contains_key(&phone.id));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn saved_change_disconnects_the_player_who_then_sees_it() {
    let mut world = world(0);
    let mut phone = Phone::grown(&mut world, "Thief", 2, &[500, 400]);
    let (server, folder) = server(world, "save");
    let mut panel = Panel { server: &server, account: phone.id.clone(), seen: Default::default() };
    panel.look();
    let gems = json!([{"slot": 0, "value": 900, "colour": 2}, {"slot": 9, "value": 500, "colour": 1}, {"slot": 10, "value": 400, "colour": 1}]);
    assert!(matches!(panel.save(json!({"gold": 777, "gems": gems, "shield": 2}), false), Outcome::Saved(_)));
    let world = &mut *server.world();
    // The old connection does nothing until the game logs in again
    let refused = phone.ask(world, 27, 28, msg! { 1 => totem::GOLD_POTION });
    assert_eq!((refused.sub(fields::ERROR).int(1), world.accounts[&phone.id].orbs), (MAINTENANCE, rules::START_ORBS));
    let info = phone.login(world).sub(5).clone();
    assert_eq!((info.sub(4).int(1), info.sub(15).msgs(2).count()), (Some(777), 3));
    let _ = std::fs::remove_dir_all(folder);
}

/// An edit that only adds things reaches an online player as a gift, and anything else disconnects them.
#[test]
fn added_things_come_as_presents_without_disconnecting() {
    let mut world = world(0);
    let mut phone = Phone::grown(&mut world, "Thief", 2, &[500]);
    phone.login(&mut world);
    phone.me(&mut world).parcels.clear();
    let mine = Gem { slot: 0, value: 300, colour: 1 };
    phone.me(&mut world).gems.push(mine.clone());
    phone.me(&mut world).spells.levels.insert("PERMANENT_MAZE_BONUS".into(), 25);
    let (server, folder) = server(world, "presents");
    let mut panel = Panel { server: &server, account: phone.id.clone(), seen: Default::default() };
    panel.look();
    let before = server.world().accounts[&phone.id].clone();
    let suit = rules::rules().costumes.iter().find(|one| !before.costumes.contains(&one.id)).unwrap().id.clone();
    let gems: Vec<_> = before.gems.iter().map(|gem| json!({"slot": gem.slot, "value": gem.value, "colour": gem.colour})).chain([json!({"slot": 3, "value": 900, "colour": 2})]).collect();
    let costumes: Vec<&String> = before.costumes.iter().chain([&suit]).collect();
    let set = json!({"gold": before.gold + 5, "orbs": before.orbs, "picks": before.picks() + 2, "glory": 7, "potions": {"boost_slowmo": 3}, "artifacts": {"1": 4}, "costumes": costumes, "gems": gems,
        "spells": {"TEMPORARY_STEAL_CHANCE": 2}, "boosts": {"PERMANENT_MAZE_BONUS": 3}});
    server.world().accounts.get_mut(&phone.id).unwrap().gold += 1; // gold trickled in while it was being typed: that does not get in the gift's way
    assert!(matches!(panel.save(set, false), Outcome::Saved(_)));
    {
        let world = &mut *server.world();
        let notes: Vec<String> = world.accounts[&phone.id].parcels.iter().map(|note| note.id.clone()).collect();
        assert_eq!((notes.len(), world.accounts[&phone.id].gold), (2, before.gold + 1));
        // The costume gets its own window, the rest comes in one letter: whatever has no picture in it gets a line
        let shown = phone.ask(world, 38, 14, Msg::default()).sub(fields::USER).clone();
        assert_eq!(shown.msgs(26).filter(|note| notes.contains(&note.text(1).to_owned())).map(|note| note.int(2)).collect::<Vec<_>>(), [Some(24), Some(20)]);
        let letter = shown.msgs(26).find(|note| note.int(2) == Some(20) && notes.contains(&note.text(1).to_owned())).unwrap();
        let inside = letter.msgs(3).next().unwrap();
        assert_eq!((inside.sub(2).int(1), inside.sub(2).int(6), inside.msgs(4).count(), inside.msgs(5).count(), inside.int(12)), (Some(4), Some(7), 1, 1, Some(2)));
        assert!(letter.text(19).contains("SPELL_NAME_STEAL_CHANCE\" for 2 h"), "{}", letter.text(19));
        let fresh: usize = notes.iter().map(|note| phone.ask(world, 39, 41, msg! { 1 => note }).sub(fields::CLAIM).msgs(4).count()).sum();
        let me = &world.accounts[&phone.id];
        assert_eq!((fresh, me.gold, me.orbs, me.picks(), me.glory, me.potions["boost_slowmo"], me.artifacts[&1]), (1, before.gold + 5, before.orbs, before.picks() + 2, 7, 3, 4));
        assert!(me.costumes.contains(&suit) && me.gems.contains(&mine) && me.gems.iter().any(|gem| gem.value == 900) && !me.relogin);
        assert!((me.spells.left("TEMPORARY_STEAL_CHANCE") / HOUR - 2.0).abs() < 0.1 && (me.spells.left("PERMANENT_MAZE_BONUS") / HOUR - 3.0).abs() < 0.1);
    }
    // Decreasing or changing anything else works as before
    panel.look();
    assert!(matches!(panel.save(json!({"gold": 99_000, "orbs": 0}), false), Outcome::Saved(_)));
    assert!(server.world().accounts[&phone.id].relogin && server.world().accounts[&phone.id].gold == 99_000.min(before.gold_most()));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn conflict_freezes_the_account_until_the_owner_decides() {
    let mut world = world(0);
    let (mut phone, friend) = (Phone::grown(&mut world, "Thief", 2, &[500, 400]), Phone::grown(&mut world, "Friend", 2, &[]));
    let (server, folder) = server(world, "conflict");
    let mut panel = Panel { server: &server, account: phone.id.clone(), seen: Default::default() };
    panel.look();
    // What is unrelated to the edit is not affected, and what is related is frozen
    phone.ask(&mut server.world(), 27, 28, msg! { 1 => totem::GOLD_POTION });
    let orbs = server.world().accounts[&phone.id].orbs;
    assert!(matches!(panel.save(json!({"orbs": 500, "gold": 5}), false), Outcome::Conflict(parts) if parts == ["orbs"]));
    let frozen = server.world().accounts[&phone.id].clone();
    assert_eq!((frozen.orbs, frozen.gold, frozen.is_frozen()), (orbs, 10_000, true));
    {
        let world = &mut *server.world();
        for (kind, field) in [(27, 28), (9, 15), (1, 14), (3, 12), (13, 10), (40, 35), (41, 36)] {
            assert_eq!(phone.ask(world, kind, field, Msg::default()).sub(fields::ERROR).int(1), MAINTENANCE, "request {kind}");
        }
        assert_eq!(world.accounts[&phone.id], frozen); // whatever the game sends, the record is the same
        phone.off(world);
        assert!(world.refusal(&world.accounts[&phone.id], &world.accounts[&friend.id]).is_some()); // and it cannot be changed through a friend either
    }
    // The "keep mine" decision: the marks are already new, the player changes nothing
    panel.look();
    assert!(matches!(panel.save(json!({"orbs": 500, "gold": 5}), false), Outcome::Saved(_)));
    let world = &mut *server.world();
    assert_eq!(phone.login(world).sub(5).sub(4).int(2), Some(500));
    assert!(!world.accounts[&phone.id].is_frozen());
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn forgotten_conflict_leaves_everything_as_the_player_had_it() {
    let mut world = world(0);
    bots::create::add(&mut world, 1, &[1]);
    let mut phone = Phone::grown(&mut world, "Thief", 2, &[500, 400]);
    let bot = world.bots().next().unwrap().id.clone();
    let (server, folder) = server(world, "forgotten");
    for account in [phone.id.clone(), bot.clone()] { // the same goes for bots
        let mut panel = Panel { server: &server, account: account.clone(), seen: Default::default() };
        panel.look();
        server.world().edit(&account).unwrap().gold = 1234;
        assert!(matches!(panel.save(json!({"gold": 5}), false), Outcome::Conflict(_)));
        let raid = json!({"account": account}).as_object().unwrap().clone();
        assert!(commands::run(&server, "raid", &commands::Args(raid)).unwrap_err().contains("frozen"));
    }
    let world = &mut *server.world();
    bots::plan(world, &bot, now() + 1.0);
    let before = world.accounts[&bot].gold;
    while bots::advance(world, now() + draft::HOLD - 5.0) {}
    assert_eq!((world.accounts[&bot].gold, world.online(&world.accounts[&bot])), (before, false)); // a bot waits too
    clock::at(now() + draft::HOLD + 1.0, || {
        draft::thaw(world);
        assert_eq!(world.accounts[&phone.id].frozen, 0.0);
        assert_eq!(phone.login(world).sub(5).sub(4).int(1), Some(1234));
    });
    while bots::advance(world, now() + draft::HOLD + DAY) {}
    assert!(world.accounts[&bot].seen > now());
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn change_is_saved_whole_or_not_at_all_and_waits_for_the_raid() {
    let mut world = world(0);
    let (mut phone, house) = (Phone::grown(&mut world, "Thief", 2, &[500, 400]), Phone::grown(&mut world, "Friend", 2, &[]));
    house.off(&mut world);
    let (server, folder) = server(world, "whole");
    let mut panel = Panel { server: &server, account: phone.id.clone(), seen: Default::default() };
    panel.look();
    let before = server.world().accounts[&phone.id].clone();
    for (set, why) in [
        (json!({"gold": 5, "gems": [{"slot": 0, "value": 1, "colour": 1}]}), "burning"),
        (json!({"gold": 5, "spells": {"PERMANENT_MAZE_BONUS": 24}, "boosts": {"PERMANENT_MAZE_BONUS": 1}}), "fully"),
        (json!({"gold": 5, "ritual": "drop", "gems": [{"slot": 3, "value": 1, "colour": 1}, {"slot": 3, "value": 2, "colour": 1}]}), "one place"),
        (json!({"gold": 5, "level": 1000}), "Level"), (json!({"rating": 5}), "Rating"), (json!({}), "Nothing"),
    ] {
        assert!(matches!(panel.save(set, false), Outcome::Wrong(text) if text.contains(why)), "{why}");
        assert_eq!(server.world().accounts[&phone.id], before);
    }
    {
        let world = &mut *server.world();
        world.with(&phone.id, |world, me| raid::meet(world, me, &house.id, 0));
        phone.ask(world, 12, 13, msg! { 1 => &house.id, 2 => 1 });
        phone.ask(world, 16, 17, Msg::default());
        assert!(world.accounts[&house.id].siege.is_some());
    }
    panel.look();
    assert!(matches!(panel.save(json!({"gold": 5}), false), Outcome::Busy(_)));
    assert!(matches!(panel.save(json!({"gold": 5}), true), Outcome::Saved(_)));
    let world = server.world();
    assert!(world.accounts[&house.id].siege.is_none() && world.accounts[&phone.id].raid.is_none());
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn everything_in_the_account_can_be_set() {
    let mut world = world(0);
    bots::create::add(&mut world, 1, &[1]);
    let bot = world.bots().next().unwrap().id.clone();
    let mut phone = Phone::grown(&mut world, "Thief", 2, &[500, 400]);
    phone.me(&mut world).ritual = None;
    let (server, folder) = server(world, "everything");
    let today = rules::contracts::date(now()).1;
    let house = dungeon::numbers().last().unwrap();
    let mut set = json!({"name": "Owl", "level": 9, "gold": 1, "orbs": 2, "picks": 3, "artifacts": {"1": 4, "4": 5}, "potions": {"boost_slowmo": 6}, "tokens": 7, "glory": 8,
        "shield": 8, "throne": 9, "castle": {"upgrade_lock": 4, "upgrade_max_lock_picks": 4}, "traps": {dungeon::SAW.to_string(): 3}, "costumes": ["true_king"], "costume": "true_king",
        "solo": 5, "cells": 2, "home": house, "totem": 4, "teeth": 3, "restored": 2, "ritual": "start", "league": 5,
        "emeralds": 11, "vault": 60_000, "spheres": {"common": 7, "perfect": 1}, "uniques": {"1": 2, "73": 0}, "slots": 3, "stickers": {"sticker_26": 0, "sticker_59": 2}, "tears": 12, "key": 2,
        "gems": [{"slot": 0, "value": 10, "colour": 1}, {"slot": 11, "value": 20, "colour": 2}, {"slot": 12, "value": 30, "colour": 3}, {"slot": 13, "value": 40, "colour": 4}]});
    (set["skins"], set["skin"], set["bazaar"]) = (json!(["HALLOWEEN"]), json!("HALLOWEEN"), json!(true));
    (set["doors"], set["trap_costumes"]) = (json!({"FIRE": 1}), json!({"gun_xmas": 2}));
    (set["stars"], set["suns"], set["strong"]) = (json!(4), json!(900), json!(3));
    (set["blessings"], set["spins"], set["pause"]) = (json!({"1": 5, "3": 90}), json!(2), json!(30));
    (set["pass"], set["premium"], set["boost"], set["missions"]) = (json!(850), json!(1), json!(100), json!({"0": 1}));
    (set["contracts"], set["fame"], set["architect"], set["trap_set"]) = (json!({format!("{today}-0"): 1}), json!(95), json!(12), json!(3));
    for account in [bot, phone.id.clone()] {
        // An error in the last field cancels everything
        let mut panel = Panel { server: &server, account: account.clone(), seen: Default::default() };
        panel.look();
        let before = server.world().accounts[&account].clone();
        let mut bad = set.clone();
        bad["league"] = json!(1000);
        bad["ritual"] = json!(if before.ritual.is_some() { "drop" } else { "start" });
        assert!(matches!(panel.save(bad, false), Outcome::Wrong(_)));
        assert_eq!(server.world().accounts[&account], before);
        if before.ritual.is_some() {
            assert!(matches!(panel.save(json!({"ritual": "drop", "gems": []}), false), Outcome::Saved(_)));
            panel.look();
        }
        let saved = panel.save(set.clone(), false);
        assert!(matches!(saved, Outcome::Saved(_)), "{}", if let Outcome::Wrong(why) = saved { why } else { String::new() });
        let one = server.world().accounts[&account].clone();
        assert_eq!((one.blessings[&1].got, one.blessings[&3].got, spinner::spent(&one), ((one.runner.rests - now()) / 60.0).round()), (5, 90, 2, 30.0));
        assert_eq!((one.pass.stars, one.pass.premium, one.pass.boost, one.pass.given, one.pass.premium_given, one.done(&one.pass.tasks[0])), (850, true, 100, 2, 2, 1));
        assert_eq!((one.contracts.fame, one.done(&one.contracts.days[today][0]), one.contracts.marks.len()), (95, 1, 0));
        assert_eq!((one.name.as_str(), one.level, one.gold, one.orbs, one.picks(), one.tokens, one.glory), ("Owl", 9, 1, 2, 3, 7, 8));
        assert_eq!((one.artifacts[&1], one.artifacts[&4], one.potions["boost_slowmo"], one.castle["upgrade_lock"], one.traps[&dungeon::SAW].done), (4, 5, 6, 3, 2));
        assert_eq!((one.costume.as_str(), one.costumes.len(), one.solo.len(), one.cells, one.league_number()), ("true_king", 2, 5, 2, 5));
        assert_eq!(dungeon::number(&one.home), Some(house)); // exactly the dungeon that was asked for
        let stand: Vec<i64> = dungeon::parse(&home::current(&one).0).objects.iter().map(|thing| i64::from(thing[0])).filter(|kind| rules::traps::is_trap(*kind)).collect();
        assert!(one.trap_set == 3 && stand.len() == 3 && one.slots.iter().all(|slot| stand.contains(&slot.kind)));
        assert_eq!((one.totem.level, one.totem.broken.len(), one.totem.restored, one.rating(), ritual::runs(&one)), (4, 3, 2, 60_100, true));
        assert_eq!((one.emeralds, hall::waiting(&one, halls::Sphere::Common), hall::waiting(&one, halls::Sphere::Perfect), one.hall.uniques), (11, 7, 1, [(1, 2)].into()));
        assert_eq!((one.stickers.slots, one.stickers.own.len(), one.stickers.own.get("sticker_59")), (3, 4, Some(&2)));
        assert_eq!((one.tears, one.quests.parts, one.stars.had, one.suns.common, one.suns.strong), (12, 2, 4, 900, 3));
        assert_eq!((one.doors.as_slice(), one.trap_costumes.worn.values().collect::<Vec<_>>()), (&["FIRE".to_owned()][..], vec![&"gun_xmas".to_owned()]));
        assert_eq!((one.skin.as_str(), one.skins, one.bazaar.lots.len()), ("HALLOWEEN", vec!["HALLOWEEN".to_owned()], LOTS));
    }
    let shown = phone.login(&mut server.world()).sub(5).clone(); // and the phone understands this
    assert_eq!((shown.int(6), shown.sub(4).int(1), shown.text(75).to_owned()), (Some(9), Some(1), "true_king".into()));
    let wrong = [
        (json!({"castle": {"upgrade_lock_pick_speed": 2, "upgrade_max_lock_picks": 1}}), "closed"), (json!({"totem": 5}), "ritual"), (json!({"secret": 1}), "12-hour"), (json!({"stars": 6}), "Stars"), (json!({"race": 1}), "Not in"), (json!({"spins": 4}), "heel"), (json!({"blessings": {"4": 1}}), "4"), (json!({"home": 9999}), "dungeon"),
        (json!({"cells": 9}), "cells"), (json!({"traps": {"999": 2}}), "999"), (json!({"costume": "default2"}), "doesn't"), (json!({"slots": 11}), "places"), (json!({"stickers": {"sticker_60": 1}}), "sticker_60"), (json!({"mind": {"skill": 1}}), "bots"), (json!({"potions": {"x": 1}}), "x"), (json!({"uniques": {"74": 1}}), "74"), (json!({"key": 4}), "ey parts"), (json!({"skin": "JUNGLE"}), "@DUNGEON_SKIN_JUNGLE_NAME"), (json!({"skins": ["SPACE"]}), "SPACE"), (json!({"doors": {"JUNGLE": 1}}), "JUNGLE"), (json!({"trap_costumes": {"gun_x": 1}}), "gun_x"), (json!({"quests": {"1": 1}}), "Quests"), (json!({"castle": {castle::TEETH: 2}}), "Tree"), (json!({"vault": [{"value": 0, "colour": 1}]}), "Treasure"),
    ];
    for (set, why) in wrong {
        let mut panel = Panel { server: &server, account: phone.id.clone(), seen: Default::default() };
        panel.look();
        assert!(matches!(panel.save(set, false), Outcome::Wrong(text) if text.contains(why)), "{why}");
    }
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn owner_bans_writes_letters_and_closes_the_server() {
    let mut world = world(0);
    let (mut ann, mut bob) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    let (server, folder) = server(world, "owner");
    let ask = |name: &str, args: serde_json::Value| commands::run(&server, name, &commands::Args(args.as_object().unwrap().clone()));
    // The owner sees the complaint, a repeated one does not multiply it
    for _ in 0..2 {
        bob.ask(&mut server.world(), 77, 79, msg! { 1 => &ann.id, 2 => 1 });
    }
    assert_eq!(server.world().accounts[&ann.id].reports.len(), 1);
    ask("forgive", json!({"account": ann.id})).unwrap();
    assert!(server.world().accounts[&ann.id].reports.is_empty());
    // A closed account sees only the ban window, and its dungeon cannot be robbed
    ask("ban", json!({"account": ann.id, "on": true})).unwrap();
    ann.off(&mut server.world());
    let blocked = ann.login(&mut server.world()).sub(fields::LOGIN).clone();
    assert_eq!((blocked.int(1), blocked.sub(6).text(2)), (Some(3), server.world().accounts[&ann.id].code.as_str()));
    assert_eq!(ann.ask(&mut server.world(), 1, 14, Msg::default()).sub(fields::ERROR).int(1), Some(1));
    {
        let world = server.world();
        assert!(world.refusal(&world.accounts[&ann.id], &world.accounts[&bob.id]).is_some());
    }
    ask("ban", json!({"account": ann.id, "on": false})).unwrap();
    assert_eq!(ann.login(&mut server.world()).sub(fields::LOGIN).int(1), Some(0));
    // A letter comes as a parcel, the gift when it is opened
    ask("letters", json!({"title": "Hello", "text": "Here you are", "gold": 50, "orbs": 1})).unwrap();
    let letter = ann.ask(&mut server.world(), 38, 14, Msg::default()).sub(5).msgs(26).find(|note| note.int(2) == Some(20)).unwrap().clone();
    assert_eq!((letter.text(18), letter.text(19)), ("Hello", "Here you are"));
    let gold = server.world().accounts[&ann.id].gold;
    ann.ask(&mut server.world(), 39, 41, msg! { 1 => letter.text(1) });
    assert_eq!(server.world().accounts[&ann.id].gold, gold + 50);
    // The game learns about a new letter from any answer until it asks for the player's record
    let fresh = |ann: &mut Phone| ann.ask(&mut server.world(), 8, 14, Msg::default()).flag(fields::FRESH);
    assert!(!fresh(&mut ann));
    ask("letter", json!({"account": ann.id, "title": "Without a gift"})).unwrap();
    assert!(fresh(&mut ann) && fresh(&mut ann));
    ann.ask(&mut server.world(), 38, 14, Msg::default());
    assert!(!fresh(&mut ann));
    // News lives separately from letters and counts as read once opened
    let envelope = |ann: &mut Phone| {
        let mut world = server.world();
        (ann.ask(&mut world, 99, 14, Msg::default()).sub(46).int(1), ann.ask(&mut world, 98, 14, Msg::default()).sub(45).msgs(1).cloned().collect::<Vec<_>>())
    };
    assert_eq!(envelope(&mut ann), (Some(0), vec![]));
    ask("news", json!({"title": "Old one"})).unwrap();
    ask("news", json!({"title": "Update", "text": "Look", "picture": "/9j/AAA=", "width": 640, "height": 360, "button": "Open", "link": "https://example.com"})).unwrap();
    let ((before, list), (after, _)) = (envelope(&mut ann), envelope(&mut ann));
    assert_eq!((before, after, list.len(), list[0].text(3), list[0].sub(2).int(3)), (Some(2), Some(0), 2, "Update", Some(640)));
    let button = list[0].sub(5);
    assert_eq!((button.int(1), button.text(2), button.has(3), button.text(4)), (Some(1), "Open", false, "https://example.com"));
    let address = list[0].sub(2).text(1).to_owned();
    let path = &address[address.find("/news/").unwrap()..];
    assert_eq!(server.store.picture(&server.look(), path), Some(vec![0xff, 0xd8, 0xff, 0, 0]));
    assert_eq!(server.store.picture(&server.look(), "/news/../world.json"), None);
    assert!(ask("news", json!({"title": "Bad one", "picture": "AAAA", "width": 1, "height": 1})).is_err());
    let id = list[0].int(1).unwrap();
    ask("news_delete", json!({"news": id})).unwrap();
    assert_eq!((envelope(&mut ann).1.len(), server.store.picture(&server.look(), path)), (1, None));
    assert!(ask("letter", json!({"account": bob.id, "gold": 5})).is_err());
    // Friendship without requests
    ask("friend", json!({"account": ann.id, "who": bob.id})).unwrap();
    assert_eq!(friends_of(&mut bob, &mut server.world(), 1, "").1, [(ann.id.clone(), 1)]);
    ask("unfriend", json!({"account": ann.id, "who": bob.id})).unwrap();
    assert!(friends_of(&mut bob, &mut server.world(), 1, "").1.is_empty());
    // The server is closed: everyone sees a countdown, and then logs in again
    ask("close", json!({"minutes": 5})).unwrap();
    let wait = bob.login(&mut server.world()).sub(fields::ERROR).clone();
    assert!(wait.int(1) == MAINTENANCE && wait.int(3).unwrap() > 290_000);
    ask("prolong", json!({"minutes": 10})).unwrap();
    assert!(server.world().closed_for().unwrap() > 890.0);
    let stands = now(); // time in the world stands still for everyone
    std::thread::sleep(std::time::Duration::from_millis(30));
    assert_eq!(now(), stands);
    ask("close", json!({"minutes": 0})).unwrap();
    assert!((stands..stands + 5.0).contains(&now()));
    assert_eq!(bob.login(&mut server.world()).sub(fields::LOGIN).int(1), Some(0));
    // The season ends on command, and everyone gets their result
    let table = server.world().accounts[&bob.id].league.as_ref().unwrap().table.unwrap();
    ask("season", json!({"table": table})).unwrap();
    assert!(bob.login(&mut server.world()).sub(5).msgs(26).any(|note| note.int(2) == Some(10)));
    let bot = server.world().bots().find(|bot| bot.league.as_ref().is_some_and(|league| league.table.is_some())).unwrap().id.clone();
    let season = || server.world().accounts[&bot].league.as_ref().unwrap().season;
    let before = season();
    ask("season", json!({"accounts": [&bot]})).unwrap();
    assert_eq!(season(), before + 1);
    assert!(ask("season", json!({"accounts": []})).is_err());
    // A deleted phone creates a new account, the old number goes to nobody
    ask("delete", json!({"account": bob.id})).unwrap();
    assert_eq!(bob.login(&mut server.world()).sub(fields::LOGIN).int(1), Some(2));
    let next = Phone::new(&mut server.world(), "New one").id;
    assert_ne!(next, bob.id);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn names_with_spaces_and_numbers_read_well() {
    assert_eq!(console::words(r#"set "Pale Owl" name="New name" level=5"#), ["set", "Pale Owl", "name=New name", "level=5"]);
    assert_eq!(console::words(r#"set Thief 'traps={"3": 5}'"#), ["set", "Thief", r#"traps={"3": 5}"#]);
    assert_eq!((grouped(-1234567), grouped(12)), ("-1,234,567".into(), "12".into()));
}
