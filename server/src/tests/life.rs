//! Bots live like people.

use super::*;

/// Rivals play throughout the race, but differently: some strive for the prize, others drop in casually.
#[test]
fn bots_take_the_race_seriously_each_in_their_own_way() {
    let mut done = vec![];
    for _ in 0..4 {
        let mut world = world(60);
        for n in 0..60 {
            bots::create(&mut world, None, 500 + n * 300, 5 + n / 6, 2);
        }
        let mut ann = Phone::grown(&mut world, "Ann", 7, &[100]);
        ann.me(&mut world).level = 7;
        ann.login(&mut world);
        ann.off(&mut world);
        let race = world.races.values_mut().next().unwrap();
        race.goal = Goal { kind: Kind::Stars, colour: 0 };
        race.need = race.goal.need(7, 0);
        let race = race.clone();
        for id in &race.racers {
            let one = world.edit(id).unwrap();
            one.runner.from = one.counts.get("stars").copied().unwrap_or(0);
        }
        while bots::advance(&mut world, race.ends - 60.0) {}
        done.extend(race.racers.iter().filter(|id| **id != ann.id).map(|id| race_game::points(&world.accounts[id], &race)));
    }
    println!("{done:?}");
    assert!(done.iter().filter(|tokens| **tokens > 0).count() >= 6 && done.iter().min() < done.iter().max(), "{done:?}");
}

/// Skill grows up to its ceiling, fatigue hides it, and rest restores stamina.
#[test]
fn bots_learn_get_tired_and_rest() {
    let start = now();
    let mut script = Script { skill: 0.3, peak: 0.6, energy: Stock { left: 1.0, at: start }, ..Script::default() };
    script.online = true;
    let fresh = strength::form(&script);
    clock::at(start, || strength::play(&mut script, 0.5 * HOUR));
    let tired = clock::at(start + 0.5 * HOUR, || strength::form(&script));
    assert!(tired < 0.8 * fresh && script.skill > 0.3);
    script.online = false;
    assert_eq!(clock::at(start + 0.5 * HOUR, || strength::energy(&script)), script.energy.left);
    assert!(clock::at(start + 12.0 * HOUR, || strength::energy(&script)) == 1.0);
    for _ in 0..10_000 {
        strength::play(&mut script, HOUR);
    }
    assert!((0.59..=0.6).contains(&script.skill) && script.energy.left == 0.0);
}

/// A bot with a weak dungeon places the traps in it harder, and it is still the same dungeon.
#[test]
fn strong_bots_rebuild_weak_homes() {
    let mut world = world(0);
    let harder = |plans: &[sim::Graded]| plans.iter().any(|plan| plan.difficulty > plans[0].difficulty);
    let (place, set) = rules::rules().homes.iter().find_map(|home| Some((home, home.sets.iter().position(|plans| harder(plans))?))).unwrap();
    bots::create::add(&mut world, 1, &[1]);
    let bot = world.bots().next().unwrap().id.clone();
    let me = world.edit(&bot).unwrap();
    home::settle_in(me, dungeon::sets(place));
    home::take_set(me, set as i64 + 1);
    assert_eq!(dungeon::number(&me.home), Some(place.number));
    let script = me.script.as_mut().unwrap();
    (script.skill, script.peak, script.swing, script.energy) = (0.95, 0.95, 0.0, Stock { left: 1.0, at: now() });
    for _ in 0..200 {
        bots::life::do_edit(me);
    }
    let now_is = dungeon::difficulty(&dungeon::parse(&home::current(me).0)).unwrap();
    let ready = place.sets[set][0].difficulty;
    assert!(now_is > ready && me.counts["edits"] >= 1, "{now_is} and {ready}");
    assert_eq!(dungeon::number(&me.home), Some(place.number));
}

/// The server replaces a layout taken straight from the table with the bot's own, and if none was found, it stops searching.
#[test]
fn bots_get_layouts_of_their_own() {
    let mut world = world(0);
    bots::create::add(&mut world, 2, &[5]);
    let work = designer::next(&world).expect("new bots have layouts from the table");
    work.finish(&mut world, None);
    let work = designer::next(&world).unwrap();
    let common = |world: &World| world.bots().filter(|bot| dungeon::difficulty(&designer::place(bot)).is_some()).count();
    let before = common(&world);
    let bot = work.whom().clone();
    let mut plan = sim::Graded { dungeon: designer::place(&world.accounts[&bot]), difficulty: 4.4 };
    let traps: Vec<usize> = plan.dungeon.traps().take(2).collect();
    for trap in traps {
        plan.dungeon.objects[trap][1] += 8; // no ready layout has a trap there
    }
    work.finish(&mut world, Some(Found { plan, odds: [0.1, 0.5, 1.0] }));
    assert_eq!((common(&world), home::difficulty(&world.accounts[&bot])), (before - 1, Some(4.4)));
    assert!(designer::next(&world).is_none());
}

#[test]
fn weak_thieves_play_worse_than_a_beginner() {
    let hand = |skill, shift| (bots::orders::hand(skill, shift) * 1000.0).round() / 1000.0;
    assert_eq!((hand(0.05, 0.0), hand(0.97, 0.0)), (-0.425, 0.955));
    assert_eq!((hand(0.5, 1.5), hand(0.5, -1.5), hand(0.05, -0.25)), (1.2, -1.0, -0.675)); // a command changes the skill, but not without limit
    let place: sim::Dungeon = serde_json::from_value(json!({"room": ["..#...#", "..#..##", ".....#.", ".###..."], "way": [63, 3, 111, 42, 34],
        "objects": [[1, 704, 498], [2, 320, 355], [9, 864, 480, 0, -192], [8, 864, 352], [8, 544, 224]]})).unwrap();
    let mut game = sim::Game::new(&place);
    let mut deaths = |skill| (0..60).map(|seed| game.play(&sim::Thief { skill, health: 40, seed }, |_| 6).deaths.len()).sum::<usize>();
    assert!(deaths(hand(0.05, 0.0)) > 3 * deaths(hand(0.97, 0.0)));
}

#[test]
fn bots_spin_the_wheel_and_feed_the_secret_slot() {
    let mut world = world(0);
    let ann = Phone::grown(&mut world, "Ann", 15, &[900, 900, 900]);
    world.with(&ann.id, |world, me| {
        me.stars = Stars { had: rules::stars::NEEDED, until: now() + HOUR };
        me.orbs = 2 * hidden::OPENING;
        me.suns = Suns { common: 0, strong: 1, open: false };
        me.script = Some(Script { online: true, todo: vec![bots::Deed::Chores, bots::Deed::Ritual], ..Script::default() });
        for _ in 0..2 {
            bots::life::step(world, me);
        }
        assert_eq!((me.stars.had, me.suns.common, me.suns.strong, me.suns.open), (0, 0, 0, true));
        assert_eq!(me.ritual.as_ref().unwrap().secret.as_ref().unwrap().step, hidden::STEPS);
    });
}

#[test]
fn strong_bots_finish_quests_and_grow_the_tree() {
    let mut world = world(0);
    for _ in 0..12 {
        bots::create(&mut world, None, 60_000, 20, 3);
    }
    let ids: Vec<Id> = world.bots().map(|bot| bot.id.clone()).collect();
    for id in &ids {
        let bot = world.edit(id).unwrap();
        assert!(quests::opened(bot) && bot.learned(20) && bot.castle.keys().any(|id| castle::branch_of(id) == castle::Branch::Tree));
        bot.castle.clear();
        bot.counts.remove("mazes");
        bot.tears = 0;
    }
    let start = now();
    for hour in 0..24 * 12 {
        while bots::advance(&mut world, start + f64::from(hour) * HOUR) {}
    }
    let all: Vec<&Account> = ids.iter().filter_map(|id| world.accounts.get(id)).collect();
    let mazes: i64 = all.iter().filter_map(|bot| bot.counts.get("mazes")).sum();
    let grown: i64 = all.iter().map(|bot| rules().castle.tree.iter().map(|one| bot.castle_level(&one.id)).sum::<i64>()).sum();
    println!("Mazes {mazes}, levels of the Tree {grown}, tears in hand {:?}", all.iter().map(|bot| bot.tears).collect::<Vec<_>>());
    assert!(mazes > 5 && grown > 5 && all.iter().all(|bot| bot.tears >= 0 && bot.maze.is_none()));
}

/// The world lives by itself: we check the rules and see that nobody has anything stuck. Details: `cargo test -- --nocapture`.
#[test]
fn world_lives_for_two_weeks() {
    let mut world = world(100);
    let phone = Phone::grown(&mut world, "Thief", 2, &[500, 400]);
    phone.off(&mut world);
    let (start, begin) = (now(), std::time::Instant::now());
    for day in 1..=14 {
        for hour in 0..24 {
            while bots::advance(&mut world, start + f64::from(day * 24 + hour - 24) * HOUR) {}
            // Runs through a person's dungeon are real but long: made-up ones are enough here
            if let Some(task) = clock::at(world.clock.unwrap(), || bots::orders::next_rehearsal(&mut world)) {
                let runs = task.thieves().map(|id| (id, Run { won: true, health: 30, ticks: vec![900], ways: vec![vec![5]], ..Run::default() })).collect();
                task.finish(&mut world, Played { runs, fits: true });
            }
        }
    }
    let bots: Vec<&Account> = world.bots().collect();
    let shields = bots.iter().filter(|bot| bot.shield > world.clock.unwrap()).count();
    let (levels, rituals): (Vec<i64>, usize) = (bots.iter().map(|bot| bot.level).collect(), bots.iter().filter(|bot| ritual::runs(bot)).count());
    let person = &world.accounts[&phone.id];
    println!("bots {}, under a shield {shields}, rituals {rituals}, levels {:?}, leagues {:?}", bots.len(), levels.iter().fold([0; 12], |mut all, level| {
        all[(*level as usize).min(11)] += 1;
        all
    }), bots.iter().fold([0; 15], |mut all, bot| {
        all[bot.league_number() as usize] += 1;
        all
    }));
    let (broken, robbed) = (bots.iter().filter(|bot| ritual::destroyed(bot)).count(), bots.iter().filter(|bot| !ritual::runs(bot) && bot.ritual.is_some()).count());
    println!("waiting to move {broken}, broken off by a theft {robbed}");
    println!("dungeons {:?}", bots.iter().fold([0; 16], |mut all, bot| { all[(bot.totem.level as usize).min(15)] += 1; all }));
    let fed: Vec<i64> = bots.iter().filter_map(|bot| bot.ritual.as_ref()).map(|ritual| ritual.extra).filter(|extra| *extra > 0).collect();
    println!("rituals boosted by misses: {}, at most by {}", fed.len(), fed.iter().max().unwrap_or(&0));
    assert!(!fed.is_empty());
    let robbed = bots.iter().map(|bot| bot.log.len()).sum::<usize>();
    let size = bots.iter().map(|bot| serde_json::to_string(bot).unwrap().len()).max().unwrap();
    let friends = bots.iter().map(|bot| crate::game::friends::ids(&world, bot, crate::game::friends::Bond::Friend).len()).sum::<usize>();
    let (gifts, saved) = (bots.iter().filter_map(|bot| bot.counts.get("gifts")).sum::<i64>(), bots.iter().flat_map(|bot| &bot.thefts).filter(|theft| theft.saver.is_some()).count());
    println!("friends of bots {friends}, gifts for tokens {gifts}, gems retrieved by friends {saved}");
    assert!(friends > 0 && gifts > 0 && saved > 0);
    let halls: Vec<(i64, usize, i64)> = bots.iter().filter(|bot| bot.hall.rating > 0).map(|bot| (bot.hall.rating, bot.hall.uniques.len(), bot.emeralds)).collect();
    println!("bots with a Treasure Hall {}, rating up to {}, kinds of unique gems {}, emeralds in hand up to {}", halls.len(), halls.iter().map(|hall| hall.0).max().unwrap_or(0),
             halls.iter().map(|hall| hall.1).max().unwrap_or(0), bots.iter().map(|bot| bot.emeralds).max().unwrap());
    assert!(halls.len() > 5 && halls.iter().any(|hall| hall.1 > 0) && bots.iter().all(|bot| bot.emeralds >= 0));
    let magi: Vec<(usize, usize)> = bots.iter().map(|bot| (bot.spells.levels.len(), bot.spells.until.len())).collect();
    println!("permanent spells known by {}, temporary ones used by {}", magi.iter().filter(|one| one.0 > 0).count(), magi.iter().filter(|one| one.1 > 0).count());
    assert!(magi.iter().any(|one| one.0 > 0));
    let minds: Vec<_> = bots.iter().map(|bot| bot.script.as_ref().unwrap()).collect();
    let middle = |of: &dyn Fn(&Script) -> f64| minds.iter().map(|one| of(one)).sum::<f64>() / minds.len() as f64;
    println!("skill {:.2} of {:.2}, stamina {:.2}, dungeons rebuilt {}", middle(&|one| one.skill), middle(&|one| one.peak), middle(&strength::energy), bots.iter().filter(|bot| bot.counts.contains_key("edits")).count());
    assert!(minds.iter().all(|one| one.skill <= one.peak && (0.0..=1.0).contains(&one.energy.left)) && bots.iter().any(|bot| bot.counts.contains_key("edits")));
    assert!(bots.iter().any(|bot| !bot.stickers.stuck.is_empty()));
    assert!(bots.iter().any(|bot| bot.skin != skins::START) && bots.iter().any(|bot| bot.bazaar.lots.iter().any(|lot| lot.gone)));
    println!("entries in the logs of bots {robbed}, the biggest account {size} bytes");
    println!("raids on the player {}, stolen {}, for {:?}", person.log_next - 100, person.thefts.len(), begin.elapsed());
    assert!(bots.len() >= 100 && bots.len() <= 160);
    println!("a ritual is on at {rituals} of {}", bots.len());
    assert!(rituals * 5 > bots.len() * 2); // usually more than half have one running
    for bot in &bots {
        let (cells, sockets) = (bot.cell_count(), bot.totem_spec().sockets);
        let mut slots: Vec<i64> = bot.gems.iter().map(|gem| gem.slot).collect();
        slots.sort_unstable();
        slots.dedup();
        assert_eq!(slots.len(), bot.gems.len(), "two gems in one place: {}", bot.id);
        assert!(slots.iter().all(|slot| (0..cells + sockets).contains(slot)));
        assert!(!ritual::runs(bot) || bot.socket_gems().count() as i64 == sockets, "{}: a ritual with an empty socket", bot.id);
        assert!(bot.gold >= 0 && bot.orbs >= 0 && bot.artifacts.values().all(|count| *count >= 0) && bot.potions.values().all(|count| *count >= 0));
        let away = world.clock.unwrap() - bot.seen;
        // Prizes won in an event right before leaving wait for the next visit
        let (prizes, letters): (Vec<_>, Vec<_>) = bot.parcels.iter().partition(|note| matches!(note.what, What::Mark { .. } | What::Loot { .. }));
        assert!((letters.len() < 10 && prizes.len() < 30) || away > 2.0 * DAY, "{}: {} letters and {} prizes are not opened, away for {:.0} h",
                bot.id, letters.len(), prizes.len(), away / HOUR);
    }
    assert!(world.tables.values().all(|table| table.members.len() <= league::SIZE));
    assert!(world.accounts.values().all(|one| league_game::table_of(&world, one).is_some_and(|table| one.is_bot() || world.tables[&table].members.len() == league::SIZE)));
    println!("tables {}: {:?}", world.tables.len(), world.tables.values().map(|table| (table.league, table.members.len())).collect::<Vec<_>>());
    let members: Vec<&Id> = world.guilds.values().flat_map(|guild| guild.members.iter().map(|member| &member.id)).collect();
    println!("battle {}, guilds:", world.round.as_ref().unwrap().number);
    for (name, guild) in &world.guilds {
        println!("  {name}: members {}, level {}, arena {}, score {}, chat {}", guild.members.len(), guild.level, guild.arena, guild.score, guild.chat.len());
        assert_eq!(guild.members.iter().filter(|member| member.role == Role::Leader).count(), 1, "{name}");
        assert!(guild.members.iter().filter(|member| member.role == Role::Officer).count() < 2 && guild.battles.len() < 10);
    }
    let mut unique = members.clone();
    unique.sort();
    unique.dedup();
    assert!(!members.is_empty() && unique.len() == members.len() && members.iter().all(|id| world.accounts.contains_key(*id)));
    assert_eq!(world.round.as_ref().unwrap().number, 5);
}
