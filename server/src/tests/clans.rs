//! Guilds, battles and arenas.

use super::*;

fn manage(phone: &mut Phone, world: &mut World, guild: &str, action: i64, whom: &str) -> Msg {
    let answer = phone.ask(world, 69, 66, msg! { 1 => guild, 2 => action, 3 => whom });
    answer.sub(fields::GUILD_MANAGED).clone()
}

/// Guild experience and gem retrieval are asked for only if every member can do it, and they are counted.
#[test]
fn guild_goals_come_only_to_those_who_can_reach_them() {
    let mut world = world(0);
    bots::create::add(&mut world, 6, &[1]);
    let mut ann = guildsman(&mut world, "Ann", &[100, 100, 100]);
    ann.me(&mut world).level = 7;
    let ids: Vec<Id> = world.bots().map(|bot| bot.id.clone()).collect();
    ids.iter().for_each(|id| world.edit(id).unwrap().level = 6);
    let special = |world: &World| world.races.values().filter(|race| matches!(race.goal.kind, Kind::Guild | Kind::Saved)).count();
    let again = |world: &mut World, ann: &mut Phone| {
        world.races.clear();
        ids.iter().for_each(|id| world.edit(id).unwrap().runner = Runner::default());
        ann.me(world).runner = Runner::default();
        world.with(&ann.id, race_game::begin).unwrap()
    };
    world.guilds.clear();
    for _ in 0..60 {
        assert!(again(&mut world, &mut ann));
        assert_eq!(special(&world), 0, "there are no such goals without a guild");
    }
    ann.me(&mut world).gold = 1_000_000;
    world.with(&ann.id, |world, me| guild::found(world, me, "Owls", 1, 0, "ru")).unwrap().unwrap();
    let members: Vec<_> = ids.iter().map(|id| guild::newcomer(&world.accounts[id], Role::Member, 0)).collect();
    world.guilds.get_mut("Owls").unwrap().members.extend(members);
    let until = |world: &mut World, ann: &mut Phone, kind: Kind| (0..400).any(|_| again(world, ann) && world.races.values().any(|race| race.goal.kind == kind));
    assert!(until(&mut world, &mut ann, Kind::Guild));
    let points = |world: &World, id: &Id| race_game::points(&world.accounts[id], world.races.values().next().unwrap());
    world.my_guild(&ann.id).unwrap().member_mut(&ann.id).unwrap().cards = vec![Some(Cost::Gold(5000)), None, None];
    assert!(world.with(&ann.id, |world, me| guild::donate(world, me, 1)).unwrap());
    assert_eq!(points(&world, &ann.id), 50);
    assert!(!until(&mut world, &mut ann, Kind::Saved), "nothing to retrieve");
}

#[test]
fn guild_is_created_joined_and_ruled() {
    let mut world = world(0);
    let (mut ann, mut bob) = (guildsman(&mut world, "Ann", &[500, 400, 300]), guildsman(&mut world, "Bob", &[900, 100, 100]));
    let create = msg! { 1 => "Owls", 2 => 1, 3 => 7, 4 => 1000, 5 => "ru" };
    let made = ann.ask(&mut world, 52, 63, create.clone());
    assert_eq!((made.sub(fields::MY_GUILD).sub(1).sub(1).text(1), ann.me(&mut world).gold), ("Owls", 100_000));
    assert!(bob.ask(&mut world, 52, 63, msg! { 1 => "owls", 2 => 1, 3 => 7, 4 => 0 }).has(fields::ERROR)); // the name is taken
    // Without 23 and 54 together the game decides there is no guild
    let info = ann.login(&mut world).sub(5).clone();
    assert_eq!((info.sub(23).text(1), info.int(54), info.flag(51)), ("Owls", Some(1), true));

    for (kind, field, body, reply) in [(65, 70, Msg::default(), 29), (35, 75, msg! { 1 => 0 }, 21), (33, 78, msg! { 1 => "OWL" }, 39)] {
        assert_eq!(bob.ask(&mut world, kind, field, body).sub(reply).msgs(1).next().unwrap().sub(1).text(1), "Owls", "request {kind}");
    }
    bob.me(&mut world).gems.truncate(2);
    bob.me(&mut world).gems[0].value = 100;
    assert_eq!(bob.ask(&mut world, 69, 66, msg! { 1 => "Owls", 2 => 6 }).sub(fields::ERROR).int(1), Some(22)); // not enough rating
    bob.me(&mut world).gems[0].value = 1000;
    let joined = manage(&mut bob, &mut world, "Owls", 6, "");
    assert!(joined.flag(1) && joined.sub(2).msgs(2).count() == 2);
    assert!(!joined.sub(2).msgs(2).last().unwrap().flag(2)); // in a small guild a newcomer fights at once
    bob.me(&mut world).gems[0].value = 1300;
    assert_eq!(bob.login(&mut world).sub(fields::USER).int(59), Some(0), "there is no opponent yet, the battle has not started");
    world.guilds.get_mut("Owls").unwrap().rival = Some("Moles".into()); // the battle bonus is shown on the map, and it can be negative
    assert_eq!(bob.login(&mut world).sub(fields::USER).int(59), Some(300));
    assert_eq!(user::after_raid(&world, &world.accounts[&bob.id]).int(16), Some(300));
    bob.me(&mut world).gems[0].value = 900;
    assert_eq!(bob.login(&mut world).sub(fields::USER).int(59), Some(-100));
    let fresh = |world: &World| [4, 5].map(|others| guild::newcomer(&world.accounts[&bob.id], crate::guild::Role::Member, others).fresh);
    assert_eq!(fresh(&world), [false, false]); // and in one's first guild, even in a big one
    world.edit(&bob.id).unwrap().count("guilds", 1);
    assert_eq!(fresh(&world), [false, true]);
    // A newcomer sees their own bonus too, and it counts towards the guild's score from the next battle
    bob.me(&mut world).gems[0].value = 1300;
    for (fresh, score) in [(false, 300), (true, 0)] {
        world.guilds.get_mut("Owls").unwrap().member_mut(&bob.id).unwrap().fresh = fresh;
        assert_eq!((bob.login(&mut world).sub(fields::USER).int(59), guild::score(&world, None, &world.guilds["Owls"])), (Some(300), score));
    }
    world.guilds.get_mut("Owls").unwrap().member_mut(&bob.id).unwrap().fresh = false;

    assert!(!manage(&mut bob, &mut world, "Owls", 8, &ann.id).flag(1)); // a member cannot kick out the leader
    assert!(manage(&mut ann, &mut world, "Owls", 11, &bob.id).flag(1));
    assert_eq!(world.guild_of(&bob.id).unwrap().1.member(&bob.id).unwrap().role, Role::Officer);
    assert!(manage(&mut ann, &mut world, "Owls", 10, &bob.id).flag(1));
    assert_eq!(world.guilds["Owls"].leader().unwrap().id, bob.id);
    assert!(manage(&mut bob, &mut world, "Owls", 8, &ann.id).flag(1));
    let note = ann.login(&mut world).sub(5).msgs(26).find(|note| note.int(2) == Some(16)).cloned().unwrap();
    assert_eq!(note.sub(15).text(1), "Owls");
    assert!(world.guild_of(&ann.id).is_none());
    // From one's own guild into another: first a question, and it contains only the name of one's own
    (ann.me(&mut world).gold, ann.me(&mut world).glory) = (300_000, 50);
    ann.ask(&mut world, 52, 63, msg! { 1 => "Moles", 2 => 1, 3 => 7, 4 => 0 });
    let asked = manage(&mut ann, &mut world, "Owls", 6, "");
    assert_eq!((asked.flag(1), asked.has(2), asked.text(3), ann.me(&mut world).glory), (false, false, "Moles", 50));
    world.guilds.get_mut("Owls").unwrap().least = 0;
    let moved = manage(&mut ann, &mut world, "Owls", 7, "");
    assert_eq!((moved.flag(1), moved.sub(2).sub(1).sub(1).text(1), ann.me(&mut world).glory, world.guilds.len()), (true, "Owls", 0, 1));
    assert!(manage(&mut ann, &mut world, "Owls", 9, "").flag(1));
    let lonely = ann.ask(&mut world, 67, 15, Msg::default());
    assert!(!lonely.has(fields::MY_GUILD) && lonely.sub(fields::ERROR).int(1) == Some(16), "the game draws an empty guild as your own");
    assert!(manage(&mut bob, &mut world, "Owls", 9, "").flag(1));
    assert!(world.guilds.is_empty());
}

#[test]
fn guild_talks_grows_and_sells() {
    let mut world = world(0);
    let (mut ann, mut bob) = (guildsman(&mut world, "Ann", &[500, 400, 300]), guildsman(&mut world, "Bob", &[900, 100, 100]));
    ann.ask(&mut world, 52, 63, msg! { 1 => "Owls", 2 => 1, 3 => 7, 4 => 0 });
    manage(&mut bob, &mut world, "Owls", 6, "");
    let heard = ann.ask(&mut world, 75, 76, msg! { 1 => " hello ", 2 => 0 }).sub(fields::CHAT).clone();
    let kinds: Vec<_> = heard.msgs(2).map(|line| (line.int(1).unwrap(), line.text(3).to_owned())).collect();
    assert_eq!(kinds, [(0, "hello".into()), (1, String::new())], "new lines come first");
    assert!(heard.msgs(2).all(|line| line.texts(6).len() == 2)); // with one word the game crashes
    assert_eq!(bob.ask(&mut world, 76, 77, msg! { 1 => heard.int(1).unwrap() }).sub(fields::CHAT).msgs(2).count(), 0); // old lines are not repeated

    let cards = ann.ask(&mut world, 153, 108, msg! { 1 => 1, 2 => false }).sub(fields::GUILD_CARDS).sub(1).clone();
    let price = cards.msgs(1).next().unwrap().sub(1).sub(1).int(2).unwrap();
    let gold = ann.me(&mut world).gold;
    let given = ann.ask(&mut world, 128, 108, msg! { 1 => 1 }).sub(fields::GUILD_GIVEN).clone();
    assert_eq!(ann.me(&mut world).gold, gold - price);
    assert_eq!(given.int(3), Some(world.guilds["Owls"].member(&ann.id).unwrap().given));
    ann.me(&mut world).gold = 0;
    ann.ask(&mut world, 128, 108, msg! { 1 => 1 });
    assert_eq!(given.int(3), Some(world.guilds["Owls"].xp)); // experience does not grow for free
    // At first the guild asks only for common ones, a rare one appears now and then, and the better it is, the less often
    assert_eq!(cards.msgs(1).map(|card| card.int(2).unwrap()).collect::<Vec<_>>(), [1]);
    let mut seen = [0; 3];
    for _ in 0..400 {
        let me = ann.me(&mut world);
        (me.gold, me.artifacts) = (1_000_000, [(4, 1)].into());
        world.guilds.get_mut("Owls").unwrap().level = 1;
        let cards = ann.ask(&mut world, 128, 108, msg! { 1 => 1 }).sub(fields::GUILD_GIVEN).sub(4).clone();
        cards.msgs(1).for_each(|card| seen[card.int(2).unwrap() as usize - 1] += 1);
        let left = [2, 3].map(|rarity| ann.ask(&mut world, 152, 108, msg! { 1 => rarity }).sub(fields::GUILD_CARDS).sub(1).msgs(1).count());
        assert_eq!(left[1], 1); // the bin removes the rare one, and the common one stays
    }
    assert!(seen[0] == 400 && seen[1] > 2 * seen[2] && seen[2] > 5 && seen[1] < 200, "{seen:?}");
    let guild = world.guilds.get_mut("Owls").unwrap();
    (guild.level, guild.xp) = (1, 0);

    let guild = world.guilds.get_mut("Owls").unwrap();
    guild::add_xp(guild, guilds::xp_needed(1) + guilds::xp_needed(2));
    assert_eq!(guild.level, 3);
    let lots = ann.ask(&mut world, 126, 9, Msg::default()).sub(fields::ARSENAL).clone();
    let open: Vec<_> = lots.msgs(1).filter(|lot| lot.msgs(6).all(|lock| lock.flag(2))).map(|lot| (lot.text(1).to_owned(), lot.int(5).unwrap())).collect();
    assert!(open.len() < lots.msgs(1).count());
    assert!(lots.msgs(1).all(|lot| ["resources", "artifacts", "boosts", "unique_items"].contains(&lot.text(8)))); // the game knows no other sections
    let (id, price) = open.iter().find(|(id, _)| id == "orbs-10").unwrap();
    assert!(ann.ask(&mut world, 127, 104, msg! { 1 => id }).get(fields::ERROR).is_some()); // No Honor
    ann.me(&mut world).glory = 2 * price + 1;
    let orbs = ann.me(&mut world).orbs;
    ann.ask(&mut world, 127, 104, msg! { 1 => id });
    let me = ann.me(&mut world);
    assert_eq!((me.glory, me.orbs, me.parcels.len()), (price + 1, orbs + 5, 0));
    // Orbs will appear again only in a couple of days
    assert!(ann.ask(&mut world, 127, 104, msg! { 1 => id }).get(fields::ERROR).is_some());
    let lots = ann.ask(&mut world, 126, 9, Msg::default()).sub(fields::ARSENAL).clone();
    let lot = lots.msgs(1).find(|lot| lot.text(1) == id).unwrap();
    assert!(lot.int(9) == Some(0) && lot.int(10).unwrap() > 47 * 3_600_000);
    clock::at(now() + 2.0 * DAY + 1.0, || world.with(&ann.id, |world, me| assert!(guild::purchase(world, me, id))));
    // The game recognises an artifact by id, and gems come in a parcel
    assert_eq!((lots.msgs(1).count(), [1, 5, 10, 15, 20, 25, 27, 30, 35, 40].map(|level| guilds::arsenal().iter().filter(|lot| lot.level <= level).count())),
        (46, [8, 19, 23, 27, 33, 37, 38, 41, 43, 46]));
    let sphere = lots.msgs(1).find(|lot| lot.text(8) == "unique_items").unwrap().clone();
    assert_eq!((sphere.sub(4).int(1), sphere.sub(4).text(3)), (Some(2), "SILVER_SPHERE"));
    world.guilds.get_mut("Owls").unwrap().level = 40;
    ann.me(&mut world).glory = 10_000;
    let note = ann.ask(&mut world, 127, 104, msg! { 1 => sphere.text(1) }).sub(fields::PARCELS).msgs(1).next().unwrap().clone();
    ann.ask(&mut world, 39, 41, msg! { 1 => note.text(1) });
    assert_eq!((note.text(28), ann.me(&mut world).hall.uniques.values().sum::<i64>()), ("SILVER_SPHERE", 3));
}

/// Wiki tables: levels, places, bonuses and experience for contributions.
/// A common card asks only for coins and gives from 50 to 100 experience.
#[test]
fn ordinary_guild_card_wants_coins() {
    for _ in 0..200 {
        let card = guilds::card(1);
        assert!(matches!(card, crate::guild::Cost::Gold(_)) && (25..=200).contains(&guilds::worth(card)));
    }
}

#[test]
fn high_guild_levels_must_be_fed() {
    let mut world = world(0);
    let ann = guildsman(&mut world, "Ann", &[900, 900, 900]);
    world.with(&ann.id, |world, me| guild::found(world, me, "Owls", 1, 0, "ru")).unwrap().unwrap();
    let start = now();
    let after = |world: &mut World, seconds: i64| {
        clock::at(start + seconds as f64, || guild::drain(world));
        let guild = &world.guilds["Owls"];
        (guild.level, guild.xp, guild.chat.iter().filter(|line| line.said == Said::LevelDown).count())
    };
    let put = |world: &mut World, level: i64, xp: i64| {
        let guild = world.guilds.get_mut("Owls").unwrap();
        (guild.level, guild.xp, guild.drained) = (level, xp, None);
    };
    put(&mut world, 40, 500);
    assert_eq!([0, 9000].map(|at| after(&mut world, at)), [(40, 500, 0); 2]);
    put(&mut world, 42, 100);
    assert_eq!([0, 30, 50, 51, 151].map(|at| after(&mut world, at)), [(42, 100, 0), (42, 40, 0), (42, 0, 0), (41, 767_999, 1), (41, 767_899, 1)]);
    assert_eq!(after(&mut world, 10_000_000), (40, guilds::xp_needed(40) - 1, 2)); // does not fall below the fortieth
    // At the last level experience accumulates up to the limit
    put(&mut world, 45, 0);
    let guild = world.guilds.get_mut("Owls").unwrap();
    guild::add_xp(guild, 9_000_000);
    assert_eq!((guild.level, guild.xp, guild::takes(guild)), (45, guilds::xp_needed(45), false));
}

#[test]
fn guild_numbers_match_the_wiki() {
    for (level, xp) in [(1, 256_000), (2, 261_120), (3, 271_360), (4, 286_720), (5, 307_200), (10, 486_400), (15, 793_600), (25, 1_792_000), (30, 2_483_200), (35, 3_302_400), (36, 3_479_040), (38, 3_840_000), (40, 4_211_200)] {
        assert_eq!(guilds::xp_needed(level), xp);
    }
    assert_eq!([1, 29, 30, 32, 33, 35, 36, 37, 38, 39, 40, 45].map(guilds::seats), [25, 25, 26, 26, 27, 27, 28, 28, 29, 29, 30, 30]);
    assert_eq!([41, 42, 43, 45].map(guilds::xp_needed), [768_000, 960_000, 1_152_000, 1_536_000]);
    assert_eq!([1, 40, 41, 42, 45].map(guilds::drain), [0, 0, 1, 2, 5]);
    let bonuses = |level| [guilds::Bonus::Ritual, guilds::Bonus::Mined].map(|kind| guilds::bonus(kind, level));
    assert_eq!([2, 3, 5, 10, 15, 25, 40, 41, 45].map(bonuses), [[1, 1], [2, 1], [3, 2], [5, 5], [8, 7], [13, 12], [20, 20], [22, 22], [35, 35]]);
    use crate::guild::Cost::*;
    assert_eq!([Gold(100_000), Tears(30), Orbs(20), Emeralds(8), Artifact(1, 3), Artifact(2, 2), Artifact(4, 1)].map(guilds::worth), [1000, 1500, 3000, 2000, 450, 1000, 2000]);
    assert_eq!([0, 1, 2, 8, 13, 19, 25, 36].map(|stones| guilds::glory(stones)), [4, 4, 8, 16, 20, 24, 28, 36]);
}

/// A leader who disappeared is replaced by the strongest member.
#[test]
fn a_guild_does_not_stay_without_its_leader() {
    let mut world = world(0);
    let (ann, bob, eve) = (guildsman(&mut world, "Ann", &[900, 900, 900]), guildsman(&mut world, "Bob", &[500, 100, 100]), guildsman(&mut world, "Eve", &[700, 600, 500]));
    world.with(&ann.id, |world, me| guild::found(world, me, "Owls", 1, 0, "ru")).unwrap().unwrap();
    for one in [&bob, &eve] {
        world.with(&one.id, |world, me| assert!(guild::join(world, me, "Owls")));
    }
    let leader = |world: &World| world.guilds["Owls"].leader().unwrap().id.clone();
    for (id, days) in [(&ann.id, 13.0), (&bob.id, 0.0), (&eve.id, 0.0)] {
        world.accounts.get_mut(id).unwrap().seen = now() - days * DAY;
        world.links.remove(id);
    }
    let end = world.round.as_ref().unwrap().ends;
    world.accounts.get_mut(&ann.id).unwrap().seen = end - 13.0 * DAY;
    clock::at(end + 1.0, || guild::close_due(&mut world));
    assert_eq!(leader(&world), ann.id);
    let end = world.round.as_ref().unwrap().ends;
    world.accounts.get_mut(&eve.id).unwrap().seen = end;
    clock::at(end + 1.0, || guild::close_due(&mut world));
    assert_eq!(leader(&world), eve.id);
}

#[test]
fn guild_mates_do_not_rob_but_help_and_make_gems_better() {
    let mut world = world(0);
    let (ann, bob) = (guildsman(&mut world, "Ann", &[500, 400, 300]), guildsman(&mut world, "Bob", &[900, 100, 100]));
    let me = world.accounts[&ann.id].clone();
    world.with(&ann.id, |world, me| guild::found(world, me, "Owls", 1, 0, "ru")).unwrap().unwrap();
    bob.off(&mut world);
    assert!(world.refusal(&world.accounts[&bob.id], &world.accounts[&ann.id]).is_none());
    world.with(&bob.id, |world, bob| assert!(guild::join(world, bob, "Owls")));
    assert_eq!(world.refusal(&world.accounts[&bob.id], &world.accounts[&ann.id]), Some(raids::SAME_GUILD));
    let value = ritual::reward(&me, 0).unwrap().0.value;
    let before = ritual::reward(&me, guild::percent(&world, &ann.id, guilds::Bonus::Ritual)).unwrap().0.value;
    world.guilds.get_mut("Owls").unwrap().level = 40;
    let after = ritual::reward(&me, guild::percent(&world, &ann.id, guilds::Bonus::Ritual)).unwrap().0.value;
    assert_eq!((before, after), (value * 101 / 100, value * 120 / 100));
}

#[test]
fn guild_battle_pays_the_winner_and_the_season_moves_arenas() {
    let mut world = world(0);
    let (mut ann, mut bob) = (guildsman(&mut world, "Ann", &[500, 400, 300]), guildsman(&mut world, "Bob", &[900, 100, 100]));
    ann.ask(&mut world, 52, 63, msg! { 1 => "Owls", 2 => 1, 3 => 7, 4 => 0 });
    bob.ask(&mut world, 52, 63, msg! { 1 => "Moles", 2 => 1, 3 => 8, 4 => 0 });
    let start = world.round.clone().unwrap().started;
    let next = |world: &mut World, number: i64| clock::at(start + number as f64 * guilds::ROUND + 1.0, || guild::close_due(world));
    next(&mut world, 1); // there was no pairing for the first battle yet
    assert_eq!(world.guilds["Owls"].rival.as_deref(), Some("Moles"));
    assert!(world.accounts[&ann.id].parcels.is_empty() && world.guilds["Owls"].member(&ann.id).unwrap().battles == 0);

    ann.me(&mut world).gems[0].value += 700;
    world.guilds.get_mut("Owls").unwrap().member_mut(&ann.id).unwrap().fresh = true;
    ann.me(&mut world).count("stones", 4);
    assert_eq!(ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).sub(91).int(1), Some(4), "a newcomer's gems count at once");
    world.guilds.get_mut("Owls").unwrap().member_mut(&ann.id).unwrap().fresh = false;
    let battle = bob.ask(&mut world, 37, 9, Msg::default()).sub(fields::GUILD_BATTLE).sub(1).clone();
    assert_eq!((battle.sub(1).text(1), battle.int(3), battle.int(4)), ("Moles", Some(0), Some(700)));
    let table = ann.ask(&mut world, 108, 9, Msg::default()).sub(fields::ARENA).clone();
    assert_eq!((table.int(3), table.int(6)), (Some(1), Some(guilds::ROUNDS - 1))); // place and how many battles are left
    assert_eq!((table.text(1), table.int(2), table.msgs(5).next().unwrap().sub(1).text(1)), ("KEY_1", Some(700), "Owls"));

    next(&mut world, 2);
    let news = ann.login(&mut world).sub(5).msgs(26).find(|note| note.int(2) == Some(2)).cloned().unwrap();
    assert_eq!((news.sub(21).int(2), news.sub(21).flag(3), news.sub(21).int(4)), (Some(700), true, Some(700)));
    assert_eq!(news.msgs(3).next().unwrap().sub(2).int(6), Some(guilds::glory(4)));
    let lost = bob.login(&mut world).sub(5).msgs(26).find(|note| note.int(2) == Some(2)).cloned().unwrap();
    assert_eq!((lost.sub(21).int(2), lost.sub(21).flag(3)), (Some(0), false));
    let orbs = ann.me(&mut world).orbs;
    ann.ask(&mut world, 39, 41, msg! { 1 => news.text(1) });
    assert_eq!((ann.me(&mut world).glory, world.guilds["Owls"].wins), (guilds::glory(4), 1));
    assert_eq!(ann.me(&mut world).orbs, orbs + guilds::ACTIVE_ORBS); // Anya brought in the most
    assert_eq!(ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).sub(91).int(1), Some(4)); // gems are counted over the whole season

    for number in 3..=10 {
        next(&mut world, number);
    }
    assert_eq!((world.guilds["Owls"].arena, world.guilds["Owls"].battles.len(), world.round.as_ref().unwrap().number), (2, 0, 11));
    let prize = ann.login(&mut world).sub(5).msgs(26).find(|note| note.int(2) == Some(40)).cloned().unwrap();
    assert_eq!((prize.sub(27).int(1), prize.sub(27).text(3), prize.sub(27).int(5), prize.sub(27).int(6)), (Some(1), "KEY_2", Some(1), Some(1)));
    let past = ann.ask(&mut world, 108, 98, msg! { 2 => msg! { 1 => 1, 2 => "KEY_1" } }).sub(fields::ARENA).clone();
    assert_eq!((past.text(1), past.int(3), past.msgs(5).map(|row| row.sub(1).text(1)).collect::<Vec<_>>()), ("KEY_1", Some(1), vec!["Owls", "Moles"]));
    let orbs = ann.me(&mut world).orbs;
    ann.ask(&mut world, 39, 41, msg! { 1 => prize.text(1) });
    let prize = guilds::prize(1, 1);
    assert_eq!((ann.me(&mut world).orbs, prize), (orbs + 160, guilds::Prize { orbs: 160, tears: 600, glory: 30 }));
    // Screenshots of the original: Mask III, higher and in place; one more arena, we count it as Mask I
    let row = |arena, place| { let prize = guilds::prize(arena, place); (prize.orbs, prize.tears, prize.glory) };
    assert_eq!([row(11, 1), row(11, 14), row(9, 1), row(9, 14)], [(350, 1900, 250), (320, 950, 120), (300, 1500, 165), (270, 750, 45)]);
    ann.me(&mut world).potions.clear();
    let had = { let me = ann.me(&mut world); (me.orbs, me.tears, me.artifacts.clone()) };
    let chests = ann.ask(&mut world, 111, 100, Msg::default()).sub(fields::ARENA_CHESTS).clone(); // one win, one chest
    assert_eq!(chests.msgs(2).count(), 1);
    let me = ann.me(&mut world);
    assert!((me.orbs, me.tears, me.artifacts.clone()) != had || me.potions.len() == 1);
    assert!(world.accounts[&ann.id].parcels.iter().any(|note| matches!(&note.what, crate::account::What::Costume { costume } if costume == "legionnaire_ruby")));

    // Winners of the Crown Arena get a throne until the end of the next season, but not with zero points
    world.guilds.values_mut().for_each(|guild| guild.arena = guilds::ARENAS.len() as i64);
    ann.me(&mut world).gems[0].value += 700;
    ann.me(&mut world).count("stones", 1);
    for number in 11..=20 {
        next(&mut world, number);
    }
    let throne = |id: &Id, world: &World| crate::game::throne::last(&world.accounts[id]).0;
    assert_eq!((throne(&ann.id, &world), throne(&bob.id, &world)), ("outfit_guild_king", "outfit_default"));
    let medals = bob.ask(&mut world, 110, 9, Msg::default()).sub(fields::CHAMPIONS).clone();
    assert_eq!(medals.msgs(1).map(|list| list.msgs(2).map(|row| row.sub(1).text(1)).collect()).collect::<Vec<Vec<_>>>(), [vec!["Owls"], vec![], vec![]]);
}

#[test]
fn game_always_knows_the_guild_and_the_league() {
    let mut world = world(0);
    let (mut ann, mut bob, eve) = (guildsman(&mut world, "Ann", &[500, 400, 300]), guildsman(&mut world, "Bob", &[900, 100, 100]), guildsman(&mut world, "Eve", &[700, 600, 500]));
    ann.ask(&mut world, 52, 63, msg! { 1 => "Owls", 2 => 1, 3 => 18, 4 => 0 });
    assert_eq!(world.guilds["Owls"].badge, 0); // 18 is not an emblem but a throne from the same sheet
    manage(&mut bob, &mut world, "Owls", 6, "");
    eve.off(&mut world);
    // The record after a raid has everything the game would otherwise reset to zero
    let full = bob.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).clone();
    let short = bob.rob(&mut world, &eve.id, true).sub(fields::RAID_RESULT).sub(1).clone();
    assert_eq!((full.int(54), short.int(14)), (Some(2), Some(2)));
    assert_eq!(short.msgs(9).count(), full.msgs(16).count());
    // Someone else made the change: the game finds out about it by itself
    let fresh = |phone: &mut Phone, world: &mut World| phone.ask(world, 8, 14, Msg::default()).flag(fields::FRESH);
    bob.ask(&mut world, 38, 14, Msg::default());
    assert!(!fresh(&mut bob, &mut world));
    guild::add_xp(world.guilds.get_mut("Owls").unwrap(), guilds::xp_needed(1));
    assert!(fresh(&mut bob, &mut world));
    let seen = bob.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).clone();
    assert_eq!((seen.sub(23).int(3), fresh(&mut bob, &mut world)), (Some(2), false));
    bob.me(&mut world).league.as_mut().unwrap().number = 3;
    assert!(fresh(&mut bob, &mut world));
}

#[test]
fn owner_rules_the_guilds() {
    let mut world = world(0);
    let (ann, bob) = (guildsman(&mut world, "Ann", &[500, 400, 300]), guildsman(&mut world, "Bob", &[900, 100, 100]));
    let (server, folder) = server(world, "guilds");
    let run = |name: &str, args: Value| commands::run(&server, name, &commands::Args(args.as_object().unwrap().clone()));
    run("guild", json!({"account": ann.id, "guild": "Owls"})).unwrap();
    assert!(run("guild", json!({"account": bob.id, "guild": "owls"})).is_err()); // a similar name is taken
    run("guild", json!({"account": bob.id, "guild": "Owls"})).unwrap();
    assert!(server.world().accounts[&bob.id].edited); // the game will learn about the guild when it logs in again
    assert!(run("role", json!({"account": ann.id, "role": "member"})).is_err()); // a guild cannot be without a leader
    run("role", json!({"account": bob.id, "role": "leader"})).unwrap();
    for on in [true, false] {
        run("fights", json!({"account": bob.id, "on": on})).unwrap();
        assert_eq!(server.world().guilds["Owls"].member(&bob.id).unwrap().fresh, !on);
    }
    assert!(run("guild_set", json!({"guild": "Owls", "level": 3, "xp": guilds::xp_needed(3)})).is_err());
    run("guild_set", json!({"guild": "Owls", "name": "Hawks", "level": 3, "xp": 10, "least": 700, "arena": 5, "badge": 17})).unwrap();
    assert!(run("guild_set", json!({"guild": "Hawks", "badge": 18})).is_err());
    {
        let world = server.world();
        let guild = &world.guilds["Hawks"];
        assert_eq!((guild.level, guild.xp, guild.least, guild.arena, guild.leader().unwrap().id.as_str()), (3, 10, 700, 5, bob.id.as_str()));
        assert_eq!(crate::control::state::summary(&server, &world)["guilds"][0]["members"].as_array().unwrap().len(), 2);
    }
    run("battle", json!({})).unwrap();
    assert_eq!(server.world().round.as_ref().unwrap().number, 2);
    run("guild", json!({"account": bob.id})).unwrap();
    assert_eq!(server.world().guilds["Hawks"].leader().unwrap().id, ann.id);
    run("disband", json!({"guild": "Hawks"})).unwrap();
    assert!(server.world().guilds.is_empty());
    let _ = std::fs::remove_dir_all(folder);
}
