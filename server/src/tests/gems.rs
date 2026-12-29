//! Gems, totem, ritual, mines and spells.

use super::*;

/// One emerald short: the game buys it for orbs.
fn throne_buys_emeralds(phone: &mut Phone, world: &mut World) -> bool {
    phone.me(world).orbs = halls::ORBS_PER_EMERALD;
    phone.ask(world, 20, 24, msg! { 1 => vec![msg! { 1 => 1, 2 => 1, 3 => 4 }] });
    let me = phone.me(world);
    me.orbs == 0 && me.emeralds == halls::price(halls::PERFECT)
}

#[test]
fn last_gem_put_in_gives_its_colour() {
    let mut world = world(0);
    let mut phone = Phone::grown(&mut world, "Thief", 3, &[]);
    let cells = phone.me(&mut world).cell_count();
    // Moves from the real game: violet, then red, then both taken out and put back; and other orders
    let (violet, red) = (5, 1);
    for (moves, colour) in [
        (vec![(3, cells), (2, cells + 1), (cells, cells), (cells + 1, cells + 1)], red),
        (vec![(3, cells), (2, cells + 1)], red),
        (vec![(2, cells + 1), (3, cells)], violet),
        (vec![(3, cells), (2, cells + 1), (cells, cells)], violet),
        (vec![(3, cells), (2, cells + 1), (cells, cells + 1)], violet),
    ] {
        let me = phone.me(&mut world);
        me.ritual = None;
        me.gems = vec![Gem { slot: 2, value: 2_109, colour: red }, Gem { slot: 3, value: 5_625, colour: violet }];
        for (source, target) in &moves {
            phone.ask(&mut world, 32, 36, msg! { 1 => *source, 2 => *target });
        }
        let shown = phone.login(&mut world).sub(fields::USER).sub(15).int(17);
        let started = phone.ask(&mut world, 41, 15, Msg::default());
        // From this answer the game draws the totem at home: it holds all the gems, and all are burning
        assert_eq!(started.sub(19).msgs(2).map(|gem| (gem.int(2).unwrap(), gem.flag(3))).collect::<std::collections::BTreeSet<_>>(), [(0, true), (1, true)].into());
        let me = phone.me(&mut world);
        ritual::finish_now(me);
        let (_, won) = ritual::collect(me, 0).unwrap();
        assert_eq!((shown, won.colour), (Some(colour), colour), "{moves:?}");
    }
}

#[test]
fn totem_takes_only_gems_of_its_size() {
    let mut world = world(1);
    let phone = Phone::grown(&mut world, "Keeper", 4, &[1, 1, 1]);
    let me = phone.me(&mut world);
    (me.ritual, me.level) = (None, 30);
    me.gems = [29_999, 30_000, 10].iter().enumerate().map(|(n, value)| Gem { slot: n as i64, value: *value, colour: 1 }).collect();
    let socket = me.cell_count();
    assert!(ritual::swap(me, 0, socket) && !ritual::swap(me, 1, socket + 1) && ritual::swap(me, 2, socket + 1));
    assert!(!ritual::swap(me, socket + 1, 1), "a big gem doesn't go in by swapping either");
    me.totem.level = 15;
    me.gems.iter_mut().find(|gem| gem.slot == 1).unwrap().value = 100_000;
    me.level = 5;
    assert!(!ritual::swap(me, 1, socket + 2));
    me.level = 6;
    assert!(ritual::swap(me, 1, socket + 2) && ritual::begin(me));
}

#[test]
fn ritual_needs_every_socket() {
    let mut world = world(0);
    let phone = Phone::grown(&mut world, "Thief", 4, &[500, 400]);
    let me = phone.me(&mut world);
    assert!(!ritual::runs(me));
    assert!(raid::look(me).gems.is_empty()); // without a ritual a gem cannot be stolen
    me.gems.push(Gem { slot: totem::STORAGE + 2, value: 300, colour: 1 });
    assert!(ritual::begin(me));
    assert_eq!(raid::look(me).gems.len(), 3);
    let seen = raid::met_message(&World::default(), me, &raid::look(me));
    assert_eq!((seen.int(16), seen.int(21)), (Some(3), Some(me.totem.level - 1))); // places in the drawn totem go by dungeon number
    ritual::finish_now(me);
    let (burnt, won) = ritual::collect(me, 0).unwrap();
    assert_eq!((burnt.len(), won.value, me.totem.broken.len()), (3, 1200, 1));
}

#[test]
fn destroyed_totem_is_restored_dearer_each_time() {
    let mut world = world(0);
    let mut phone = Phone::grown(&mut world, "Thief", 2, &[500, 400]);
    let all: Vec<i64> = (0..totem::totem(2).teeth).collect();
    let me = phone.me(&mut world);
    me.ritual = None;
    me.orbs = 800;
    phone.ask(&mut world, 105, 15, Msg::default());
    assert_eq!((phone.me(&mut world).orbs, phone.me(&mut world).totem.restored), (800, 0)); // an intact one does not need it
    for (left, times) in [(550, 1), (50, 2), (50, 2)] {
        phone.me(&mut world).totem.broken = all.clone();
        let shown = phone.ask(&mut world, 105, 15, Msg::default()).sub(5).clone();
        assert_eq!((phone.me(&mut world).orbs, shown.sub(15).int(18)), (left, Some(times)));
        assert_eq!(ritual::destroyed(phone.me(&mut world)), left == 50 && phone.me(&mut world).totem.broken.len() == all.len());
    }
    assert!(ritual::destroyed(phone.me(&mut world))); // not enough for the third time
    assert!(home::move_to(phone.me(&mut world), 3, 1, true));
    assert_eq!(phone.me(&mut world).totem, Totem::new(3)); // in a new dungeon the price is the first one again
}

#[test]
fn saved_gem_keeps_its_rating_and_brings_unique_ones() {
    assert_eq!([0, 24_999, 25_000, 100_000, 149_999, 500_000, 12_000_000].map(halls::earned), [0, 0, 1, 4, 4, 12, 61]);
    assert!((1..=halls::UNIQUES).all(|kind| (1..=halls::RARITIES.len() as i64).contains(&halls::rarity(kind))));
    let first = |from: &Msg, field: u32| from.msgs(field).next().cloned().unwrap();
    let mut world = world(0);
    let mut phone = Phone::grown(&mut world, "Thief", 4, &[16_000, 16_000, 16_000]);
    let me = phone.me(&mut world);
    me.tutorial.retain(|lesson| *lesson != halls::LESSON);
    ritual::finish_now(me);
    let rating = me.rating();
    // The first gem, in the lesson, is saved for free
    let shown = phone.ask(&mut world, 38, 15, Msg::default()).sub(fields::USER).clone();
    let parcel = first(&shown, 26);
    let (given, won) = (first(&parcel, 3).sub(2).int(5).unwrap(), first(&first(&parcel, 3), 4).int(1).unwrap());
    assert_eq!(given, halls::emeralds(won));
    let shown = phone.ask(&mut world, 39, 41, msg! { 1 => parcel.text(1) }).sub(fields::CLAIM).sub(1).clone();
    assert_eq!(shown.sub(4).int(5), Some(given));
    let slot = phone.me(&mut world).gems[0].slot;
    let shown = phone.ask(&mut world, 80, 81, msg! { 1 => slot }).sub(fields::USER).clone();
    let hall = shown.sub(96).clone();
    assert_eq!((shown.sub(4).int(5), hall.int(1), hall.int(5), hall.int(6)), (Some(given), Some(won), Some(halls::earned(won)), Some(0)));
    let me = phone.me(&mut world);
    assert!(me.gems.is_empty() && me.rating() == won && won >= rating);
    // The artifact comes in a parcel, and the gem from it goes into the Collection
    let shown = phone.ask(&mut world, 112, 15, Msg::default()).sub(fields::USER).clone();
    let parcel = first(&shown, 26);
    let kind = first(&first(&parcel, 3), 15).int(1).unwrap();
    assert_eq!((parcel.int(2), first(&parcel, 3).msgs(15).count()), (Some(48), 1));
    let shown = phone.ask(&mut world, 39, 41, msg! { 1 => parcel.text(1) }).sub(fields::CLAIM).sub(1).clone();
    let found = first(shown.sub(96), 4);
    assert_eq!((found.int(1), found.int(2)), (Some(kind), Some(1)));
    // A common artifact gives a gem of any rarity, but more often a common one; in bought ones the rarity is promised
    let drawn: Vec<i64> = (0..4000).flat_map(|_| halls::Sphere::Common.draw()).map(halls::rarity).collect();
    let share = |rarity| drawn.iter().filter(|one| **one == rarity).count() as f64 / drawn.len() as f64;
    assert!(drawn.len() == 4000 && (0.55..0.65).contains(&share(1)) && share(2) > share(3) && share(3) > share(4) && share(4) > 0.0);
    let best = |case: &halls::Case| case.draw().into_iter().map(halls::rarity).max().unwrap_or(0);
    assert_eq!(halls::CASES.each_ref().map(best), [2, 3, 4]);
    // From here on only for one's own emeralds, but any gems; for a million they give a perfect artifact
    let me = phone.me(&mut world);
    me.tutorial.push(halls::LESSON);
    me.gems = [(0, halls::PERFECT), (1, 1_500_000), (2, halls::PERFECT)].map(|(slot, value)| Gem { slot, value, colour: 2 }).to_vec();
    me.gems[0].value = 10;
    me.emeralds = halls::price(1_500_000) + halls::price(10) + halls::price(halls::PERFECT) - 1;
    assert_eq!([1, 0, 2].map(|slot| hall::seal(me, slot)), [true, true, false]);
    assert!(throne_buys_emeralds(&mut phone, &mut world));
    let me = phone.me(&mut world);
    assert!(hall::seal(me, 2) && hall::waiting(me, halls::Sphere::Perfect) == 2);
    assert_eq!((hall::big(me).0[1].int(2), hall::big(me).1), (Some(1), 1));
    phone.ask(&mut world, 119, 15, Msg::default());
    assert!(phone.me(&mut world).parcels.iter().any(|note| matches!(&note.what, What::Sphere { uniques } if uniques.len() == 2)));
}

/// Spells: the first in the lesson is free, after that for emeralds and gems; they work where they promise.
#[test]
fn spells_are_learnt_and_work() {
    let mut world = world(0);
    let mut phone = Phone::new(&mut world, "Thief");
    let first = |from: &Msg, field: u32| from.msgs(field).next().cloned().unwrap();
    let cast = |phone: &mut Phone, world: &mut World, kind, id: &str| phone.ask(world, kind, 104, msg! { 1 => id });
    let free = magic::of(Effect::Skip);
    cast(&mut phone, &mut world, 115, free.id);
    let me = phone.me(&mut world);
    assert!(me.power(Effect::Skip).is_none()); // the Treasure Hall is still locked
    me.totem.level = halls::DUNGEON;
    let known = cast(&mut phone, &mut world, 115, free.id).sub(fields::SPELLS).clone();
    let left = first(&known, 2).sub(6).int(3).unwrap();
    assert!((86_399_000..=86_400_000).contains(&left) && known.msgs(1).count() == 0);
    // From here on only for one's own, and the gems go together with the emeralds
    let builder = magic::of(Effect::Upgrades);
    let me = phone.me(&mut world);
    me.tutorial.push(spells::LESSON);
    me.emeralds = builder.emeralds(1) + builder.emeralds(2);
    assert!(!spells::learn(me, builder.id));
    me.hall.uniques = builder.gems(1).into_iter().collect();
    let known = cast(&mut phone, &mut world, 113, builder.id).sub(fields::SPELLS).clone();
    assert_eq!((first(&known, 1).int(3), first(&known, 1).int(4)), (Some(1), Some(magic::LEVELS)));
    let me = phone.me(&mut world);
    assert_eq!((me.emeralds, me.hall.uniques.len(), spells::learn(me, builder.id)), (builder.emeralds(2), 0, false));
    assert_eq!((builder.emeralds(magic::LEVELS), builder.gems(magic::LEVELS)[0].1, magic::of(Effect::Items).emeralds(2)), (1200, 5, 38));
    // The upgrade is 25 minutes shorter, and the game learns that the spell triggered
    me.gold = 1_000_000;
    let long = rules().castle.tower.iter().find(|one| builders::is_open(me, one) && one.seconds[1] > 1500 + 60);
    if let Some(one) = long {
        let shown = phone.ask(&mut world, 29, 33, msg! { 1 => &one.id });
        assert_eq!(phone.me(&mut world).works[0].length, one.seconds[1] as f64 - 1500.0);
        let spark = first(&shown, fields::SPARKS);
        assert_eq!((spark.int(1), spark.real(2)), (Some(Effect::Upgrades as i64), Some(0.25)));
    }
    // A fully learned one is boosted for a day, and a second one will not be sold ahead of time
    let me = phone.me(&mut world);
    me.spells.levels.insert(builder.id.into(), magic::LEVELS);
    (me.emeralds, me.hall.uniques) = (2 * magic::BOOST_EMERALDS, builder.boost_gems().into_iter().map(|(kind, _)| (kind, 2)).collect());
    cast(&mut phone, &mut world, 113, builder.id);
    assert_eq!((phone.me(&mut world).emeralds, phone.me(&mut world).power(Effect::Upgrades).unwrap().bonus), (2 * magic::BOOST_EMERALDS, 1000.0));
    let known = cast(&mut phone, &mut world, 114, builder.id).sub(fields::SPELLS).clone();
    let burns = first(&known, 1).sub(6).clone();
    assert_eq!((burns.real(1), known.msgs(2).any(|one| one.text(1) == builder.id)), (Some(12.0), false));
    assert!((86_399_000..=86_400_000).contains(&burns.int(3).unwrap()));
    cast(&mut phone, &mut world, 114, builder.id);
    let me = phone.me(&mut world);
    assert_eq!((me.emeralds, me.power(Effect::Upgrades).unwrap().bonus), (magic::BOOST_EMERALDS, 1200.0));
    me.spells.until.clear();
    me.hall.uniques.clear();
    assert_eq!(me.power(Effect::Upgrades).unwrap().bonus, 1000.0);
    // Wizard, gold limit, free totem
    me.spells.until.insert(magic::of(Effect::Green).id.into(), now() + 100.0);
    me.spells.levels.insert(magic::of(Effect::Purse).id.into(), 25);
    me.gold = 0;
    me.add_gold(i64::MAX / 2);
    assert_eq!((spells::wizards(me, totem::GREEN), spells::wizards(me, totem::BLUE), me.gold), (20, 0, rules::GOLD_MOST * 19 / 10));
    me.spells.levels.insert(magic::of(Effect::Stolen).id.into(), 90); // at this level it always triggers
    let value = spells::stolen(me, 1000, totem::GREEN, 6);
    let shown = value as f64 * me.sparks[&Effect::Stolen].bonus;
    assert_eq!((value, shown.round()), (2730, 1470.0));
    (me.totem.broken, me.totem.free, me.orbs) = ((0..me.totem_spec().teeth).collect(), true, 0);
    assert!(ritual::restore(me) && !me.totem.free);
    // A bought artifact comes in a parcel
    let case = halls::CASES.last().unwrap();
    phone.me(&mut world).orbs = case.orbs;
    let shown = cast(&mut phone, &mut world, 118, case.id).sub(fields::USER).clone();
    let parcel = shown.msgs(26).last().unwrap().clone();
    assert_eq!((parcel.int(2), parcel.text(28), first(&parcel, 3).msgs(15).count(), phone.me(&mut world).orbs), (Some(47), case.id, 5, 0));
    let after = user::after_raid(&world, &world.accounts[&phone.id]);
    assert_eq!(first(&after, 10).text(1), parcel.text(1)); // after a raid the game learns about parcels at once
    phone.ask(&mut world, 39, 41, msg! { 1 => parcel.text(1) });
    let mine = &phone.me(&mut world).hall.uniques;
    assert!(mine.values().sum::<i64>() == 5 && mine.keys().any(|kind| halls::rarity(*kind) == 4));
}

/// An extra gem on the raid result screen crashes the game: the third totem has two eyes there, like the second.
#[test]
fn robbed_ritual_waits_for_another_gem_and_is_cancelled_by_moving_its_own() {
    let mut world = world(0);
    let (mut phone, thief) = (Phone::grown(&mut world, "Ann", 4, &[500, 400, 300]), Phone::grown(&mut world, "Bob", 2, &[]));
    let bob = world.accounts[&thief.id].clone();
    let me = phone.me(&mut world);
    me.gems.push(Gem { slot: 0, value: 200, colour: 2 });
    raid::lose_gem(me, &bob, &crate::account::Stone { socket: 1, value: 400, colour: 1 }, 0.4);
    let cells = me.cell_count();
    // The ritual's gems are marked: by this mark the game asks whether to cancel the ritual
    let marked = |phone: &mut Phone, world: &mut World| {
        let info = phone.login(world).sub(5).clone();
        info.sub(15).msgs(2).filter(|gem| gem.flag(3)).filter_map(|gem| gem.int(2)).collect::<Vec<_>>()
    };
    assert_eq!(marked(&mut phone, &mut world), [cells, cells + 2]);
    let shift = |phone: &mut Phone, world: &mut World, from: i64, to: i64| phone.ask(world, 32, 36, msg! { 1 => from, 2 => to });
    shift(&mut phone, &mut world, 0, cells + 1);
    shift(&mut phone, &mut world, cells + 1, 3); // a new gem can also be taken out
    shift(&mut phone, &mut world, 3, cells + 1);
    assert_eq!(marked(&mut phone, &mut world), [cells, cells + 2]);
    phone.ask(&mut world, 41, 9, Msg::default());
    assert!(ritual::runs(phone.me(&mut world)));
    shift(&mut phone, &mut world, cells, 5);
    let me = phone.me(&mut world);
    assert!(me.ritual.is_none() && me.gems.iter().any(|gem| (gem.slot, gem.value) == (5, 500)));
    // A finished ritual cannot be cancelled by rearranging
    shift(&mut phone, &mut world, 5, cells);
    phone.ask(&mut world, 41, 9, Msg::default());
    ritual::finish_now(phone.me(&mut world));
    shift(&mut phone, &mut world, cells, 5);
    assert!(ritual::ready(phone.me(&mut world)).is_some());
}

#[test]
fn artifact_wheel_replaces_the_prize_for_orbs() {
    let mut world = world(0);
    let mut phone = Phone::grown(&mut world, "Thief", 2, &[500, 400]);
    let me = phone.me(&mut world);
    (me.orbs, me.artifacts) = (40, Default::default());
    ritual::finish_now(me);
    let parcel = phone.login(&mut world).sub(5).msgs(26).find(|parcel| parcel.has(14)).unwrap().text(1).to_owned();
    let claimed = phone.ask(&mut world, 39, 41, msg! { 1 => parcel }).sub(fields::CLAIM).clone();
    assert_eq!((claimed.msgs(2).count(), claimed.msgs(4).next().unwrap().int(1)), (2, Some(1350)));
    for left in [35, 25, 5, 5] { // 5, 10, 20, and for 40 there is no longer enough
        let kind = phone.ask(&mut world, 61, 58, Msg::default()).sub(fields::ARTIFACT).int(1).unwrap();
        let me = phone.me(&mut world);
        // While the wheel is open, the item counter stands still
        assert_eq!((me.orbs, me.artifacts.len(), me.artifact.as_ref().unwrap().kind), (left, 0, kind));
    }
    phone.me(&mut world).artifact.as_mut().unwrap().count = 2; // this happens with a spell, and the wheel shows "x2"
    let info = phone.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).clone();
    assert!(info.msgs(38).any(|totem| totem.int(6) == Some(1)));
    let kind = info.int(48).unwrap();
    let after = phone.ask(&mut world, 63, 14, Msg::default()).sub(fields::USER).clone();
    assert!(!after.has(48) && after.sub(user::MONEY).msgs(3).any(|one| (one.int(1), one.int(2)) == (Some(kind), Some(2))));
    // The game was closed with the wheel open: the item is not lost
    phone.me(&mut world).artifact = Some(crate::account::Spun { kind, count: 1, spins: 0 });
    phone.login(&mut world);
    assert_eq!((phone.me(&mut world).artifacts[&kind], phone.me(&mut world).artifact.is_none()), (3, true));
}

#[test]
fn rating_is_only_the_sum_of_gems() {
    let mut world = world(0);
    let one = Phone::new(&mut world, "Thief").id;
    let (server, folder) = server(world, "rating");
    let ask = |name: &str, args: serde_json::Value| commands::run(&server, name, &commands::Args(args.as_object().unwrap().clone()));
    assert!(ask("set", json!({"account": one, "rating": 5000})).unwrap_err().contains("gems"));
    assert!(ask("set", json!({"account": one, "hour": 5})).unwrap_err().contains("hour"));
    assert!(ask("kick", json!({"account": one, "hour": 5})).unwrap_err().contains("hour"));
    ask("set", json!({"account": one, "gems": [{"slot": 0, "value": 900, "colour": 2}, {"slot": 1, "value": 100, "colour": 1}]})).unwrap();
    assert_eq!(server.world().accounts[&one].rating(), 1000);
    let _ = std::fs::remove_dir_all(folder);
}

/// A wheel miss gives part of the other's gem to one's own ritual, a win does not, but what was gained earlier stays.
#[test]
fn missed_gem_feeds_the_ritual() {
    let mut world = world(0);
    let (victim, mut thief) = (Phone::grown(&mut world, "Ann", 3, &[5000, 4000]), Phone::grown(&mut world, "Bob", 2, &[700, 600]));
    victim.off(&mut world);
    thief.rob(&mut world, &victim.id, true);
    let spin = |world: &mut World, thief: &mut Phone, chance: f64| {
        thief.me(world).raid.as_mut().unwrap().loot.as_mut().unwrap().chance = chance;
        let extra = |world: &mut World| thief.me(world).ritual.as_ref().map_or(0, |ritual| ritual.extra);
        let before = extra(world);
        thief.ask(world, 3, 12, msg! { 1 => &victim.id, 3 => true });
        thief.me(world).ritual.as_ref().map_or(0, |ritual| ritual.extra) - before
    };
    let me = thief.me(&mut world);
    me.orbs = 100;
    let plain = { me.ritual.as_mut().unwrap().extra = 0; ritual::reward(me, 0).unwrap().0.value };
    let raid = me.raid.as_mut().unwrap();
    let aim = [5000, 4000][raid.loot.as_ref().unwrap().aim];
    raid.spins = 0;
    if raid.gem.take().is_some() {
        me.gems.pop(); // the gem could have come up at once
    }
    assert_eq!((spin(&mut world, &mut thief, 0.0), spin(&mut world, &mut thief, 0.0)), (aim * 5 / 100, aim * 5 / 100)); // 10 % in total
    assert_eq!(spin(&mut world, &mut thief, 0.0), aim * 10 / 100); // 20 % in total
    assert_eq!(spin(&mut world, &mut thief, 1.0), 0);
    let me = thief.me(&mut world);
    assert!(me.raid.as_ref().unwrap().gem.is_some());
    assert_eq!(ritual::reward(me, 0).unwrap().0.value, plain + aim / 5);
    // A pause after a theft takes away nothing already gained, and nothing can be added to a finished or stopped ritual
    ritual::pause(me);
    ritual::feed(me, 1000, 0);
    assert_eq!(me.ritual.as_ref().unwrap().extra, aim / 5);
    assert!(ritual::begin(me));
    ritual::finish_now(me);
    ritual::feed(me, 1000, 0);
    assert_eq!(thief.login(&mut world).sub(5).int(93), Some(aim / 5));
    let me = thief.me(&mut world);
    assert_eq!(ritual::collect(me, 0).unwrap().1.value, plain + aim / 5);
    ritual::feed(me, 1000, 0);
    assert!(me.ritual.is_none());
}

/// The totem's mouth on screen holds eight teeth: an extra one would break unnoticed.
#[test]
fn every_tooth_can_be_seen() {
    assert_eq!([1, 2, 3, 4, totem::TOTEMS].map(|level| totem::totem(level).teeth), [3, 5, 7, 7, 7]);
}

/// A magic item from the shop: the answer holds everything the thief has, otherwise the game shows zeros.
#[test]
fn magic_items_are_sold_one_by_one() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let me = ann.me(&mut world);
    (me.orbs, me.artifacts) = (100, BTreeMap::new());
    let buy = |ann: &mut Phone, world: &mut World, code: &str| ann.ask(world, 48, 48, msg! { 1 => code }).sub(53).clone();
    let sold = buy(&mut ann, &mut world, "RARE");
    assert_eq!((sold.flag(1), sold.has(2), ann.me(&mut world).orbs, ann.me(&mut world).artifacts[&3]), (true, true, 5, 1));
    for code in ["COMMON", "gold"] {
        let refused = buy(&mut ann, &mut world, code);
        assert_eq!((refused.flag(1), refused.has(2), ann.me(&mut world).orbs), (false, true, 5));
    }
}

/// A mine holds one finished gem and never moves it anywhere by itself. It starts on the next one when this one is taken.
#[test]
fn a_mine_holds_one_gem_until_it_is_taken() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 7, &[]);
    ann.me(&mut world).level = 7;
    let home = ann.login(&mut world).sub(5).clone();
    assert_eq!((home.int(14), home.msgs(28).count()), (Some(0), 1), "there is one mine on the first map");
    let later = now() + 10.0 * DAY;
    clock::at(later, || {
        let waiting = ann.login(&mut world).sub(5).msgs(33).next().unwrap().sub(2).int(1);
        assert!(ann.me(&mut world).gems.is_empty());
        for _ in 0..2 {
            ann.ask(&mut world, 93, 15, Msg::default());
            let me = ann.me(&mut world);
            assert_eq!((me.gems.len(), Some(me.gems[0].value), me.gem_mines[&1].started), (1, waiting, later));
        }
    });
    // The map is completed: on the next one its own mine is waiting
    ann.me(&mut world).solo = (1..=solo::ON_MAP as i64).map(|number| (number, Solo { stars: 1, ..Solo::default() })).collect();
    let home = ann.login(&mut world).sub(5).clone();
    assert_eq!((home.int(14), home.msgs(28).count()), (Some(1), 2));
}

#[test]
fn secret_slot_grows_a_second_gem_for_suns() {
    let mut world = world(0);
    let mut low = Phone::grown(&mut world, "Ann", 14, &[100, 100, 100]);
    low.me(&mut world).suns = Suns { common: 100, strong: 1, open: true };
    let ask = |one: &mut Phone, world: &mut World, order: i64, strong: bool| one.ask(world, 180, 134, msg! { 1 => order, 2 => strong }).sub(98).clone();
    let shown = ask(&mut low, &mut world, 2, true);
    assert_eq!((shown.flag(10), shown.flag(2), low.me(&mut world).suns.strong), (false, false, 1)); // a ritual shorter than 12 hours
    let mut ann = Phone::grown(&mut world, "Ben", 15, &[10_000, 10_000, 10_000]);
    // Numbers from videos: the gem, the prices of three attempts in a row and what is secured after two failures
    assert_eq!((hidden::best(79_901), [0, 1, 2].map(|step| hidden::price(39_950, step)), hidden::assured(39_950, 1), hidden::assured(39_950, 2)), (39_950, [79, 83, 86], 1997, 3995));
    let best = hidden::best(ritual::reward(ann.me(&mut world), 0).unwrap().0.value);
    let price = hidden::price(best, 0);
    ann.me(&mut world).suns = Suns { common: price + hidden::price(best, 1), strong: 1, open: false };
    assert!(!ask(&mut ann, &mut world, 2, false).flag(2), "the slot is still closed");
    ann.me(&mut world).orbs = hidden::OPENING - 1;
    assert!(!ask(&mut ann, &mut world, 1, false).flag(1), "one orb is missing");
    ann.me(&mut world).orbs += 1;
    let shown = ask(&mut ann, &mut world, 1, false);
    assert_eq!(ann.me(&mut world).orbs, 0);
    assert_eq!((shown.flag(1), shown.flag(10), shown.int(3), shown.int(4), shown.sub(6).int(1)), (true, true, Some(2), Some(price), Some(best)));
    // We will not wait for luck: the chance of it is small for now, and a failure secures a twentieth
    let shown = loop {
        let suns = ann.me(&mut world).suns.clone();
        let shown = ask(&mut ann, &mut world, 2, false);
        if shown.int(9) != Some(100) {
            break shown;
        }
        let me = ann.me(&mut world);
        me.suns = suns;
        secret::grow(me, 0, 0);
    };
    assert_eq!((shown.int(3), shown.int(8), shown.int(9)), (Some(3), Some(best / 20), Some(5)));
    let price = hidden::price(best, 1);
    assert_eq!((shown.sub(7).sub(4).int(7), shown.sub(7).sub(4).int(8)), (Some(price), Some(1)));
    // A theft stops the ritual but does not touch the slot; while it is stopped, Suns are not taken
    ritual::pause(ann.me(&mut world));
    let shown = ask(&mut ann, &mut world, 2, false);
    assert_eq!((shown.int(3), ann.me(&mut world).suns.common), (Some(3), price));
    ritual::begin(ann.me(&mut world));
    assert_eq!(ask(&mut ann, &mut world, 3, false).int(3), Some(3));
    // A Supersun finishes it at once, and there is nothing more to pay for
    let shown = ask(&mut ann, &mut world, 2, true);
    assert_eq!((shown.int(3), shown.int(8), shown.int(9)), (Some(6), Some(best), Some(100)));
    ask(&mut ann, &mut world, 2, false);
    let me = ann.me(&mut world);
    assert_eq!((me.suns.common, me.suns.strong), (price, 0));
    ritual::finish_now(me);
    let won = ritual::collect(me, 0).unwrap().1;
    let note = ann.login(&mut world).sub(5).msgs(26).find(|note| note.int(2) == Some(84)).expect("a parcel with a gem").clone();
    assert_eq!(note.msgs(3).next().unwrap().msgs(4).next().unwrap().int(1), Some(best));
    let me = ann.me(&mut world);
    user::open_parcel(me, note.text(1));
    assert_eq!((me.gems.iter().filter(|gem| gem.value == best).count(), won.value / 2, me.rating()), (1, best, won.value + best));
    // The chance of the first attempt is about ten percent, and twenty failures make the gem full
    let lucky = (0..4000).filter(|_| hidden::attempt(0) == hidden::STEPS).count();
    assert!((280..520).contains(&lucky), "{lucky}");
    assert!((0..100).all(|_| hidden::attempt(hidden::STEPS - 1) == hidden::STEPS));
    // A cancelled ritual takes what was spent with it
    let me = ann.me(&mut world);
    me.gems = (0..3).map(|n| Gem { slot: totem::STORAGE + n, value: 100, colour: 1 }).collect();
    ritual::begin(me);
    assert!(secret::power(me, false, 0) && ritual::swap(me, totem::STORAGE, 0));
    assert!(me.ritual.is_none() && me.parcels.iter().all(|note| !matches!(note.what, What::Secret { .. })));
    // Suns are sold only to those who have something to spend them on
    let suns = |me: &Account| shop::offers(me).into_iter().filter(|offer| offer.id.contains("suns")).map(|offer| offer.id).collect::<Vec<_>>();
    assert_eq!((suns(low.me(&mut world)).len(), suns(ann.me(&mut world)).len()), (0, 2));
    let me = ann.me(&mut world);
    (me.orbs, me.suns, me.parcels) = (1000, Suns::default(), vec![]);
    for id in suns(me) {
        assert!(shop::purchase(me, &id));
    }
    me.parcels.iter().map(|note| note.id.clone()).collect::<Vec<_>>().iter().for_each(|note| drop(user::open_parcel(me, note)));
    assert_eq!((me.suns.common, me.suns.strong, me.orbs), (1300, 1, 740));
    // And the control panel brings the gem to the required step
    ritual::swap(me, 0, totem::STORAGE);
    ritual::begin(me);
    let (server, folder) = server(world, "secret");
    let mut panel = Panel { server: &server, account: ann.id.clone(), seen: Default::default() };
    panel.look();
    assert!(matches!(panel.save(json!({"secret": 3}), false), Outcome::Saved(_)));
    let one = server.world().accounts[&ann.id].clone();
    assert_eq!((one.ritual.unwrap().secret.unwrap().step, one.suns.open), (3, true));
    let _ = std::fs::remove_dir_all(folder);
}

/// Wiki tables: strength, emeralds and gems of the permanent spells.
#[test]
fn spell_numbers_match_the_wiki() {
    let row = |effect: Effect, level: i64| {
        let spell = magic::of(effect);
        let power = spell.power(level);
        ((power.chance * 100.0).round() as i64, (power.bonus * 100.0).round() as i64, spell.emeralds(level), spell.gems(level).iter().map(|(_, count)| *count).collect::<Vec<_>>())
    };
    assert_eq!([1, 5, 10, 25].map(|level| row(Effect::Saved, level)), [(5, 28, 50, vec![1, 1]), (15, 40, 200, vec![1, 1]), (20, 55, 500, vec![2, 2]), (35, 100, 2000, vec![5, 5])]);
    assert_eq!([1, 2, 3, 24, 25].map(|level| row(Effect::Stolen, level).1), [14, 15, 17, 48, 50]);
    assert_eq!([1, 3, 6, 11, 25].map(|level| row(Effect::Find, level)).map(|(_, _, price, gems)| (price, gems[0])), [(75, 1), (150, 2), (300, 3), (700, 4), (2100, 6)]);
    assert_eq!([1, 4, 8, 9, 17, 25].map(|level| row(Effect::Purse, level)).map(|(_, bonus, price, gems)| (bonus, price, gems)),
        [(2, 75, vec![1, 2, 1]), (8, 200, vec![2, 3, 2]), (16, 400, vec![3, 4, 3]), (20, 500, vec![3, 4, 3]), (52, 1300, vec![5, 6, 5]), (90, 2100, vec![6, 8, 6])]);
    assert_eq!([1, 18, 19, 25].map(|level| magic::of(Effect::Upgrades).power(level).bonus), [25.0, 790.0, 820.0, 1000.0]);
    assert_eq!([1, 2, 6, 25].map(|level| magic::of(Effect::Traps).power(level).bonus), [25.0, 50.0, 230.0, 1300.0]);
    assert_eq!([1, 10, 25].map(|level| row(Effect::Help, level).2), [50, 500, 2000]);
}
