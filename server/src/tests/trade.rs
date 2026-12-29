//! Shop, Bazaar, gifts, codes and costumes.

use super::*;

#[test]
fn every_costume_comes_its_own_way() {
    let mut world = world(1);
    let mut phone = Phone::new(&mut world, "Dandy");
    assert_eq!(clock::date(1_798_070_400.0), (12, 24));
    assert_eq!(clock::date(1_709_164_800.0), (2, 29));
    // A newcomer is not given a robot before the costume lesson
    phone.ask(&mut world, 9, 15, msg! { 4 => 1 });
    assert!(phone.me(&mut world).parcels.is_empty());
    phone.ask(&mut world, 47, 47, msg! { 1 => rules::costumes::LESSON });
    for _ in 0..2 {
        phone.ask(&mut world, 9, 15, msg! { 4 => 1 });
        assert_eq!(phone.me(&mut world).parcels.len(), 1);
    }
    let gift = phone.me(&mut world).parcels[0].id.clone();
    phone.ask(&mut world, 39, 41, msg! { 1 => gift });
    phone.ask(&mut world, 9, 15, msg! { 4 => 1 });
    let me = phone.me(&mut world);
    assert!(me.parcels.is_empty() && me.costumes.iter().any(|id| id == "android"));
    me.orbs = 10_000;
    for (id, price) in [("scarecrow", 499), ("diamond_skull", 2999), ("apple", 0), ("true_king", 0), ("orange_knight", 0), ("goose", 0)] {
        let before = phone.me(&mut world).orbs;
        phone.ask(&mut world, 83, 83, msg! { 1 => id });
        let me = phone.me(&mut world);
        assert_eq!((before - me.orbs, me.costumes.iter().any(|own| own == id)), (price, price > 0), "{id}");
    }
    for costume in &rules::rules().costumes {
        assert!(costume.rank > 0 || costume.price().is_none() && !costume.in_machine(), "{}", costume.id);
        assert!(costume.price().is_some() || costume.in_machine() || costume.way == Way::Start || costume.note.is_some(), "{}", costume.id);
    }
}

/// A code works once for each player and no more times than the owner allowed.
#[test]
fn promo_code_works_once() {
    let mut world = world(0);
    let mut phones = ["Ann", "Ben", "Vera"].map(|name| Phone::grown(&mut world, name, 3, &[100]));
    let (server, folder) = server(world, "promo");
    let run = |name: &str, args: Value| commands::run(&server, name, &commands::Args(args.as_object().unwrap().clone()));
    for wrong in [json!({"code": "ab", "gold": 5}), json!({"code": "a b c", "gold": 5}), json!({"code": "lurk26"}), json!({"code": "lurk26", "gold": -5})] {
        assert!(run("code", wrong).is_err());
    }
    run("code", json!({"code": "Lurk26", "gold": 500, "gem": 1200, "most": 2})).unwrap();
    assert!(run("code", json!({"code": "lurk26", "gold": 5})).is_err());
    let mut enter = |n: usize, code: &str| {
        let mut world = server.world();
        let before = phones[n].me(&mut world).clone();
        let answer = phones[n].ask(&mut world, 151, 119, msg! { 1 => code }).sub(fields::PROMO).clone();
        for note in answer.msgs(2) {
            assert_eq!(note.sub(31).msgs(2).count(), 2);
            phones[n].ask(&mut world, 39, 41, msg! { 1 => note.text(1) });
        }
        let me = phones[n].me(&mut world);
        (answer.int(3), me.gold - before.gold, me.gems.len() - before.gems.len())
    };
    assert_eq!(enter(0, "wine"), (Some(3), 0, 0));
    assert_eq!(enter(0, " lurk26 "), (Some(1), 500, 1));
    assert_eq!(enter(0, "LURK26"), (Some(2), 0, 0));
    assert_eq!(enter(1, "lurk26"), (Some(1), 500, 1));
    assert_eq!(enter(2, "lurk26"), (Some(3), 0, 0));
    // Codes survive a restart
    server.store.save_all(&mut server.world()).unwrap();
    assert_eq!(Store::open(&folder).unwrap().load().unwrap().codes[0].used.len(), 2);
    run("code_delete", json!({"code": "lurk26"})).unwrap();
    assert!(run("code_delete", json!({"code": "lurk26"})).is_err());
    let _ = std::fs::remove_dir_all(folder);
}

/// Daily deals go in a circle, each is sold once, and one thing drops from the "Chanced Bundle".
#[test]
fn deals_of_the_day_are_sold_once() {
    let mut world = world(0);
    let ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let mut seen = BTreeSet::new();
    for day in 0..5 {
        clock::at(now() + f64::from(day) * DAY, || {
            let me = ann.me(&mut world);
            (me.orbs, me.level) = (1000, 45);
            let deal = |me: &Account| shop::offers(me).into_iter().find(|offer| offer.id.starts_with("deal"));
            let offer = deal(me).unwrap();
            let before = me.clone();
            assert!(shop::purchase(me, &offer.id));
            let price = offer.orbs().unwrap();
            assert_eq!(me.orbs, 1000 - price);
            assert!(offer.before.is_none_or(|before| price * 100 / (100 - offer.cut().unwrap()) == before), "{:?}", offer.before);
            match offer.goods {
                shop::Goods::Chance { wares, .. } => {
                    let What::Lucky { lucky, place } = &me.parcels.last().unwrap().what else { panic!("there is no parcel") };
                    assert_eq!((&wares[*place], &me.deal.got), (lucky, &vec![*place]));
                    me.orbs = 1000;
                    while let Some(again) = deal(me) {
                        assert!(shop::purchase(me, &again.id));
                    }
                    assert_eq!(me.deal.got.iter().collect::<BTreeSet<_>>().len(), wares.len());
                }
                shop::Goods::Wares(wares) => {
                    let mut twin = before;
                    wares.iter().for_each(|ware| goods::give(&mut twin, ware));
                    assert_eq!((twin.potions, twin.gems.len()), (me.potions.clone(), me.gems.len()));
                }
                _ => panic!("not a discount"),
            }
            assert!(deal(me).is_none());
            seen.insert((offer.title, price));
            me.parcels.clear();
        });
    }
    assert_eq!(seen, [("@OFFER_DISCOUNT_2", 140), ("@OFFER_POPUP_HEADER", 150), ("@CHANCED_OFFER_TITLE", 120), ("@CHANCED_OFFER_TITLE", 150), ("@OFFER_DISCOUNT_1", 100)].into());
}

#[test]
fn shop_sells_what_it_shows() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let shown = |world: &World, ann: &Phone| shop::offers(&world.accounts[&ann.id]).into_iter().map(|one| (one.id.clone(), one.orbs().unwrap_or(0))).collect::<Vec<_>>();
    let list = shown(&world, &ann);
    // The phone sees the same: both in the list of offers and on the tab
    let info = ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).clone();
    let ids = |from: &Msg, field: u32| from.msgs(field).map(|one| one.text(1).to_owned()).collect::<Vec<_>>();
    assert_eq!(ids(&info, 61), list.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>());
    assert_eq!(ids(&info, 126), ["SPECIAL", "SUBSCRIPTION", "ARTIFACT", "MAGICSPHERES"]);
    assert_eq!(ids(info.msgs(126).next().unwrap(), 4), ids(&info, 61));

    for (id, price) in list {
        let costume = rules::rules().costumes.iter().any(|one| one.id == id);
        // Nothing is sold without orbs
        if price > 0 {
            ann.me(&mut world).orbs = price - 1;
            assert!(ann.ask(&mut world, 138, 104, msg! { 1 => &id }).sub(fields::PARCELS).list(1).is_empty(), "{id}");
            assert_eq!(ann.me(&mut world).orbs, price - 1);
        }
        ann.me(&mut world).orbs = price;
        let before = ann.me(&mut world).clone();
        let notes: Vec<Msg> = ann.ask(&mut world, 138, 104, msg! { 1 => &id }).sub(fields::PARCELS).msgs(1).cloned().collect();
        // The purchase window always shows what was received
        assert!(notes[0].sub(31).msgs(2).next().is_some(), "{id}");
        assert!(notes.len() == 1 || notes[0].sub(31) == notes[1].sub(31), "{id}");
        // First "sold", after it what dropped from the "Chanced Bundle"
        let left = if price > 0 { 0 } else { rules::shop::GIFT_ORBS };
        assert!(notes[0].int(2) == Some(62) && notes[1..].iter().all(|note| note.int(2) == Some(94)) && ann.me(&mut world).orbs == left, "{id}");
        for note in &notes {
            ann.ask(&mut world, 39, 41, msg! { 1 => note.text(1) });
        }
        let after = ann.me(&mut world).clone();
        assert!(after.parcels.len() == before.parcels.len(), "{id}");
        // The potion that arrives is exactly the one drawn on the card
        if let Some(card) = info.msgs(61).find(|one| one.text(1) == id).and_then(|one| one.sub(4).msgs(2).next()).filter(|card| card.int(1) == Some(3)) {
            let name = totem::REWARD_POTIONS[card.int(4).unwrap() as usize - 1];
            assert_eq!(after.potions.get(name).copied().unwrap_or(0), before.potions.get(name).copied().unwrap_or(0) + card.int(2).unwrap());
        }
        assert_eq!(costume, after.costumes.len() > before.costumes.len(), "{id}");
        // The gift, costume, Thief Pass and daily deal are taken once, the rest, the "Chanced Bundle" too, any number of times
        let once = price == 0 || costume || id == rules::shop::PASS || id.starts_with("deal") && notes.len() == 1;
        assert_eq!(once, !shown(&world, &ann).iter().any(|(left, _)| *left == id), "{id}");
    }
}

#[test]
fn daily_gift_is_free_and_comes_at_once() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let info = ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).clone();
    let gifts: Vec<Msg> = info.msgs(61).filter(|one| one.int(24) == Some(1)).cloned().collect();
    assert_eq!((gifts.len(), gifts[0].get(5).is_some()), (1, false)); // without a price
    let take = |ann: &mut Phone, world: &mut World| ann.ask(world, 205, 151, msg! { 1 => gifts[0].text(1), 2 => "SPECIAL", 3 => false }).sub(fields::USER).clone();
    let orbs = ann.me(&mut world).orbs;
    let info = take(&mut ann, &mut world);
    assert_eq!((info.msgs(26).filter(|note| note.int(2) == Some(107)).count(), info.msgs(61).any(|one| one.text(1) == gifts[0].text(1))), (1, false));
    let richer = ann.me(&mut world).orbs;
    assert!(richer > orbs && info.sub(4).int(2) == Some(richer) && ann.me(&mut world).parcels.is_empty());
    take(&mut ann, &mut world); // it will not work a second time in a day
    assert_eq!(ann.me(&mut world).orbs, richer);
}

#[test]
fn bazaar_gives_away_goods_and_refills_every_day() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[100]);
    let ask = |ann: &mut Phone, world: &mut World, kind: i64, place: i64| ann.ask(world, 150, 118, msg! { 1 => kind, 2 => place });
    let open = |shown: &Msg| shown.sub(81).sub(1).msgs(1).filter(|lot| lot.int(2) == Some(1)).count();
    ann.ask(&mut world, 38, 14, Msg::default());
    let shown = ann.ask(&mut world, 150, 118, msg! { 1 => 3 });
    assert_eq!((open(&shown), shown.sub(81).sub(1).int(3), shown.flag(fields::FRESH)), (LOTS, Some(0), false));
    let first = ann.me(&mut world).bazaar.lots.clone();
    for (n, one) in first.iter().enumerate() {
        assert!(!first[..n].iter().any(|other| other.ware.is_like(&one.ware)), "the goods on the counter differ");
    }
    // Each item is credited at once, it cannot be taken a second time
    let me = ann.me(&mut world);
    (me.gold, me.orbs, me.emeralds, me.potions, me.spells.until) = (0, 100, 0, BTreeMap::new(), BTreeMap::new());
    let wares = [Ware::Gold(7000), Ware::Orbs(6), Ware::Emeralds(15), Ware::Potion("boost_gold".into(), 2), Ware::Spell("TEMPORARY_STEAL_CHANCE".into(), 10)];
    me.bazaar.lots.iter_mut().zip(wares).for_each(|(lot, ware)| lot.ware = ware);
    let rewards = [(2, 7000, Some(1)), (2, 6, Some(2)), (2, 15, Some(4)), (3, 2, None)];
    for (place, (kind, count, money)) in (0..).zip(rewards) {
        let shown = ask(&mut ann, &mut world, 1, place);
        let note = shown.sub(81).msgs(2).next().expect("a parcel with a reward").clone();
        assert_eq!((note.int(2), note.sub(30).int(1), note.sub(30).int(2), shown.flag(fields::FRESH)), (Some(71), Some(kind), Some(count), true));
        assert!(money.is_none() || note.sub(30).int(3) == money);
        assert_eq!(ask(&mut ann, &mut world, 1, place).sub(81).msgs(2).count(), 0);
    }
    ask(&mut ann, &mut world, 1, 99);
    let me = ann.me(&mut world);
    assert_eq!((me.gold, me.orbs, me.emeralds, me.potions["boost_gold"]), (7000, 106, 15, 2));
    // A discarded slot can be filled at once for orbs, an occupied one cannot
    ask(&mut ann, &mut world, 4, 4);
    assert_eq!(ann.me(&mut world).orbs, 106);
    ask(&mut ann, &mut world, 2, 4);
    ask(&mut ann, &mut world, 4, 4);
    ask(&mut ann, &mut world, 4, 0);
    assert_eq!((ann.me(&mut world).orbs, ann.me(&mut world).bazaar.lots.iter().filter(|lot| !lot.gone).count()), (86, 2));
    // A bought item can be taken, however many were taken before, and after 23 hours the empty slots are filled
    assert_eq!(ask(&mut ann, &mut world, 1, 0).sub(81).msgs(2).count(), 1);
    let kept = ann.me(&mut world).bazaar.lots[4].clone();
    ann.me(&mut world).bazaar.at -= 23.0 * HOUR;
    let shown = ann.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).sub(111).clone();
    let me = ann.me(&mut world);
    assert_eq!((shown.int(1), shown.int(3), me.bazaar.lots.len(), me.bazaar.lots.contains(&kept)), (Some(LOTS as i64), Some(0), LOTS, true));
    // The spell adds up with what is still active
    me.spells.until.clear();
    me.bazaar.lots[0].ware = Ware::Spell("TEMPORARY_STEAL_CHANCE".into(), 10);
    me.bazaar.lots[1].ware = Ware::Spell("TEMPORARY_STEAL_CHANCE".into(), 5);
    ask(&mut ann, &mut world, 1, 0);
    let note = ask(&mut ann, &mut world, 1, 1).sub(81).msgs(2).next().unwrap().sub(30).clone();
    assert_eq!((note.int(1), note.int(2), note.text(14)), (Some(16), Some(5), "TEMPORARY_STEAL_CHANCE"));
    assert!((ann.me(&mut world).spells.left("TEMPORARY_STEAL_CHANCE") - 15.0 * 60.0).abs() < 60.0);
}

/// "Lock Breaker Cards": more picks fit, they accumulate faster, and what has accumulated stays when the term ends.
#[test]
fn lock_pick_cards_multiply_the_stock_for_a_month() {
    use crate::rules::cards::{CARDS, TERM};
    let mut world = world(1);
    let mut phone = seeker(&mut world);
    let [silver, golden] = &CARDS;
    let me = phone.me(&mut world);
    let (most, speed) = (me.castle_value(rules::castle::PICKS_MOST), me.castle_value(rules::castle::PICKS_SPEED));
    (me.orbs, me.spare_picks) = (silver.orbs - 1, 0);
    me.fill_picks();
    phone.ask(&mut world, 138, 104, msg! { 1 => silver.id });
    assert_eq!((phone.me(&mut world).picks_most(), phone.me(&mut world).orbs), (most, silver.orbs - 1));
    // Bought: a new record arrives at once, and a full stock becomes not full
    phone.me(&mut world).orbs = silver.orbs + golden.orbs;
    assert!(phone.ask(&mut world, 138, 104, msg! { 1 => silver.id }).flag(fields::FRESH));
    let info = phone.ask(&mut world, 38, 14, Msg::default()).sub(fields::USER).clone();
    let cards: Vec<Msg> = info.sub(120).msgs(1).cloned().collect();
    assert_eq!((info.sub(8).int(2), info.sub(8).int(3), info.sub(4).int(2)), (Some(2 * most), Some(2 * speed), Some(golden.orbs)));
    assert_eq!((cards[0].flag(2), cards[1].flag(2), cards[0].sub(5).text(3)), (true, false, "250"));
    // A second one of the same is not sold, and of two cards the better one applies
    phone.ask(&mut world, 138, 104, msg! { 1 => silver.id });
    phone.ask(&mut world, 138, 104, msg! { 1 => golden.id });
    let me = phone.me(&mut world);
    assert_eq!((me.orbs, me.picks_most(), me.picks_speed(), me.picks()), (0, 8 * most, 8 * speed, most));
    // The term ended: the limit is as before, but the collected picks have not gone anywhere
    clock::at(now() + TERM + DAY, || {
        crate::game::cards::settle(me);
        assert_eq!((me.cards.len(), me.picks_most(), me.picks()), (0, most, 8 * most));
        me.spend_picks(8 * most);
        assert_eq!(me.picks(), 0);
    });
}
