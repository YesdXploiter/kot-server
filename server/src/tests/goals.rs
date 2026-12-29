//! Rewards, daily quests, wheels, the Race, the Thief Pass and Contracts.

use super::*;

#[test]
fn stars_of_raids_turn_the_wheel() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let spin = |ann: &mut Phone, world: &mut World| ann.ask(world, 196, 143, msg! { 1 => 1, 2 => true }).sub(68).msgs(1).next().cloned();
    let seen = |ann: &mut Phone, world: &mut World| ann.login(world).sub(5).sub(119).clone();
    raid::passed(ann.me(&mut world), 0, 3, 0, false, &[]);
    assert_eq!(spin(&mut ann, &mut world), None);
    (0..2).for_each(|_| raid::passed(ann.me(&mut world), 0, 3, 0, false, &[]));
    let wheel = seen(&mut ann, &mut world);
    assert_eq!((wheel.int(2), wheel.int(3), wheel.int(7), wheel.msgs(5).count()), (Some(5), Some(5), Some(2), 10));
    assert!(wheel.int(6).is_some_and(|left| left > 23 * 3_600_000));
    // The game stops the wheel on the sector from the parcel, and the prize is already credited
    let me = ann.me(&mut world);
    (me.gold, me.orbs, me.potions, me.spare_picks) = (0, 0, BTreeMap::new(), 0);
    let picks = me.picks();
    let note = spin(&mut ann, &mut world).expect("the wheel spins");
    let sector = wheel.msgs(5).nth(note.int(37).unwrap() as usize).unwrap();
    assert_eq!((note.int(2), note.sub(30)), (Some(55), sector.sub(2)));
    let me = ann.me(&mut world);
    let got = me.gold + me.orbs + me.potions.values().sum::<i64>() + me.picks() - picks;
    assert_eq!((got, me.stars.had), (note.sub(30).int(2).unwrap(), 0));
    assert_eq!(spin(&mut ann, &mut world), None);
    // While the window is open the stars are not lost, and after that they are
    ann.me(&mut world).stars = Stars { had: rules::stars::NEEDED, until: now() + 10.0 };
    ann.ask(&mut world, 196, 143, msg! { 1 => 2 });
    assert!(ann.me(&mut world).stars.until > now() + 200.0);
    ann.me(&mut world).stars.until = now() - 1.0;
    assert_eq!(seen(&mut ann, &mut world).int(2), Some(0));
}

#[test]
fn thieves_gods_help_in_raids() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let ask = |ann: &mut Phone, world: &mut World, order: i64, god: i64| ann.ask(world, 211, 153, msg! { 1 => order, 2 => god }).sub(114).clone();
    let god = |seen: &Msg, god: i64| seen.msgs(3).find(|one| one.int(1) == Some(god)).unwrap().clone();
    assert_eq!((spec::level(0), spec::level(2), spec::level(spec::MOST - 1), spec::level(spec::MOST)), ((1, 0, 2), (2, 0, 2), (23, 8, 9), (24, 9, 9)));
    assert_eq!([1, 3, 24].map(|level| (spec::percent(level), spec::lasts(level) / 60.0)), [(7, 5.0), (9, 5.0), (30, 25.0)]);
    // The gods come once the player has opened the map, and help for five minutes
    assert_eq!(blessings::percent(ann.me(&mut world), God::Gold), 0);
    let seen = ask(&mut ann, &mut world, 1, 0);
    assert_eq!((seen.flag(1), seen.msgs(3).count(), god(&seen, 1).int(2), god(&seen, 1).int(6)), (true, 3, Some(1), Some(1)));
    assert_eq!(GODS.map(|god| blessings::percent(ann.me(&mut world), god)), [7; 3]);
    assert_eq!(spells::stolen(ann.me(&mut world), 1000, 1, 0), 1070);
    ask(&mut ann, &mut world, 1, 0);
    assert_eq!(ann.me(&mut world).blessings[&1].got, 1);
    // Then they rest. One can be called earlier for orbs, but not one who is still helping
    let me = ann.me(&mut world);
    me.orbs = spec::PRICE;
    me.blessings.get_mut(&2).unwrap().at -= spec::lasts(1);
    let seen = ask(&mut ann, &mut world, 3, 1);
    assert_eq!((god(&seen, 2).int(2), ann.me(&mut world).orbs, blessings::percent(ann.me(&mut world), God::Gold)), (Some(2), spec::PRICE, 0));
    let seen = ask(&mut ann, &mut world, 3, 2);
    assert_eq!((god(&seen, 2).int(2), god(&seen, 2).int(8), ann.me(&mut world).orbs), (Some(1), Some(2), 0));
    // At the last level the god gives a costume, and only once
    for _ in 0..2 {
        *ann.me(&mut world).blessings.get_mut(&3).unwrap() = Blessing { got: spec::MOST - 1, at: now() - spec::rests(24) };
        ask(&mut ann, &mut world, 1, 0);
        let me = ann.me(&mut world);
        me.parcels.iter().map(|note| note.id.clone()).collect::<Vec<_>>().iter().for_each(|note| drop(user::open_parcel(me, note)));
    }
    assert_eq!(ann.me(&mut world).costumes.iter().filter(|id| *id == "totemius").count(), 1);
    assert!(GODS.iter().all(|god| rules().costumes.iter().any(|one| one.id == spec::costume(*god))));
}

#[test]
fn daily_wheel_turns_once_for_free_and_twice_for_orbs() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let seen = |ann: &mut Phone, world: &mut World| ann.ask(world, 214, 155, Msg::default()).sub(117).clone();
    assert!(!ann.login(&mut world).sub(5).has(129), "there is no wheel before level ten");
    ann.me(&mut world).level = 10;
    let wheel = seen(&mut ann, &mut world);
    assert_eq!((wheel.int(1), wheel.int(4), wheel.flag(9), wheel.sub(6).msgs(4).count()), (Some(3), Some(3), true, 10));
    assert_eq!((1..=60).map(|level| wheels::wheel(level).iter().map(|sector| sector.chance).sum::<i64>()).max(), Some(100));
    let turn = |ann: &mut Phone, world: &mut World, sector: &str| ann.ask(world, 215, 156, msg! { 1 => "", 2 => 1, 3 => sector, 4 => "", 5 => "" }).sub(5).sub(129).clone();
    ann.me(&mut world).orbs = 30;
    let after = turn(&mut ann, &mut world, "3");
    assert_eq!((ann.me(&mut world).orbs, after.int(1), after.flag(9), after.sub(6).sub(5).int(4)), (35, Some(3), false, Some(10)));
    // Without payment and with another's sector nothing comes up
    turn(&mut ann, &mut world, "3");
    turn(&mut ann, &mut world, "99");
    assert_eq!((ann.me(&mut world).orbs, spinner::spent(ann.me(&mut world))), (35, 1));
    for left in [30, 15] {
        ann.ask(&mut world, 217, 158, msg! { 1 => 1 });
        turn(&mut ann, &mut world, "3");
        assert_eq!(ann.me(&mut world).orbs, left);
    }
    ann.ask(&mut world, 217, 158, msg! { 1 => 1 });
    let after = turn(&mut ann, &mut world, "3");
    assert_eq!((ann.me(&mut world).orbs, after.int(1), after.int(4)), (15, Some(2), Some(0)));
    assert!(after.int(2).is_some_and(|left| left > 23 * 3_600_000));
    ann.me(&mut world).spinner.at -= DAY;
    assert!(seen(&mut ann, &mut world).flag(9));
}

#[test]
fn contracts_open_day_by_day_and_pay_for_fame() {
    use crate::rules::contracts::{self as spec, FAME, MARKS};
    use crate::rules::goals::Goal;
    const TUESDAY: f64 = 1_798_502_400.0 + 3.0 * HOUR; // 29 December 2026
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let state = |ann: &mut Phone, world: &mut World| ann.ask(world, 218, 159, Msg::default()).sub(answer::CONTRACTS).clone();
    let take = |ann: &mut Phone, world: &mut World, week: &str, day: i64, tier: i64| {
        ann.ask(world, 219, 160, msg! { 1 => week, 2 => day + 1, 3 => format!("{day}-{tier}") }).sub(fields::USER).sub(130).clone()
    };
    let mark = |ann: &mut Phone, world: &mut World, week: &str, mark: i64| ann.ask(world, 220, 161, msg! { 1 => week, 2 => mark }).sub(fields::USER).sub(130).clone();
    let state_fresh = |ann: &mut Phone, world: &mut World| ann.ask(world, 8, 14, Msg::default()).flag(answer::FRESH);
    let easy = |me: &mut Account, day: usize| me.contracts.days[day].iter_mut().for_each(|task| *task = Task { kind: Goal::Stones, need: 2, from: 0, taken: false, missed: false });
    let week = clock::at(TUESDAY, || {
        assert_eq!(spec::date(now()).1, 0);
        assert!(ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).get(130).is_none(), "there are no contracts before level seven");
        ann.me(&mut world).level = spec::LEVEL;
        let shown = ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).sub(130).clone();
        assert!(shown.sub(2) == state(&mut ann, &mut world).sub(2) && shown.text(1) == state(&mut ann, &mut world).text(1));
        assert_eq!((shown.msgs(2).count(), shown.msgs(3).count(), shown.int(6)), (7, 5, Some(1)));
        assert!(shown.msgs(2).all(|day| day.msgs(2).count() == 3 && day.msgs(2).all(|task| task.int(2) == Some(0) && task.int(3) > Some(0) && !task.flag(6) && !task.text(8).is_empty())));
        let me = ann.me(&mut world);
        easy(me, 0);
        easy(me, 1);
        me.count("stones", 2);
        let week = shown.text(1).to_owned();
        let gold = ann.me(&mut world).gold;
        // Done: can be claimed, once; tomorrow's is still locked, another week's does not count
        assert_eq!(take(&mut ann, &mut world, "contracts-0", 0, 0).int(4), Some(0));
        assert_eq!(take(&mut ann, &mut world, &week, 1, 0).int(4), Some(0));
        let shown = take(&mut ann, &mut world, &week, 0, 0);
        let first = shown.msgs(2).next().unwrap().msgs(2).next().unwrap().clone();
        assert_eq!((shown.int(4), first.flag(5), first.flag(6)), (Some(FAME[0]), true, true));
        assert_eq!(take(&mut ann, &mut world, &week, 0, 0).int(4), Some(FAME[0]));
        assert!(ann.me(&mut world).gold > gold);
        // Milestone: first there are not enough tokens, then the reward is given once
        assert!(!mark(&mut ann, &mut world, &week, 0).msgs(3).next().unwrap().flag(2));
        take(&mut ann, &mut world, &week, 0, 1);
        let shown = take(&mut ann, &mut world, &week, 0, 2);
        assert!(shown.int(4) >= Some(MARKS[0]) && shown.msgs(2).next().unwrap().flag(4));
        let gold = ann.me(&mut world).gold;
        assert!(mark(&mut ann, &mut world, &week, 0).msgs(3).next().unwrap().flag(2));
        let richer = ann.me(&mut world).gold;
        mark(&mut ann, &mut world, &week, 0);
        assert!(richer > gold && ann.me(&mut world).gold == richer);
        week
    });
    // A new day counts deeds from zero
    clock::at(TUESDAY + DAY, || {
        let shown = ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).sub(130).clone();
        assert_eq!((shown.int(6), shown.msgs(2).nth(1).unwrap().msgs(2).next().unwrap().int(2)), (Some(2), Some(0)));
        // What was done is not in the player's record but in another answer: the game learns it is time to refresh it
        assert!(!state_fresh(&mut ann, &mut world));
        ann.me(&mut world).count("stones", 2);
        assert!(state_fresh(&mut ann, &mut world));
        easy(ann.me(&mut world), 2);
        take(&mut ann, &mut world, &week, 1, 0);
        ann.me(&mut world).contracts.days[1][2].need = 5;
    });
    // The day is over: what was done can still be claimed, and what was not is lost, even if the counter catches up later
    clock::at(TUESDAY + 2.0 * DAY, || {
        let flags = |shown: &Msg| shown.msgs(2).nth(1).unwrap().msgs(2).map(|task| (task.flag(5), task.flag(6), task.flag(9))).collect::<Vec<_>>();
        let shown = state(&mut ann, &mut world);
        assert_eq!(flags(&shown), [(true, true, false), (false, true, false), (false, false, true)]);
        ann.me(&mut world).count("stones", 9);
        let fame = shown.int(4).unwrap();
        take(&mut ann, &mut world, &week, 1, 2);
        let shown = take(&mut ann, &mut world, &week, 1, 1);
        assert_eq!((shown.int(4), flags(&shown)[2]), (Some(fame + FAME[1]), (false, false, true)));
    });
    // A new week: what was ready from the past one is counted automatically, the quests are different
    clock::at(TUESDAY + 7.0 * DAY, || {
        let gold = ann.me(&mut world).gold;
        let shown = state(&mut ann, &mut world);
        assert_eq!((shown.text(1) != week, shown.int(4), shown.int(6)), (true, Some(0), Some(1)));
        assert!(ann.me(&mut world).gold > gold);
    });
    // In every week the daily quests are different, the maze and the guild only for those who have them
    for _ in 0..200 {
        for (has_maze, has_guild) in [(false, false), (true, true)] {
            for today in spec::draw(has_maze, has_guild) {
                assert!(today[0] != today[1] && today[1] != today[2] && today[0] != today[2]);
                assert!(!today[..2].contains(&Goal::Mazes) && (has_maze || today[2] != Goal::Mazes) && (has_guild || !today.contains(&Goal::Donations)));
            }
        }
    }
}

#[test]
fn thief_pass_gives_stars_for_missions_and_prizes_for_stars() {
    use crate::rules::pass::{self as spec, BOOST_PRICE, PREMIUM, STARS, mark};
    use crate::rules::goals::Goal;
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let look = |ann: &mut Phone, world: &mut World, order: i64, what: &str| ann.ask(world, 209, 152, msg! { 1 => order, 2 => what }).sub(113).clone();
    let activity = ann.ask(&mut world, 14, 14, Msg::default()).sub(answer::CONFIG).sub(172).sub(11).sub(1).clone();
    assert!(activity.sub(2).int(1) == Some(0) && activity.sub(2).int(2) > Some(0)); // the times are a countdown
    assert!(activity.flag(1) && activity.int(3) == Some(costumes::LESSON)); // the game checks the required lesson by itself
    ann.me(&mut world).tutorial.retain(|lesson| *lesson != costumes::LESSON);
    assert!(!pass::opened(ann.me(&mut world)));
    ann.me(&mut world).tutorial.push(costumes::LESSON);
    ann.me(&mut world).level = 5;
    let shown = look(&mut ann, &mut world, 1, "");
    assert_eq!((shown.msgs(1).count(), shown.sub(4).msgs(4).count(), shown.sub(8).msgs(7).count()), (3, 40, 4));
    // First mission: done, can be claimed, once
    let tasks = |kind: Goal, me: &Account| (0..3).map(|_| Task { kind, need: 2, from: me.counts.get("stones").copied().unwrap_or(0), taken: false, missed: false }).collect::<Vec<_>>();
    let me = ann.me(&mut world);
    (me.pass.tasks, me.orbs) = (tasks(Goal::Stones, me), 1000);
    assert_eq!(look(&mut ann, &mut world, 4, "0").sub(4).int(1), Some(0), "not done yet");
    ann.me(&mut world).count("stones", 2);
    let shown = look(&mut ann, &mut world, 4, "0");
    assert_eq!((shown.sub(4).int(1), shown.msgs(1).map(|one| one.int(9)).collect::<Vec<_>>()), (Some(STARS[0]), vec![Some(3), Some(2), Some(2)]));
    assert_eq!(look(&mut ann, &mut world, 4, "0").sub(4).int(1), Some(STARS[0]));
    // Milestone: the prize comes in a parcel, premium catches up on what is already passed
    look(&mut ann, &mut world, 4, "1");
    let shown = look(&mut ann, &mut world, 4, "2");
    let picks = ann.me(&mut world).picks();
    assert_eq!((shown.sub(4).int(1), shown.msgs(11).count(), shown.msgs(11).next().and_then(|note| note.int(2))), (Some(STARS.iter().sum()), 1, Some(105)));
    let note = shown.msgs(11).next().unwrap().text(1).to_owned();
    ann.ask(&mut world, 38, 14, Msg::default());
    user::open_parcel(ann.me(&mut world), &note);
    assert_eq!(ann.me(&mut world).picks(), picks + 50);
    ann.me(&mut world).orbs = PREMIUM;
    // The game buys premium as a promotion
    let offers = |ann: &mut Phone, world: &mut World| ann.ask(world, 38, 14, Msg::default()).sub(fields::USER).msgs(61).any(|one| one.text(1) == "pass");
    assert!(offers(&mut ann, &mut world));
    let sold = ann.ask(&mut world, 138, 104, msg! { 1 => "pass" }).sub(answer::PARCELS).msgs(1).next().unwrap().clone();
    assert_eq!((sold.text(1), sold.int(2), ann.me(&mut world).pass.premium, offers(&mut ann, &mut world)), ("sold-1", Some(62), true, false));
    let me = ann.me(&mut world);
    (me.pass.premium, me.pass.premium_given, me.orbs) = (false, 0, PREMIUM + 1000);
    me.parcels.clear();
    let shown = look(&mut ann, &mut world, 3, "");
    assert_eq!((ann.me(&mut world).orbs, shown.flag(5), shown.msgs(11).next().and_then(|note| note.int(2))), (1000, true, Some(106)));
    look(&mut ann, &mut world, 3, "");
    look(&mut ann, &mut world, 2, "");
    assert_eq!((ann.me(&mut world).orbs, look(&mut ann, &mut world, 1, "").real(10)), (1000 - BOOST_PRICE, Some(1.1)));
    // The last boost step is temporary
    for _ in 1..12 {
        look(&mut ann, &mut world, 2, "");
    }
    assert_eq!((ann.me(&mut world).orbs, look(&mut ann, &mut world, 1, "").real(10)), (1000 - 10 * BOOST_PRICE, Some(1.5)));
    ann.me(&mut world).pass.boost_until -= spec::BOOST_TOP;
    assert_eq!(look(&mut ann, &mut world, 1, "").real(10), Some(1.3));
    pass::set_boost(ann.me(&mut world), 50);
    // A new day: what was done yesterday is counted, the missions are different; they can also be finished for orbs
    let me = ann.me(&mut world);
    me.pass.tasks = tasks(Goal::Stones, me);
    me.count("stones", 2);
    me.pass.day -= 1;
    let shown = look(&mut ann, &mut world, 1, "");
    assert_eq!(shown.sub(4).int(1), Some(STARS.iter().map(|stars| stars + stars * 210 / 100).sum()));
    assert!(shown.msgs(1).all(|one| one.int(9) == Some(1)));
    let orbs = ann.me(&mut world).orbs;
    let shown = look(&mut ann, &mut world, 5, "2");
    assert_eq!((ann.me(&mut world).orbs, shown.msgs(1).nth(2).and_then(|one| one.int(9))), (orbs - 75, Some(2)));
    assert_eq!((spec::hurry(1, 98, 100), spec::hurry(0, 1, 100)), (49, 1));
    assert_eq!((spec::reached(mark(3) - 1), spec::reached(mark(4)), spec::reached(spec::MOST)), (2, 4, spec::MARKS));
    // A new season: everything starts over, and parcels stay
    let notes = ann.me(&mut world).parcels.len();
    ann.me(&mut world).pass.season -= 1;
    let shown = look(&mut ann, &mut world, 1, "");
    assert_eq!((shown.sub(4).int(1), shown.flag(5), shown.real(10)), (Some(0), false, Some(0.0)));
    assert!(ann.me(&mut world).parcels.len() >= notes);
    // Break between seasons: there is no button, what was ready is counted, and then everything starts over
    let (number, ends) = spec::season(now());
    let me = ann.me(&mut world);
    me.pass.tasks = tasks(Goal::Stones, me);
    me.count("stones", 2);
    clock::at(ends + HOUR, || {
        ann.ask(&mut world, 38, 14, Msg::default());
        let me = ann.me(&mut world);
        assert_eq!((me.pass.season, me.pass.stars, me.pass.tasks.len(), pass::opened(me)), (number, STARS.iter().sum(), 0, false));
    });
    clock::at(ends + spec::REST + HOUR, || {
        ann.ask(&mut world, 38, 14, Msg::default());
        let me = ann.me(&mut world);
        assert_eq!((me.pass.season, me.pass.stars, me.pass.tasks.len(), pass::opened(me)), (number + 1, 0, 3, true));
    });
    // The costume at the end of premium is different every season, and it exists in the game
    let suits: BTreeSet<&str> = (1..=20).map(spec::costume).collect();
    assert!(suits.len() == 20 && suits.iter().all(|id| costumes::costume(id).is_some()));
}

#[test]
fn thieves_race_for_a_common_goal() {
    let mut world = world(0);
    bots::create::add(&mut world, 12, &[1]);
    let ids: Vec<Id> = world.bots().map(|bot| bot.id.clone()).collect();
    ids.iter().for_each(|id| world.edit(id).unwrap().level = 6);
    let (mut ann, mut bob) = (Phone::grown(&mut world, "Ann", 3, &[100]), Phone::grown(&mut world, "Bob", 3, &[100]));
    assert!(!ann.login(&mut world).sub(5).has(125) && world.races.is_empty(), "there are no races before level five");
    for one in [&ann, &bob] {
        one.me(&mut world).level = 7;
    }
    let look = |one: &mut Phone, world: &mut World, order: i64| one.ask(world, 202, 149, msg! { 1 => order, 2 => false, 3 => false }).sub(111).clone();
    // The race starts by itself, and the second person joins the same one
    let shown = look(&mut ann, &mut world, 1);
    assert_eq!((shown.msgs(1).count(), shown.msgs(1).filter(|row| row.flag(5)).count(), world.races.len()), (3, 1, 1));
    assert_eq!((look(&mut bob, &mut world, 1).msgs(1).count(), world.races.len()), (3, 1));
    let race = world.races.values().next().unwrap().clone();
    assert!([&ann.id, &bob.id].iter().all(|id| race.racers.contains(id)));
    assert!(ann.login(&mut world).sub(5).sub(125).flag(2));
    // The game shows the colour that the server counts
    let mut paint = |colour| {
        world.races.values_mut().next().unwrap().goal = Goal { kind: Kind::Coloured, colour };
        (look(&mut ann, &mut world, 1).ints(11), ann.login(&mut world).sub(5).sub(125).ints(6))
    };
    assert_eq!((paint(3), paint(1)), ((vec![3], vec![3]), (vec![1], vec![1])));
    world.races.values_mut().next().unwrap().goal = race.goal;
    // The account was restored from a copy that has no race yet: it is still in the list only once
    bob.me(&mut world).runner = Runner::default();
    look(&mut bob, &mut world, 1);
    assert_eq!(world.races.values().flat_map(|race| &race.racers).filter(|id| **id == bob.id).count(), 1);
    let race = world.races.values().next().unwrap().clone();
    // Only what was done after the start counts
    let push = |world: &mut World, id: &str, amount: i64| world.edit(id).unwrap().count(&race.goal.counter(), amount);
    let home = |one: &mut Phone, world: &mut World| one.login(world).sub(5).sub(125).clone();
    push(&mut world, &ann.id, 1);
    let shown = home(&mut ann, &mut world);
    assert_eq!((shown.int(3), shown.int(4)), (Some(race.goal.tokens()), Some(race.need)));
    assert_eq!(home(&mut ann, &mut world).int(3), Some(race.goal.tokens()), "the badge can't come from anywhere without new points");
    push(&mut world, &bob.id, race.need);
    look(&mut bob, &mut world, 1);
    let shown = look(&mut ann, &mut world, 1);
    let first = shown.msgs(1).next().unwrap().clone();
    assert_eq!((first.text(8), first.flag(10), first.int(3), first.int(1)), (bob.id.as_str(), true, Some(race.need), Some(0)));
    let note = bob.login(&mut world).sub(5).msgs(26).find(|note| note.int(2) == Some(100)).unwrap().clone();
    let prize: Vec<Msg> = note.sub(31).msgs(2).cloned().collect();
    assert_eq!((prize[0].int(1), prize[0].int(31), prize[0].flag(33), prize[1].sub(6).int(1)), (Some(33), Some(0), true, Some(6000)));
    bob.ask(&mut world, 39, 41, msg! { 1 => note.text(1) });
    assert!(bob.me(&mut world).gems.iter().any(|gem| gem.value == 6000));
    // Time is up. Whoever did not make it rests without a prize, but can pay and start a new one
    let bot = race.racers.iter().find(|id| ids.contains(id)).unwrap();
    push(&mut world, bot, race.need);
    world.with(bot, race_game::settle);
    assert_eq!(world.races.len(), 1, "the third prize still waits");
    world.races.values_mut().next().unwrap().ends = now();
    race_game::close_due(&mut world);
    let shown = look(&mut ann, &mut world, 1);
    assert_eq!((world.races.len(), shown.msgs(1).count(), shown.flag(12), shown.sub(8).int(2)), (0, 0, true, Some(50)));
    assert!(shown.int(5).is_some_and(|rest| rest > 23 * 3_600_000));
    let note = ann.login(&mut world).sub(5).msgs(26).find(|note| note.int(2) == Some(100)).unwrap().clone();
    assert_eq!((note.sub(31).msgs(2).count(), note.sub(31).msgs(2).next().unwrap().flag(33)), (1, false));
    ann.me(&mut world).orbs = 50;
    assert_eq!((look(&mut ann, &mut world, 2).msgs(1).count() > 1, ann.me(&mut world).orbs, world.races.len()), (true, 0, 1));
    // Time is up, and a deleted participant gets in nobody's way
    world.remove(&ann.id);
    world.races.values_mut().next().unwrap().ends = now();
    race_game::close_due(&mut world);
    assert!(world.races.is_empty() && world.bots().all(|bot| bot.runner.race.is_none()));
}

#[test]
fn daily_quests_make_a_key_to_the_maze() {
    let mut world = world(1);
    let mut phone = seeker(&mut world);
    let info = phone.login(&mut world).sub(fields::USER).clone();
    assert_eq!(info.msgs(81).map(|quest| (quest.int(1), quest.int(3))).collect::<Vec<_>>(), [(Some(0), Some(2)), (Some(1), Some(2)), (Some(2), Some(2))]);
    phone.ask(&mut world, 45, 45, msg! { 1 => rules::missions::OPENS_TREE });
    assert_eq!(phone.me(&mut world).tears, 5);
    let seen = phone.ask(&mut world, 92, 15, Msg::default());
    assert_eq!(seen.sub(fields::USER).text(1), phone.id, "the game crashes without the player in the answer");
    assert!(phone.me(&mut world).quests.list.iter().all(|quest| quest.state == QuestState::Active));
    // The raid counts towards exactly those quests it concerns
    let me = phone.me(&mut world);
    for (quest, kind) in me.quests.list.iter_mut().zip(["PASS_DUNGEONS", "COLLECT_3STARS", "GOLD_STEALER"]) {
        (quest.kind, quest.need) = (kind.into(), if kind == "GOLD_STEALER" { 1_000_000 } else { 1 });
    }
    raid::passed(me, 700, 2, 0, false, &[]);
    assert_eq!(me.quests.list.iter().map(|quest| (quest.have, quest.state)).collect::<Vec<_>>(), [(1, QuestState::Done), (0, QuestState::Active), (700, QuestState::Active)]);
    // The player gets a key part on looking; a taken slot stays until morning or until a purchase
    phone.ask(&mut world, 92, 15, Msg::default());
    let me = phone.me(&mut world);
    assert_eq!((me.quests.parts, me.quests.list[0].state, me.quests.list.len()), (1, QuestState::Taken, 3));
    me.orbs = rules::quests::PRICE;
    phone.ask(&mut world, 91, 90, msg! { 1 => 0 });
    phone.ask(&mut world, 91, 90, msg! { 1 => 1 });
    let me = phone.me(&mut world);
    let list: Vec<_> = me.quests.list.iter().map(|quest| (quest.slot, quest.state)).collect();
    assert_eq!((me.orbs, list), (0, vec![(0, QuestState::New), (1, QuestState::Active), (2, QuestState::Active)]), "not enough orbs for the second one");
    // In the morning there are new quests, and the key stays
    world.clock = Some(now() + DAY);
    let me = phone.me(&mut world);
    clock::at(now() + DAY, || quests::settle(me));
    assert_eq!((me.quests.parts, me.quests.list.len(), me.quests.list.iter().all(|quest| quest.state == QuestState::New)), (1, 3, true));
    world.clock = None;
    // Without a key one cannot enter the maze, with a key once
    phone.ask(&mut world, 94, 15, Msg::default());
    assert!(phone.me(&mut world).maze.is_none());
    phone.me(&mut world).quests.parts = rules::quests::PARTS;
    phone.ask(&mut world, 94, 15, Msg::default());
    let me = phone.me(&mut world);
    (me.tears, me.orbs) = (0, 15);
    assert_eq!((me.quests.parts, me.maze.is_some()), (0, true));
    let done = phone.ask(&mut world, 95, 91, msg! { 1 => 3 });
    let spinner = done.sub(fields::MAZE).msgs(2).next().unwrap().clone();
    assert_eq!((done.sub(fields::MAZE).sub(1).int(4), spinner.int(3)), (Some(15), Some(5)));
    phone.ask(&mut world, 95, 91, msg! { 1 => 3 }); // the same run does not count a second time
    let again = phone.ask(&mut world, 96, 15, Msg::default()).sub(fields::MAZE_SPIN).msgs(1).next().unwrap().int(3);
    phone.ask(&mut world, 96, 15, Msg::default());
    phone.ask(&mut world, 96, 15, Msg::default());
    let me = phone.me(&mut world);
    assert_eq!((me.tears, again, me.orbs, me.maze.as_ref().unwrap().spins), (15, Some(10), 0, 2));
    let sector = me.maze.as_ref().unwrap().prize.clone().unwrap();
    let before = (me.gold, me.orbs, me.tears, me.spare_picks);
    phone.ask(&mut world, 97, 15, Msg::default());
    let me = phone.me(&mut world);
    assert!(me.maze.is_none() && (me.gold, me.orbs, me.tears, me.spare_picks) != before, "{sector}");
    assert!(me.missions.as_ref().unwrap().ready.contains(&"PASS_MAZE".to_owned()));
}

/// A week of rewards, the key and the chest. A missed day starts the week over, but the keys stay.
#[test]
fn daily_rewards_open_the_weekly_chest() {
    use rules::daily::{DAYS, chest, inside};
    let mut world = world(0);
    let mut phone = Phone::grown(&mut world, "Thief", 2, &[4_500, 400]);
    let info = phone.login(&mut world).sub(fields::USER).clone();
    let state = |info: &Msg| (info.sub(102).sub(1).int(1), info.sub(102).sub(1).int(2), info.sub(102).sub(2).int(1), info.sub(102).sub(2).int(2));
    assert_eq!(state(&info), (Some(0), Some(0), Some(0), Some(1)));
    let config = &rules().config;
    assert_eq!(config.sub(166).msgs(2).count(), DAYS.len(), "an extra reward would cover the key, and without it the game would show the first one");
    // No reward the second time in a day, but the player is in the answer
    phone.me(&mut world).level = 2;
    let gold = phone.me(&mut world).gold;
    let got = phone.ask(&mut world, 121, 15, Msg::default()).sub(fields::DAILY).clone();
    let times = got.int(3).unwrap();
    assert_eq!((got.sub(2).sub(2).int(1), phone.me(&mut world).gold), (Some(10_000 * times), gold + 10_000 * times));
    assert_eq!(state(got.sub(1)), (Some(1), Some(-1), Some(0), Some(1)));
    let again = phone.ask(&mut world, 121, 15, Msg::default()).sub(fields::DAILY).clone();
    assert!(!again.has(2) && again.sub(1).text(1) == phone.id && phone.me(&mut world).gold == gold + 10_000 * times);
    // The remaining days; on the seventh the key opens the chest
    for done in 1..7 {
        phone.me(&mut world).daily.last -= 1;
        let before = phone.me(&mut world).clone();
        let got = phone.ask(&mut world, 121, 15, Msg::default()).sub(fields::DAILY).clone();
        let (me, times) = (phone.me(&mut world).clone(), got.int(3).unwrap());
        match done {
            1 | 3 => assert_eq!(me.picks() - before.picks(), if done == 1 { 30 } else { 50 } * times),
            2 | 4 => assert_eq!(me.potions.values().sum::<i64>() - before.potions.values().sum::<i64>(), 2 * times),
            5 => assert_eq!(me.orbs - before.orbs, 20 * times),
            _ => assert_eq!((me.orbs - before.orbs, me.gold - before.gold, me.tears - before.tears, me.emeralds - before.emeralds, times), {
                let gift = inside(1, me.level);
                (gift.orbs, gift.gold, gift.tears, gift.emeralds, 1)
            }),
        }
    }
    let info = phone.ask(&mut world, 38, 15, Msg::default()).sub(fields::USER).clone();
    assert_eq!(state(&info), (Some(0), Some(-1), Some(0), Some(2)), "the week is over, the new chest has two locks");
    // A key without a chest: no rewards in the answer
    let me = phone.me(&mut world);
    (me.daily.days, me.daily.last) = (6, me.daily.last - 1);
    let got = phone.ask(&mut world, 121, 15, Msg::default()).sub(fields::DAILY).clone();
    assert!(!got.has(2));
    assert_eq!(state(got.sub(1)), (Some(0), Some(-1), Some(1), Some(2)));
    // A missed day
    let me = phone.me(&mut world);
    (me.daily.days, me.daily.last) = (4, me.daily.last - 2);
    let info = phone.ask(&mut world, 38, 15, Msg::default()).sub(fields::USER).clone();
    assert_eq!(state(&info), (Some(0), Some(0), Some(1), Some(2)));
    // All four chests take ten weeks, after that there are always four locks; at the top it is as in the wiki's record
    assert_eq!([0, 1, 3, 6, 10, 14].map(chest), [(0, 1), (0, 2), (0, 3), (0, 4), (0, 4), (0, 4)]);
    let top = inside(4, 51);
    assert_eq!((top.gold, top.orbs, top.emeralds, top.tears), (200_000, 50, 70, 150));
}

#[test]
fn missions_keep_their_rows_and_start_from_zero() {
    let mut world = world(0);
    let mut phone = Phone::grown(&mut world, "Thief", 2, &[4_500, 400]);
    let me = phone.me(&mut world);
    (me.rituals, me.mined) = (40, 90);
    me.counts = [("gold", 900_000), ("stones", 60), ("edits", 7)].map(|(name, count)| (name.to_owned(), count)).into();
    me.missions = Some(Missions { done: rules::rules().missions.first.iter().map(|one| (one.id.clone(), 1)).collect(), ..Missions::default() });
    let rows = |info: &Msg| info.msgs(34).map(|row| (row.text(1).to_owned(), row.int(3).unwrap())).collect::<Vec<_>>();
    let mut before = rows(&phone.login(&mut world).sub(fields::USER).clone());
    let mut seen = std::collections::BTreeSet::new();
    for step in 0..40 {
        assert_eq!(before.len(), 3);
        let place = step % 3;
        let id = before[place].0.clone();
        let one = rules::missions::mission(&id).unwrap();
        // We complete the mission honestly: as much as its level asks for
        let me = phone.me(&mut world);
        let level = me.missions.as_ref().unwrap().done.get(&id).copied().unwrap_or(0) as usize;
        let goal = one.goals[level];
        match one.count.as_str() {
            "rituals" => me.rituals += goal,
            "mined" => me.mined += goal,
            "rating" => me.gems[0].value = goal,
            "door" => drop(me.castle.insert(rules::castle::LOCK.into(), goal - 1)),
            "picks" => drop(me.castle.insert(rules::castle::PICKS_MOST.into(), goal - 1)),
            "stars" => drop(me.solo.insert(1000, crate::account::Solo { stars: goal, ..Default::default() })),
            other => me.count(other, goal),
        }
        phone.ask(&mut world, 38, 15, Msg::default());
        assert_eq!(phone.me(&mut world).missions.as_ref().unwrap().ready, [id.clone()], "only the completed one is ready");
        let after = rows(phone.ask(&mut world, 45, 45, msg! { 1 => &id }).sub(fields::USER));
        for (n, (old, new)) in before.iter().zip(&after).enumerate() {
            assert!(if n == place { old.0 != new.0 } else { old.0 == new.0 }, "line {n}: {old:?} -> {new:?}");
        }
        let fresh = rules::missions::mission(&after[place].0).unwrap();
        assert!(fresh.is_total() || after[place].1 == 0, "{:?}", after[place]);
        assert!(phone.me(&mut world).missions.as_ref().unwrap().ready.is_empty(), "the mission appeared already completed");
        seen.insert(id);
        before = after;
    }
    assert_eq!(seen.len(), rules::rules().missions.later.len(), "not all missions have been in the list");
}
