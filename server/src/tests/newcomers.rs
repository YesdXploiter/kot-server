//! A newcomer's first steps: the dungeon they start with, and what is not unlocked at once.

use super::*;

/// Every first dungeon has its own way: another's thief runs along it in the theft lesson, and with an empty one the game crashes.
#[test]
fn newcomers_start_in_different_homes() {
    let mut world = world(0);
    let homes = &rules().lessons.homes;
    for home in homes {
        assert!(matches!(sim::replay(home, &home.way).end, sim::End::Won), "{:?}", home.room);
        assert!(dungeon::number(std::slice::from_ref(home)).is_some());
    }
    let (mut seen, mut offered) = (BTreeSet::new(), BTreeSet::new());
    for n in 0..40 {
        let mut phone = Phone::new(&mut world, &format!("Thief {n}"));
        let own = phone.me(&mut world).home[0].clone();
        let shown = phone.ask(&mut world, 18, 29, msg! { 1 => 0, 2 => false }).sub(fields::MY_DUNGEON).msgs(1).next().unwrap().clone();
        assert_eq!(shown.sub(2).ints(1), own.way.iter().map(|pause| i64::from(*pause)).collect::<Vec<_>>());
        seen.insert(own.room);
        phone.ask(&mut world, 18, 29, msg! { 1 => 1, 2 => false });
        offered.insert(phone.me(&mut world).next_home[0].room.clone());
    }
    assert_eq!((seen.len(), offered.len()), (homes.len(), 2));
}

/// Everything unlocks at the same time as in the original (`docs/original.md`).
#[test]
fn a_newcomer_is_not_shown_what_is_not_open_yet() {
    let mut world = world(0);
    let mut ann = Phone::new(&mut world, "Ann");
    let mut gods = |world: &mut World| ann.ask(world, 211, 153, msg! { 1 => 1 }).sub(114).msgs(3).map(|god| god.int(2).unwrap()).collect::<Vec<_>>();
    assert_eq!(gods(&mut world), [3; 3]); // they wait while the player is learning
    let sold = |world: &mut World| {
        let goods = shop::offers(ann.me(world));
        (goods.len(), goods.iter().filter(|offer| matches!(offer.price, crate::rules::shop::Price::Free)).count(), pass::opened(ann.me(world)))
    };
    clock::at(1_798_934_400.0 + DAY, || { // at the very beginning of a Thief Pass season
        assert_eq!(sold(&mut world), (0, 0, false));
        ann.me(&mut world).tutorial.extend([1, 15, 8, 23, 9, 6, 3, 24]);
        assert!(matches!(sold(&mut world), (1.., 0, false)));
        ann.me(&mut world).tutorial.extend([4, 25, 2, 7, 13, 12, 28, 19]);
        assert!(matches!(sold(&mut world), (1.., 1.., true)));
    });
    ann.ask(&mut world, 211, 153, msg! { 1 => 1 });
    assert_eq!(ann.me(&mut world).blessings.len(), GODS.len());
}
