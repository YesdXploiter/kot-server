//! Homes from `content/homes.json` and the computation itself: play, trap usefulness, placement.

use std::collections::{BTreeMap, BTreeSet};

use sim::{
    BLUE_GUARD, CRYSTAL, CRYSTALS, Crowd, Dungeon, End, GUN, Game, Graded, HOPBLOB, Home, READY, RED_GUARD, Run, SAW, SPIDER, SWITCH, TRAPS, TRAPS_IN_HOUSE, Thief, danger,
    furnish, on_way, replay, scatter, useless,
};

fn homes() -> Vec<Home> {
    serde_json::from_str(include_str!("../../content/homes.json")).unwrap()
}

/// All layouts, with crystals.
fn content() -> Vec<Graded> {
    let crystals = |mut plan: Graded| {
        plan.dungeon.objects.extend(scatter(&plan.dungeon, CRYSTALS).expect("there is no place for crystals"));
        plan
    };
    homes().into_iter().flat_map(|home| home.sets).flatten().map(crystals).collect()
}

/// One saw on the way and two in side pits, where nobody goes.
fn pits() -> Dungeon {
    let room = [".####..", ".......", ".......", ".######"].map(String::from).to_vec();
    let things = [&[1, 576, 370][..], &[2, 64, 483], &[8, 416, 352], &[8, 32, 32], &[8, 32, 480]];
    Dungeon { room, objects: things.map(<[i32]>::to_vec).to_vec(), way: vec![1, 75, 6, 58, 68] }
}

/// The recorded way collects all the crystals, and nothing stands in a wall.
fn check(dungeon: &Dungeon) {
    let run = replay(dungeon, &dungeon.way);
    assert_eq!(run.end, End::Won, "{dungeon:?}");
    assert_eq!(run.crystals.len(), dungeon.objects.iter().filter(|thing| thing[0] == CRYSTAL).count(), "{dungeon:?}");
    assert!(on_way(dungeon), "crystals are off the route: {dungeon:?}");
    assert_eq!(dungeon.impossible(), None, "the editor would not allow this: {dungeon:?}");
    for thing in &dungeon.objects {
        // for a red guard we also check the other end of the path, for a blue one the center of the circle
        let far = if [RED_GUARD, BLUE_GUARD].contains(&thing[0]) { [thing[3], thing[4]] } else { [0, 0] };
        for [x, y] in [[thing[1], thing[2]], [thing[1] + far[0], thing[2] + far[1]]] {
            assert_eq!(dungeon.room[(y / 128) as usize].as_bytes()[(x / 128) as usize], b'.', "{thing:?} in a wall: {dungeon:?}");
        }
    }
}

#[test]
fn every_home_follows_the_rules() {
    let (homes, all) = (homes(), content());
    let numbers: BTreeSet<usize> = homes.iter().map(|home| home.number).collect();
    let rooms: BTreeSet<&Vec<String>> = homes.iter().map(|home| &home.bare.room).collect();
    assert_eq!([numbers.len(), rooms.len()], [homes.len(); 2], "some dungeons are the same");
    assert!(homes.len() >= 45, "dungeons left {}", homes.len());
    let mut traps: BTreeMap<i32, usize> = BTreeMap::new();
    for home in &homes {
        let [simple, master] = [0, 1].map(|set| home.sets[set][0].difficulty);
        assert!(master > simple, "dungeon {}: the master set {master} is not harder than the simple one {simple}", home.number);
        assert!(home.sets.len() == 2 && home.sets.iter().all(|set| !set.is_empty()), "dungeon {}", home.number);
        for set in &home.sets {
            let kinds = |plan: &Graded| plan.dungeon.traps().map(|n| plan.dungeon.objects[n][0]).collect::<Vec<_>>();
            let sorted = |plan: &Graded| { let mut kinds = kinds(plan); kinds.sort_unstable(); kinds };
            assert!(set.iter().all(|plan| sorted(plan) == sorted(&set[0])), "dungeon {}: the set has different traps", home.number);
            assert!(kinds(&set[0]).iter().collect::<BTreeSet<_>>().len() > 1, "dungeon {}: three traps alike", home.number);
            kinds(&set[0]).into_iter().for_each(|kind| *traps.entry(kind).or_default() += 1);
        }
    }
    for one in &all {
        check(&one.dungeon);
        assert!((0.0..=10.0).contains(&one.difficulty));
        assert_eq!(one.dungeon.traps().count(), TRAPS_IN_HOUSE, "not three traps: {:?}", one.dungeon);
    }
    assert!(traps[&SAW] * 2 <= traps.values().sum(), "more than half are saws: {traps:?}");
    assert!(TRAPS[..READY].iter().all(|kind| traps.get(kind).is_some_and(|count| *count >= 3)), "not all kinds of traps: {traps:?}");
    let different: BTreeSet<_> = all.iter().map(|one| (&one.dungeon.room, &one.dungeon.objects)).collect();
    assert_eq!(different.len(), all.len(), "some layouts are the same");
}

/// Whatever comes up in a random set, any home will have spots for it on the way of one of the ready-made sets: the server tries the same way.
#[test]
fn any_traps_fit_any_house() {
    for (n, home) in homes().iter().enumerate() {
        let ready = &home.sets[0][0].dungeon;
        for (kind, next) in TRAPS.iter().zip(TRAPS.iter().cycle().skip(n + 1)) {
            let kinds = [*kind, *next, SAW];
            if (*kind, *next) == (SPIDER, SPIDER) || kinds == [SAW; 3] || kinds.contains(&HOPBLOB) && !ready.suits_hopblob() {
                continue;
            }
            let made = (0..5).find_map(|seed| home.sets.iter().find_map(|set| furnish(&set[0].dungeon, &kinds, seed))).unwrap_or_else(|| panic!("dungeon {}: {kinds:?} could not be placed", home.number));
            assert_eq!((made.traps().count(), made.impossible(), replay(&made, &made.way).end), (TRAPS_IN_HOUSE, None, End::Won));
        }
    }
}

/// With a gravity switch most homes are beaten differently than without it.
#[test]
fn a_switch_changes_the_way() {
    let turned = |home: &&Home| home.bare.objects.iter().any(|thing| thing[0] == SWITCH);
    let changes = |home: &&Home| {
        let whole = &home.sets[0][0].dungeon;
        let mut plain = whole.clone();
        plain.objects.retain(|thing| thing[0] != SWITCH);
        replay(&plain, &whole.way).at != replay(whole, &whole.way).at
    };
    let homes = homes();
    let all: Vec<&Home> = homes.iter().filter(turned).collect();
    let other = all.iter().filter(|home| changes(home)).count();
    assert!(other * 3 >= all.len() * 2, "beaten another way {other} of {}", all.len());
}

/// Every trap in a home hinders someone. We don't check all of them: it takes long.
#[test]
fn no_home_has_useless_traps() {
    let step = if cfg!(debug_assertions) { 40 } else { 8 };
    // without crystals: thieves turn off for them, and the picture differs a little from time to time
    for one in homes().iter().flat_map(|home| home.sets.iter().flatten()).step_by(step) {
        assert_eq!(useless(&one.dungeon), [0; 0], "extra traps: {:?}", one.dungeon);
    }
}

#[test]
fn saws_in_side_pits_are_useless() {
    assert_eq!(useless(&pits()), [3, 4]);
}

#[test]
fn useless_traps_are_found() {
    let useful = |dungeon: &Dungeon| danger(dungeon).iter().filter(|trap| trap.useful()).map(|trap| trap.object).collect::<Vec<_>>();
    assert_eq!(useful(&pits()), [2]);
    // a cannon at the left wall: facing the wall it hits no one
    let mut dungeon = pits();
    dungeon.objects.push(vec![GUN, 32, 160, 0]);
    let gun = danger(&dungeon).pop().unwrap();
    assert!(gun.object == 5 && gun.worth < 0.1);
}

/// The replay ends at this step, after half a minute, even if the thief is still running.
const REPLAYED: i32 = 1799;

#[test]
fn a_played_raid_is_a_true_record() {
    let mut disarmed = 0;
    for one in content().iter().step_by(25) {
        let mut game = Game::new(&one.dungeon);
        for seed in 0..6 {
            // the last two are clumsy and hardy: they get the trap disabling
            let (thief, harm) = if seed < 4 {
                (Thief { skill: seed as f64 / 4.0, health: 40, seed }, 15)
            } else {
                (Thief { skill: -1.0, health: 1000, seed }, 1)
            };
            let run = game.play(&thief, |_| harm);
            if seed == 0 {
                assert_eq!(run, sim::play(&one.dungeon, &thief, |_| harm), "the same run with the same seed");
            }
            assert_eq!(run.health, (thief.health - harm * run.deaths.len() as i32).max(0));
            assert_eq!(run.ways.len(), run.ticks.len());
            assert!(run.disarmed.is_empty() || run.deaths.len() >= 7);
            disarmed += run.disarmed.len();
            let mut calmer = one.dungeon.clone();
            run.disarmed.iter().rev().for_each(|object| drop(calmer.objects.remove(*object)));
            for (n, (way, ticks)) in run.ways.iter().zip(&run.ticks).enumerate() {
                let dungeon = if n < 7 { &one.dungeon } else { &calmer };
                let dead = way.last() == Some(&-1);
                let seen = replay(dungeon, if dead { &way[..way.len() - 2] } else { way });
                match seen.end {
                    End::Won => assert!(run.won && n + 1 == run.ways.len() && seen.tick + 1 == *ticks),
                    // gave up and left before the trap would have got him
                    End::Died(_) if !dead => assert!(!run.won && seen.tick > *ticks),
                    End::Died(object) => {
                        let place = seen.at.map(|value| value.round_ties_even() as i32);
                        assert_eq!(run.deaths[n], [place[0], place[1], dungeon.objects[object][0]]);
                        assert_eq!((way[..way.len() - 1].iter().sum::<i32>(), seen.tick), (*ticks, *ticks));
                    }
                    End::Lost => assert!(if dead { *ticks >= REPLAYED } else { !run.won }),
                }
            }
        }
    }
    assert!(disarmed > 0, "no trap was disabled");
}

#[test]
fn a_master_dies_less_than_a_beginner() {
    let deaths = |skill: f64| -> usize {
        let play = |one: &Graded| {
            let mut game = Game::scouted(&one.dungeon);
            (0..10).map(|seed| game.play(&Thief { skill, health: 1000, seed }, |_| 1).deaths.len()).sum::<usize>()
        };
        content().iter().step_by(10).map(play).sum()
    };
    let (beginner, master) = (deaths(0.0), deaths(1.0));
    assert!(beginner > 3 * master, "beginner {beginner}, master {master}");
}

/// A hard spot gets spam-tapped: by a weak player more often than by a strong one, but not every time.
#[test]
fn nervous_thieves_tap_too_much() {
    // share of taps right after the previous one
    let hurried = |skill: f64| -> f64 {
        let (mut taps, mut hurried) = (0, 0);
        for one in content().iter().step_by(10) {
            let mut game = Game::new(&one.dungeon);
            for way in (0..20).flat_map(|seed| game.play(&Thief { skill, health: 1000, seed }, |_| 100).ways) {
                let way = way.strip_suffix(&[-1]).map_or(&way[..], |way| &way[..way.len() - 1]);
                taps += way.len();
                hurried += way.iter().skip(1).filter(|pause| **pause <= 10).count();
            }
        }
        hurried as f64 / taps as f64
    };
    let [weak, beginner, master] = [-0.5, 0.0, 1.0].map(hurried);
    assert!(weak < 0.5 && weak > beginner && beginner > 2.0 * master, "weak {weak:.2}, beginner {beginner:.2}, master {master:.2}");
}

/// Otherwise the rating promises a dungeon easier than it is.
#[test]
fn a_master_seldom_dies_in_any_dungeon() {
    for one in content().iter().step_by(4) {
        let mut game = Game::scouted(&one.dungeon);
        let runs: Vec<Run> = (0..20).map(|seed| game.play(&Thief { skill: 1.0, health: 1000, seed }, |_| 1)).collect();
        let deaths: usize = runs.iter().map(|run| run.deaths.len()).sum();
        assert!(deaths <= 20, "difficulty {}: {deaths} deaths in 20 raids: {:?}", one.difficulty, one.dungeon);
        let stuck = |run: &Run| !run.won && run.ways.last().is_some_and(|way| way.last() != Some(&-1));
        assert!(runs.iter().filter(|run| stuck(run)).count() <= 1, "difficulty {}: the thief gets stuck: {:?}", one.difficulty, one.dungeon);
    }
}

/// Skill can also be below zero: such thieves must die even more often than a newcomer.
#[test]
fn the_weaker_the_thief_the_more_he_dies() {
    let room = ["..#...#", "..#..##", ".....#.", ".###..."].map(String::from).to_vec();
    let objects = vec![vec![sim::DOOR, 704, 498], vec![sim::TOTEM, 320, 355], vec![RED_GUARD, 864, 480, 0, -192], vec![SAW, 864, 352], vec![SAW, 544, 224]];
    let mut game = Game::new(&Dungeon { room, objects, way: Vec::new() });
    let mut deaths = |skill| (0..200).map(|seed| game.play(&Thief { skill, health: 40, seed }, |_| 5).deaths.len()).sum::<usize>();
    let all = [-1.25, -0.42, 0.0, 0.6].map(&mut deaths);
    assert!(all.windows(2).all(|pair| pair[0] > pair[1] * 3 / 2), "deaths: {all:?}");
}

/// All placed traps are needed, and the owner gets past them.
#[test]
fn a_crowd_finds_good_places() {
    let home = &homes()[1];
    let mut crowd = Crowd::new(&home.bare).unwrap();
    let kinds = [SAW, GUN, RED_GUARD];
    let made: Vec<Dungeon> = (0..40).filter_map(|seed| crowd.arrange(&kinds, 0.3, seed)).take(3).collect();
    assert_eq!(made.len(), 3);
    for one in &made {
        assert_eq!((one.traps().count(), one.impossible(), replay(one, &one.way).end), (TRAPS_IN_HOUSE, None, End::Won));
    }
    assert!(made.iter().any(|one| danger(one).iter().all(|trap| trap.useful())));
}
