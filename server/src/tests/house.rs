//! Dungeon: editor, moving, upgrades, skins, stickers, random traps.

use super::*;

/// A dungeon the way the editor sends it: instead of walls a number, one bit per cell.
fn from_editor(home: &Msg) -> Msg {
    let wall = |thing: &&Msg| thing.int(1) == Some(dungeon::WALL);
    let mask: i64 = home.msgs(1).filter(wall).map(|thing| 1 << (7 * (thing.int(3).unwrap() / 128) + thing.int(2).unwrap() / 128)).sum();
    home.clone().with(1, home.msgs(1).filter(|thing| !wall(thing)).cloned().collect::<Vec<_>>()).with(5, mask)
}

#[test]
fn gun_is_sent_as_a_direction_number() {
    world(0); // tables and protocol
    let guns: Vec<Vec<i32>> = [0, 90, 180, 270].iter().map(|turn| vec![4, 160, 480, *turn]).chain([vec![21, 96, 96, 225]]).collect();
    let place = sim::Dungeon { room: vec![".......".into(); 4], objects: guns.clone(), way: vec![] };
    let sent = dungeon::message(&place);
    assert_eq!(sent.msgs(1).map(|thing| thing.int(10).unwrap_or(0)).collect::<Vec<_>>(), [0, 1, 2, 3, 225]);
    assert_eq!(dungeon::parse(&dungeon::unpack(&dungeon::pack(&sent))).objects, guns);
}

#[test]
fn solo_crystals_lie_on_the_way() {
    world(0);
    for number in 1..=solo::count() {
        let mut place = dungeon::parse(solo::place(number, 0, &[]).sub(5));
        place.way = solo::level(number).way.clone();
        let seen = sim::replay(&place, &place.way);
        assert_eq!((seen.end, seen.crystals.len()), (sim::End::Won, 3), "level {number}");
    }
}

/// An upgraded door is sold only for its own skin, and its bonuses work in any skin.
#[test]
fn doors_give_their_bonuses() {
    let mut world = world(0);
    let ann = Phone::grown(&mut world, "Ann", 4, &[500, 400, 300]);
    let bob = Phone::grown(&mut world, "Ben", 4, &[500, 400, 300]);
    let me = ann.me(&mut world);
    (me.orbs, me.ritual) = (100_000, None);
    assert!(!shop::purchase(me, "door-CRYPT") && shop::offers(me).iter().all(|offer| !offer.id.starts_with("door")));
    for one in skins::SKINS.iter().filter(|one| one.door.is_some()) {
        assert!(dressing::buy(me, one.id));
        assert!(shop::purchase(me, &format!("door-{}", one.id)));
        assert!(!shop::purchase(me, &format!("door-{}", one.id)));
    }
    use skins::Perk::{Best, Defence, Gold, Return, Ritual, Steal};
    assert_eq!([Gold, Defence, Ritual, Return, Steal, Best].map(|perk| dressing::perk(me, perk)), [2, 1, 3, 2, 3, 3]); // the sum from docs/numbers.md
    let calm = raid::face(&world.accounts[&bob.id], &world.accounts[&ann.id]);
    assert_eq!((calm.guard, (raids::STEAL_CHANCE * 100.0).round() - (calm.chance * 100.0).round()), (0, 1.0));
    ritual::begin(ann.me(&mut world));
    let met = raid::face(&world.accounts[&bob.id], &world.accounts[&ann.id]);
    assert_eq!(met.guard, 3);
    // The best gem in a ritual is harder to steal than the others
    let thief = bob.me(&mut world);
    let odds: BTreeMap<usize, i64> = (0..200).map(|_| raid::odds(thief, &met, 3)).map(|(aim, chance)| (aim, (chance * 100.0).round() as i64)).collect();
    let best = met.gems.iter().enumerate().max_by_key(|(_, gem)| gem.value).unwrap().0;
    assert!(odds.len() == 3 && odds.iter().all(|(aim, chance)| (*aim == best) == (*chance == odds[&best])) && odds[&best] + 3 == *odds.values().max().unwrap(), "{odds:?}");
}

/// An unfinished layout waits in the editor, and in the dungeon everything stays as before.
#[test]
fn unfinished_edit_waits_for_the_owner() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let own = ann.me(&mut world).totem.level - 1;
    let look = |ann: &mut Phone, world: &mut World, saved: bool| {
        let home = ann.ask(world, 18, 29, msg! { 1 => own, 2 => saved }).sub(fields::MY_DUNGEON).msgs(1).find(|entry| entry.int(3) == Some(1)).unwrap().sub(1).clone();
        dungeon::parse(&home).objects
    };
    let before = look(&mut ann, &mut world, true);
    assert_eq!(look(&mut ann, &mut world, false), before);
    let n = before.iter().position(|thing| rules().traps.iter().any(|trap| trap.kind == i64::from(thing[0]))).unwrap();
    ann.ask(&mut world, 28, 30, msg! { 1 => n, 2 => 288, 3 => 224 });
    assert_eq!(look(&mut ann, &mut world, true), before);
    let draft = look(&mut ann, &mut world, false);
    assert!(draft[n][1..3] == [288, 224] && (0..before.len()).all(|k| k == n || draft[k] == before[k]));
    // What is saved replaces the draft, and moving throws it away
    let me = ann.me(&mut world);
    let kept = home::plan(me, 1);
    home::rebuild(me, &kept.0, kept.1);
    assert!(me.drafts.is_empty());
}

/// The door, totem and traps are moved in the editor, while the owner does not choose the walls or the traps themselves.
#[test]
fn walls_cannot_be_edited() {
    let mut world = world(0);
    let ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let (home, run) = home::plan(ann.me(&mut world), 1);
    let own = ann.me(&mut world).totem.level - 1;
    let sent = from_editor(&home);
    let mut saved = |change: &dyn Fn(&mut Vec<Msg>), walls: i64| {
        let mut things: Vec<Msg> = sent.msgs(1).cloned().collect();
        change(&mut things);
        let ask = msg! { 10 => msg! { 1 => own, 3 => msg! { 1 => run.clone() }, 6 => sent.clone().with(1, things).with(5, walls) } };
        let good = world.with(&ann.id, |world, me| home::save(world, me, &ask)).unwrap().sub(fields::DUNGEON_SAVED).flag(1);
        (good, dungeon::parse(&home::plan(ann.me(&mut world), 1).0))
    };
    let (walls, own) = (sent.int(5).unwrap(), dungeon::parse(&home));
    let door = sent.msgs(1).position(|thing| thing.int(1) == Some(dungeon::DOOR)).unwrap();
    let mut moved = own.clone();
    let places = (64..832).step_by(64).flat_map(|x| (0..7).map(move |row| [x, 114 + 64 * row]));
    let free = |place: &[i32; 2]| *place != own.objects[door][1..3] && { moved.objects[door][1..3].copy_from_slice(place); moved.impossible().is_none() };
    let [x, y] = places.into_iter().find(free).unwrap();
    let (good, kept) = saved(&|things| { things[door].set(2, x); things[door].set(3, y) }, walls);
    assert!(good && kept.room == own.room && kept.objects[door][1..3] == [x, y], "the door moved, the walls are in place");
    assert!(!saved(&|_| (), walls & (walls - 1)).0, "one wall is missing");
    assert!(!saved(&|things| things.retain(|thing| thing.int(1) <= Some(dungeon::TOTEM)), walls).0, "no traps");
}

/// A dungeon is completed twice, and with a spell sometimes once is enough.
#[test]
fn a_spell_saves_the_house_at_once() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let mut saved = |world: &mut World, level: i64, once: bool| {
        let me = ann.me(world);
        me.spells.levels.insert(magic::of(Effect::Once).id.into(), level);
        let (own, (home, run)) = (me.totem.level - 1, home::plan(me, 1));
        let told = ann.ask(world, 13, 10, msg! { 1 => own, 3 => msg! { 1 => run }, 6 => from_editor(&home), 8 => once });
        (told.sub(fields::DUNGEON_SAVED).flag(1), told.sub(fields::DUNGEON_SAVED).has(2), told.msgs(fields::SPARKS).count())
    };
    let never = -1; // at this level it does not trigger, and at ninety it always does
    assert_eq!(saved(&mut world, never, false), (true, true, 0));
    assert_eq!(saved(&mut world, never, true), (false, false, 0));
    assert_eq!(saved(&mut world, 90, true), (true, true, 1));
}

/// The offered dungeon is changed only for orbs, and moving leads to the one shown last.
#[test]
fn offered_dungeon_can_be_skipped() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    ann.me(&mut world).totem = Totem::new(totem::TOTEMS);
    let next = totem::TOTEMS;
    let mut look = |world: &mut World, skip: bool| {
        if skip {
            ann.ask(world, 106, 97, msg! { 1 => next });
        }
        let shown = ann.ask(world, 18, 29, msg! { 1 => next, 2 => true }).sub(fields::MY_DUNGEON).msgs(1).next().unwrap().sub(1).clone();
        let me = ann.me(world);
        assert_eq!(dungeon::message(&me.next_home[0]).msgs(1).count(), shown.msgs(1).count());
        (me.next_home[0].room.clone(), me.orbs, me.skips)
    };
    let (first, orbs, _) = look(&mut world, false);
    assert_eq!(look(&mut world, false).0, first);
    let (second, left, skips) = look(&mut world, true);
    assert!(second != first && left == orbs - totem::SKIP && skips == 1);
    ann.me(&mut world).orbs = 0;
    ann.ask(&mut world, 106, 97, msg! { 1 => next });
    let me = ann.me(&mut world);
    assert_eq!((&me.next_home[0].room, me.skips), (&second, 1));
    me.totem.broken = (0..me.totem_spec().teeth).collect();
    assert!(home::move_to(me, next + 1, 1, true));
    assert_eq!((&me.home[0].room, me.skips), (&second, 0));
}

#[test]
fn stickers_are_bought_and_stuck_on_the_door() {
    let mut world = world(0);
    let (mut ann, mut bob) = (Phone::grown(&mut world, "Ann", 3, &[100]), Phone::grown(&mut world, "Bob", 3, &[100]));
    let ask = |ann: &mut Phone, world: &mut World, order: Msg| drop(ann.ask(world, 166, 124, order));
    let stuck = |ann: &Phone, world: &mut World| ann.me(world).stickers.stuck.iter().map(|one| (one.id.clone(), one.at, one.turn)).collect::<Vec<_>>();
    let put = |id: &str, x: i64, y: i64| msg! { 1 => 1, 4 => id, 8 => x, 6 => y };
    ask(&mut ann, &mut world, put("sticker_26", 2, 3));
    ask(&mut ann, &mut world, put("sticker_2", 1, 1)); // there is only one slot
    ask(&mut ann, &mut world, msg! { 1 => 1, 4 => "sticker_26", 2 => 2, 3 => 3, 8 => 0, 6 => 5 });
    ask(&mut ann, &mut world, msg! { 1 => 2, 4 => "sticker_26", 2 => 0, 3 => 5, 5 => 1.5 });
    assert_eq!(stuck(&ann, &mut world), [("sticker_26".into(), (0, 5), 1.5)]);
    // The second slot and a second identical sticker cost orbs
    let price = stickers::slot_price(1).unwrap() + 10;
    ann.me(&mut world).orbs = price;
    let mut buy = |order: Msg| {
        let shown = ann.ask(&mut world, 166, 124, order).sub(88).clone();
        (shown.int(1), shown.msgs(6).next().and_then(|note| note.int(2)))
    };
    assert_eq!(buy(msg! { 1 => 5 }), (Some(1), Some(74)));
    assert_eq!(buy(msg! { 1 => 4, 4 => "sticker_26" }), (Some(1), Some(73)));
    assert_eq!(buy(msg! { 1 => 4, 4 => "sticker_26" }), (Some(2), None)); // orbs ran out
    assert_eq!(buy(msg! { 1 => 4, 4 => "sticker_25" }), (Some(2), None)); // Mustache costs 20 000 gold
    ask(&mut ann, &mut world, put("sticker_26", 1, 1));
    let me = ann.me(&mut world);
    assert_eq!((me.orbs, me.stickers.slots, me.stickers.own["sticker_26"], me.stickers.stuck.len()), (0, 2, 2, 2));
    // One's own door and the same door for a thief
    let own = ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).sub(112).clone();
    assert_eq!((own.msgs(1).count(), own.msgs(1).find(|one| one.text(1) == "sticker_26").unwrap().int(2), own.int(2), own.msgs(3).count()), (4, Some(0), Some(2), 2));
    ann.off(&mut world);
    let house = ann.id.clone();
    let shown = world.with(&bob.id, |world, me| { raid::meet(world, me, &house, 0); }).is_some();
    assert!(shown && bob.me(&mut world).rival.as_ref().unwrap().stickers.stuck.len() == 2);
    let info = bob.ask(&mut world, 38, 14, Msg::default());
    assert_eq!(info.sub(fields::USER).sub(112).int(2), Some(1));
    ask(&mut ann, &mut world, msg! { 1 => 3, 4 => "sticker_26", 2 => 0, 3 => 5 });
    assert_eq!(stuck(&ann, &mut world).len(), 1);
}

#[test]
fn dungeon_skins_open_with_levels_or_for_orbs() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let list = |shown: &Msg| shown.msgs(2).map(|one| (one.text(1).to_owned(), one.flag(5))).collect::<BTreeMap<_, _>>();
    let house = ann.id.clone();
    (ann.me(&mut world).level, ann.me(&mut world).orbs) = (10, 300);
    let mut ask = |world: &mut World, order: Msg| ann.ask(world, 168, 125, order).sub(89).clone();
    let shown = ask(&mut world, msg! { 1 => 3 });
    let known = list(&shown);
    assert_eq!((shown.int(3), known.len(), known["CAVE"], known["JUNGLE"], known["METRO"], known["FIRE"]), (Some(3), 10, true, true, false, false));
    // Purchase: an answer with a parcel, and the game puts the skin on itself with a separate request
    let bought = ask(&mut world, msg! { 1 => 1, 2 => "FIRE" });
    assert_eq!((bought.int(3), bought.text(1), bought.msgs(4).next().and_then(|note| note.int(2)), list(&bought)["FIRE"]), (Some(1), "FIRE", Some(75), true));
    assert_eq!((world.accounts[&house].orbs, world.accounts[&house].skin.as_str()), (0, "CAVE"));
    for id in ["FIRE", "ICE", "HALLOWEEN", "METRO"] {
        ask(&mut world, msg! { 1 => 1, 2 => id }); // a repeat, without orbs, not for sale, still locked
        ask(&mut world, msg! { 1 => 2, 2 => id });
    }
    let me = &world.accounts[&house];
    assert_eq!((me.skin.as_str(), me.skins.len(), me.orbs), ("FIRE", 1, 0));
    // The skin is seen at home and by the thief, and after an edit in the editor and a move it is the same
    let look = |world: &World| home::current(&world.accounts[&house]).0.int(3);
    assert_eq!((look(&world), dungeon::unpack(&raid::look(&world.accounts[&house]).dungeon).int(3)), (Some(5), Some(5)));
    let mut me = world.accounts[&house].clone();
    let place = home::current(&me).0.with(3, 1);
    home::rebuild(&mut me, &place, vec![]);
    assert_eq!(home::current(&me).0.int(3), Some(5));
    home::settle_in(&mut me, dungeon::place(5).unwrap());
    assert_eq!(home::current(&me).0.int(3), Some(5));
    let own = ann.ask(&mut world, 18, 29, Msg::default()).sub(fields::MY_DUNGEON).clone();
    assert!(own.msgs(1).all(|entry| entry.sub(1).int(3) == Some(5)));
}

/// The found layout is put into the dungeon, and the player learns about it from a letter.
#[test]
fn ordered_layout_goes_into_the_house_with_a_letter() {
    let mut world = world(0);
    let phone = Phone::grown(&mut world, "Ann", 4, &[500]);
    let (house, plan) = rules::rules().homes.iter().find_map(|home| Some((home, home.sets[1].first()?))).unwrap();
    home::settle_in(phone.me(&mut world), dungeon::sets(house));
    let brief = |kinds: &[i32]| sim::Brief { difficulty: 5.0, kinds: kinds.to_vec() };
    let order = |world: &mut World, kinds: &[i32]| world.with(&phone.id, |world, me| designer::order(world, me, brief(kinds))).unwrap();
    assert!(order(&mut world, &[8, 8, 8]).is_err(), "the game doesn't allow three alike either");
    order(&mut world, &[8]).unwrap();
    let work = designer::next(&world).unwrap();
    assert!(designer::levels().is_sorted_by(|easy, hard| easy.0 < hard.0 && easy.1 > hard.1));
    work.finish(&mut world, Some(Found { plan: plan.clone(), odds: [0.1, 0.5, 1.0] }));
    assert!(world.designs[&phone.id].done);
    assert_eq!(world.with(&phone.id, designer::apply).unwrap(), Ok(plan.difficulty));
    let me = phone.me(&mut world);
    assert_eq!((home::difficulty(me), designer::place(me).way), (Some(plan.difficulty), plan.dungeon.way.clone()));
    assert!(me.parcels.iter().any(|note| matches!(&note.what, What::Letter { title, .. } if title == "Attention")));
    assert!(plan.dungeon.traps().all(|n| me.traps.contains_key(&i64::from(plan.dungeon.objects[n][0]))));
    assert!(world.with(&phone.id, designer::apply).unwrap().is_err(), "nothing to place the second time");
    // The owner moved while we were searching
    order(&mut world, &[]).unwrap();
    designer::next(&world).unwrap().finish(&mut world, Some(Found { plan: plan.clone(), odds: [0.1, 0.5, 1.0] }));
    let other = rules::rules().homes.iter().find(|home| home.bare.room != house.bare.room).unwrap();
    home::settle_in(phone.me(&mut world), dungeon::sets(other));
    assert!(world.with(&phone.id, designer::apply).unwrap().is_err());
}

#[test]
fn architect_runs_two_upgrades_for_a_month() {
    use crate::rules::architect::{ORBS, TERM};
    let mut world = world(1);
    let mut phone = seeker(&mut world);
    let (tower, tree) = (&rules().castle.tower, &rules().castle.tree);
    let me = phone.me(&mut world);
    let kinds: Vec<i64> = traps::kinds(me).into_iter().take(3).collect();
    (me.gold, me.tears, me.orbs) = (rules::GOLD_MOST, rules::TEARS_MOST, ORBS - 1);
    // Without the Architect there is one builder, and he cannot be hired on credit
    phone.ask(&mut world, 138, 104, msg! { 1 => "architect" });
    let me = phone.me(&mut world);
    assert_eq!((architect::hired(me), me.orbs), (false, ORBS - 1));
    kinds.iter().for_each(|kind| traps::begin(me, *kind, false));
    tower.iter().take(3).for_each(|one| builders::begin(me, &one.id, false));
    assert_eq!((traps::running(me).count(), me.works.len()), (1, 1));
    // Hired: a new record arrives at once, with a costume for the first purchase
    me.orbs = 2 * ORBS;
    assert_eq!(phone.ask(&mut world, 138, 104, msg! { 1 => "architect" }).flag(fields::FRESH), true);
    let info = phone.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).clone();
    let left = |info: &Msg| info.sub(114).sub(1).int(2).unwrap() as f64 - info.sub(114).sub(1).real(1).unwrap_or(0.0);
    assert!((left(&info) - TERM).abs() < 5.0, "{}", left(&info));
    assert_eq!((info.sub(114).int(2), info.sub(114).int(3), info.sub(4).int(2)), (Some(1), Some(1), Some(ORBS)));
    let me = phone.me(&mut world);
    assert!(me.parcels.iter().any(|note| matches!(&note.what, What::Costume { costume } if costume == "jace")));
    kinds.iter().for_each(|kind| traps::begin(me, *kind, false));
    tower.iter().chain(tree).for_each(|one| builders::begin(me, &one.id, false));
    assert_eq!(traps::running(me).map(|(kind, _)| kind).collect::<BTreeSet<_>>(), kinds[..2].iter().copied().collect());
    // The Tower has two skills, the Tree still one; what was started with the Architect goes faster
    assert_eq!(me.works.iter().map(|work| work.name.as_str()).collect::<Vec<_>>(), [&tower[0].id, &tower[1].id, &tree[0].id]);
    assert_eq!((me.works[0].length, me.works[1].length), (tower[0].seconds[1] as f64, tower[1].seconds[1] as f64 / 1.05));
    // Both will not affect the thief, but the game expects only those that are in this dungeon
    let met = raid::look(me);
    assert_eq!(met.repair.keys().copied().collect::<BTreeSet<_>>(), kinds[..2].iter().copied().filter(|kind| met.traps.contains_key(kind)).collect());
    // What is asked for gets sped up
    me.orbs = 10_000;
    phone.ask(&mut world, 44, 51, msg! { 1 => false, 2 => &tower[1].id });
    phone.ask(&mut world, 58, 56, msg! { 1 => kinds[1], 2 => false });
    let me = phone.me(&mut world);
    assert_eq!((me.castle_level(&tower[0].id), me.castle_level(&tower[1].id), me.works.len()), (0, 1, 2));
    assert_eq!((traps::running(me).count(), me.traps[&kinds[1]].done), (1, 1));
    // Without a trap kind, the one that will be ready sooner is sped up
    traps::begin(me, kinds[2], false);
    let first = traps::running(me).min_by(|one, other| (one.1.started.unwrap() + one.1.length).total_cmp(&(other.1.started.unwrap() + other.1.length))).unwrap().0;
    phone.ask(&mut world, 58, 56, msg! { 2 => false });
    let me = phone.me(&mut world);
    assert_eq!((me.traps[&first].started, traps::running(me).count()), (None, 1));
    // It is extended once in advance; then the term ends, and what was started is still built to completion
    let paid = me.orbs;
    assert_eq!((architect::hire(me), architect::hire(me), paid - me.orbs), (true, false, ORBS));
    assert_eq!(me.parcels.iter().filter(|note| matches!(note.what, What::Costume { .. })).count(), 1);
    clock::at(clock::now() + 2.0 * TERM + 10.0, || {
        assert!(!architect::hired(me));
        assert!(left(&msg! { 114 => architect::message(me) }) <= 0.0);
        traps::settle(me);
        builders::settle(me);
        assert_eq!((traps::running(me).count(), me.works.len(), me.castle_level(&tower[0].id)), (0, 0, 1));
    });
}

#[test]
fn tree_grows_for_tears_and_helps() {
    let mut world = world(1);
    let mut phone = seeker(&mut world);
    let tree = &rules().castle.tree;
    let (first, tower) = (&tree[0], &rules().castle.tower[0]);
    let me = phone.me(&mut world);
    me.level = 9;
    assert!(!builders::is_open(me, first));
    me.level = 10;
    phone.login(&mut world);
    let me = phone.me(&mut world);
    (me.tears, me.gold) = (first.price[1], me.gold_most());
    // The Tower and the Tree are built at the same time, each for its own currency
    phone.ask(&mut world, 29, 33, msg! { 1 => &first.id });
    phone.ask(&mut world, 29, 33, msg! { 1 => &tree[1].id });
    let info = phone.ask(&mut world, 29, 33, msg! { 1 => &tower.id }).sub(fields::USER).clone();
    let me = phone.me(&mut world);
    let works = |me: &Account| me.works.iter().map(|work| work.name.clone()).collect::<Vec<_>>();
    assert_eq!((works(me), me.tears), (vec![first.id.clone(), tower.id.clone()], 0));
    assert_eq!(info.sub(4).int(4).unwrap_or(0), 0);
    me.works[0].started -= first.seconds[1] as f64;
    builders::settle(me);
    assert_eq!((me.castle_level(&first.id), works(me)), (1, vec![tower.id.clone()]));
    // A strong tooth stays intact, and the game knows exactly which one
    for one in tree {
        me.castle.insert(one.id.clone(), one.levels() - 1);
    }
    (me.gems, me.ritual) = ((0..me.totem_spec().sockets).map(|n| Gem { slot: totem::STORAGE + n, value: 500, colour: 1 }).collect(), None);
    assert!(ritual::begin(me));
    me.ritual.as_mut().unwrap().spares = true;
    let before = ritual::left(me).unwrap();
    raid::passed(me, 0, 3, 0, true, &[]);
    assert_eq!((before - ritual::left(me).unwrap()).round(), castle::value(castle::BERSERKER, 100));
    let house = Phone::grown(&mut world, "Dungeon", 2, &[500, 400]);
    house.off(&mut world);
    let raid = phone.rob(&mut world, &house.id, true).sub(fields::RAID_RESULT).clone();
    assert_eq!(raid.int(12), Some(castle::value(castle::BERSERKER, 100) as i64)); // by this number the game at home shows how much the time went down
    let again = phone.ask(&mut world, 3, 12, msg! { 1 => &house.id, 3 => true }).sub(fields::RAID_RESULT).clone();
    assert_eq!(again.int(12).unwrap_or(0), 0);
    let me = phone.me(&mut world);
    ritual::finish_now(me);
    let parcel = phone.login(&mut world).sub(fields::USER).msgs(26).find(|one| one.text(1).starts_with("ritual")).cloned().unwrap();
    assert!(parcel.flag(12) && parcel.has(14));
    let me = phone.me(&mut world);
    let broken = me.totem.broken.len();
    assert!(ritual::collect(me, 0).is_some() && me.totem.broken.len() == broken);
    // The game learns in advance about surviving picks and health; a pick survives only on a false keyhole
    let house = world.bots().next().map(|bot| bot.id.clone());
    let house = house.unwrap_or_else(|| { bots::create::add(&mut world, 1, &[1]); world.bots().next().unwrap().id.clone() });
    let (mut picks, mut hearts) = (0, 0);
    for _ in 0..60 {
        world.edit(&house).unwrap().shield = 0.0;
        world.with(&phone.id, |world, me| raid::meet(world, me, &house, 0));
        let start = phone.ask(&mut world, 12, 13, msg! { 1 => &house, 2 => 1 }).sub(fields::ATTACK).clone();
        let kept = phone.me(&mut world).raid.as_ref().unwrap().kept.clone();
        assert_eq!((start.ints(9), start.ints(10)), (kept.picks.clone(), kept.health.clone()));
        let tries = start.int(6).unwrap();
        assert!(kept.picks.iter().all(|n| *n < tries - 1));
        // A surviving pick is not spent, although the game reports it too
        // What is found in the lock is received once it has been reached
        assert_eq!((start.ints(4).len(), start.msgs(5).count()), (kept.finds.len(), kept.finds.len()));
        let found: i64 = kept.finds.iter().map(|(_, find)| if let Find::Orbs(count) = find { *count } else { 0 }).sum();
        let flasks = kept.finds.iter().filter(|(_, find)| matches!(find, Find::Potion(_))).count() as i64;
        let me = phone.me(&mut world);
        me.fill_picks();
        let (before, purse, bag) = (me.grown_picks(), me.orbs, me.potions.values().sum::<i64>());
        for _ in 0..tries {
            phone.ask(&mut world, 16, 17, Msg::default());
        }
        let me = phone.me(&mut world);
        let raid = me.raid.as_ref().unwrap();
        let door = if let Target::Rival(met) = &raid.target { met.door } else { unreachable!() };
        let spent = (tries - kept.picks.len() as i64) * castle::pick_price(door);
        assert_eq!(raid.picks, spent);
        assert_eq!((me.orbs - purse, me.potions.values().sum::<i64>() - bag), (found, flasks));
        assert!((before - me.grown_picks() - spent as f64).abs() < 0.1);
        (picks, hearts) = (picks + kept.picks.len(), hearts + kept.health.len());
    }
    assert!(picks > 0 && hearts > 100, "{picks} {hearts}");
}

/// A trap being upgraded does not touch a thief, neither a person nor a bot. And from level 31 it is upgraded for tears.
#[test]
fn traps_sleep_while_they_are_upgraded() {
    let mut world = world(0);
    let phone = Phone::grown(&mut world, "Thief", 2, &[4_500, 400]);
    let me = phone.me(&mut world);
    let kind = home::untouched(me, me.trap_set).objects.iter().map(|thing| i64::from(thing[0])).find(|kind| rules::traps::is_trap(*kind)).unwrap();
    let working = |me: &Account| raid::guarded(&raid::look(me)).objects.iter().filter(|thing| i64::from(thing[0]) == kind).count();
    let (before, trap) = (working(me), rules::traps::trap(kind).unwrap());
    assert!(before > 0);
    me.gold = rules::GOLD_MOST;
    traps::begin(me, kind, false);
    let busy = |me: &Account| traps::running(me).map(|(kind, _)| kind).collect::<Vec<_>>();
    assert_eq!((working(me), busy(me)), (0, vec![kind]));
    let met = raid::look(me);
    let shown = raid::met_message(&World::default(), me, &met);
    assert!(shown.msgs(20).all(|row| row.has(2) == (row.int(1) == Some(kind))), "the game switches a trap off by its upgrade time");
    // It is switched off in the log, otherwise the replay would show a death
    let thief = me.clone();
    let me = phone.me(&mut world);
    raid::suffer(me, &thief, &met, 3, 0, crate::account::Run::default());
    let sleeps: Vec<i64> = (0..).zip(dungeon::parse(&dungeon::unpack(&met.dungeon)).objects).filter(|(_, thing)| i64::from(thing[0]) == kind).map(|(number, _)| number).collect();
    assert_eq!(me.log.last().unwrap().off, sleeps);
    traps::hurry(me, kind, true);
    assert_eq!(working(me), before);
    // level 30 is still for gold, 31 for a hundred tears
    me.traps.insert(kind, crate::account::TrapState { done: 28, ..Default::default() });
    (me.gold, me.tears) = (rules::GOLD_MOST, 0);
    traps::begin(me, kind, false);
    assert_eq!(me.gold, rules::GOLD_MOST - trap.gold[29]);
    traps::hurry(me, kind, true);
    traps::begin(me, kind, false);
    assert!(busy(me).is_empty());
    me.tears = 250;
    traps::begin(me, kind, false);
    assert_eq!((me.tears, busy(me)), (150, vec![kind]));
    assert_eq!((trap.price(45), trap.price(46)), (Some(crate::guild::Cost::Tears(250)), None));
}

/// Random set: bought, spun, kept what one liked, placed it, and a thief on the owner's old way still gets through.
#[test]
fn random_traps_are_rolled_held_and_built() {
    use crate::rules::random_traps::{PRICES, SET, most};
    let mut world = world(0);
    let mut ann = Phone::new(&mut world, "Ann");
    let me = ann.me(&mut world);
    home::settle_in(me, dungeon::place(5).unwrap());
    (me.totem, me.orbs, me.emeralds, me.gold) = (Totem::new(3), 1000, 1000, 1_000_000);
    let before = dungeon::parse(&home::current(me).0).objects;
    let asked = |ann: &mut Phone, world: &mut World| ann.ask(world, 18, 29, msg! { 1 => 2, 2 => true }).sub(16).clone();
    let numbers = |sets: &Msg| sets.msgs(1).map(|entry| entry.int(3).unwrap()).collect::<Vec<_>>();
    // The set is unlocked only from the next move after the first gem in the Treasure Hall
    assert_eq!(numbers(&asked(&mut ann, &mut world)), [1, 2]);
    (ann.me(&mut world).hall.rating, ann.me(&mut world).hall.since) = (500, 3);
    assert_eq!(numbers(&asked(&mut ann, &mut world)), [1, 2]);
    assert!(ann.ask(&mut world, 30, 34, msg! { 1 => 2, 2 => false, 3 => SET }).has(fields::ERROR));
    ann.me(&mut world).hall.since = 2;
    let sets = asked(&mut ann, &mut world);
    assert_eq!((sets.msgs(1).map(|entry| entry.int(3).unwrap()).collect::<Vec<_>>(), sets.sub(2).msgs(1).count()), (vec![1, 2, 3], 3), "the dice are cast before the purchase");
    let ready = sets.sub(2).clone();
    assert!(ann.ask(&mut world, 122, 107, msg! { 1 => 2 }).has(fields::ERROR), "the set is not bought yet");

    assert!(ann.ask(&mut world, 30, 34, msg! { 1 => 2, 2 => false, 3 => SET }).has(fields::USER));
    let slots = |answer: &Msg| answer.msgs(1).map(|slot| (slot.int(1).unwrap(), slot.flag(2))).collect::<Vec<_>>();
    let first = slots(asked(&mut ann, &mut world).sub(2));
    assert_eq!(first, slots(&ready), "after the purchase the game shows what it already knows");
    assert_eq!((first.len(), dungeon::parse(&home::current(ann.me(&mut world)).0).objects), (3, before), "until they are placed the dungeon is the same");
    let orbs = ann.me(&mut world).orbs;
    let rolled = slots(ann.ask(&mut world, 122, 107, msg! { 1 => 2, 2 => vec![1i64] }).sub(fields::SLOTS));
    assert_eq!((rolled[1], ann.me(&mut world).orbs), ((first[1].0, true), orbs - PRICES[1]));
    assert!(ann.ask(&mut world, 122, 107, msg! { 1 => 2, 2 => vec![0i64, 1, 2] }).has(fields::ERROR), "nothing to spin");

    for _ in 0..40 {
        ann.me(&mut world).orbs = 1000;
        let rolled = slots(ann.ask(&mut world, 122, 107, msg! { 1 => 2 }).sub(fields::SLOTS));
        assert!(rolled.iter().all(|one| rolled.iter().filter(|other| other.0 == one.0).count() <= most(one.0)));
        let start = std::time::Instant::now();
        let built = ann.ask(&mut world, 123, 107, Msg::default());
        println!("{rolled:?} {:?}", start.elapsed());
        assert!(built.has(fields::USER), "{rolled:?}");
        let me = ann.me(&mut world);
        let (home, way) = home::current(me);
        let mut place = dungeon::parse(&home);
        place.way = way.iter().map(|pause| *pause as i32).collect();
        let mut kinds = [place.traps().map(|n| i64::from(place.objects[n][0])).collect::<Vec<_>>(), rolled.iter().map(|one| one.0).collect()];
        kinds.iter_mut().for_each(|kinds| kinds.sort());
        assert_eq!((kinds[0].clone(), place.impossible(), sim::replay(&place, &place.way).end), (kinds[1].clone(), None, sim::End::Won));
    }
    // A different set and back: no paying a second time, the layout is the same
    let mine = home::current(ann.me(&mut world)).0;
    for set in [1, SET] {
        ann.ask(&mut world, 30, 34, msg! { 1 => 2, 2 => false, 3 => set });
    }
    assert_eq!((home::current(ann.me(&mut world)).0, ann.me(&mut world).emeralds < 1000), (mine, true));
}
