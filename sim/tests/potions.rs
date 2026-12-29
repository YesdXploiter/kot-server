//! Potions: recordings are honest, a potion helps as much as it should, and the impossible stays impossible.

use sim::{Dungeon, End, Game, Graded, Home, Potion, SAW, Thief, play, replay, replay_gang};

const ALL: [Potion; 4] = [Potion::Disarm, Potion::Slow, Potion::Gang, Potion::Ghost];

fn content() -> Vec<Graded> {
    let homes: Vec<Home> = serde_json::from_str(include_str!("../../content/homes.json")).unwrap();
    homes.into_iter().flat_map(|home| home.sets).flatten().collect()
}

fn house(room: [&str; 4], saws: &[[i32; 2]]) -> Dungeon {
    let mut objects = vec![vec![sim::DOOR, 64, 498], vec![sim::TOTEM, 832, 483]];
    objects.extend(saws.iter().map(|[x, y]| vec![SAW, *x, *y]));
    Dungeon { room: room.map(String::from).to_vec(), objects, way: Vec::new() }
}

/// A game played from a recording ends the same way and at the same step.
#[test]
fn a_drunk_raid_is_a_true_record() {
    let mut heirs = 0;
    for one in content().iter().step_by(30) {
        let mut game = Game::new(&one.dungeon);
        for potions in [&ALL[..1], &ALL[1..2], &ALL[2..3], &ALL[3..], &ALL[..]] {
            for seed in 0..5 {
                let thief = Thief { skill: seed as f64 / 2.0 - 1.0, health: 60, seed };
                let run = game.play_with(&thief, potions, |_| 9);
                assert_eq!(run.dispelled.is_some(), potions.contains(&Potion::Disarm));
                let mut place = one.dungeon.clone();
                if let Some(object) = run.dispelled {
                    assert_eq!(Some(object), one.dungeon.traps().next());
                    place.objects.remove(object);
                }
                let gang = potions.contains(&Potion::Gang);
                for (way, ticks) in run.ways.iter().zip(&run.ticks).filter(|(_, ticks)| **ticks < 1800) {
                    let taps = way.strip_suffix(&[-1]).map_or(&way[..], |way| &way[..way.len() - 1]);
                    let seen = if gang { replay_gang(&place, taps) } else { replay(&place, taps) };
                    match seen.end {
                        End::Won => assert!(run.won && seen.tick + 1 == *ticks, "{potions:?} {way:?}"),
                        End::Died(_) => assert_eq!((way.last(), seen.tick), (Some(&-1), *ticks), "{potions:?} {way:?}"),
                        End::Lost => assert!(!run.won && way.last() != Some(&-1), "{potions:?} {way:?}"),
                    }
                    heirs += (gang && seen.end == End::Won && replay(&place, taps).end != End::Won) as i32;
                }
            }
        }
    }
    assert!(heirs > 0, "the gang never helped the main thief out");
}

#[test]
fn without_potions_nothing_changes() {
    for one in content().iter().step_by(60) {
        let thief = Thief { skill: 0.0, health: 40, seed: 5 };
        assert_eq!(Game::new(&one.dungeon).play_with(&thief, &[], |_| 7), play(&one.dungeon, &thief, |_| 7));
    }
}

/// With each potion thieves die less often and get through no less often; a strong thief has hardly anything left to be helped with.
/// With a potion the same thief runs differently and may be unlucky here and there, so thieves of every skill are counted together.
#[test]
fn potions_help() {
    let mut games: Vec<Game> = content().iter().step_by(12).map(|one| Game::new(&one.dungeon)).collect();
    let mut score = |potions: &[Potion]| {
        let mut runs = Vec::new();
        for game in &mut games {
            let thieves = [-0.5, 0.0, 0.5].into_iter().flat_map(|skill| (0..10).map(move |seed| Thief { skill, health: 40, seed }));
            runs.extend(thieves.map(|thief| game.play_with(&thief, potions, |_| 9)));
        }
        (runs.iter().filter(|run| run.won).count(), runs.iter().map(|run| run.deaths.len()).sum::<usize>())
    };
    let (won, deaths) = score(&[]);
    for potion in ALL {
        let (better, fewer) = score(&[potion]);
        assert!(better >= won && fewer < deaths, "{potion:?}: wins {won} -> {better}, deaths {deaths} -> {fewer}");
    }
    let (better, fewer) = score(&ALL);
    assert!(better > won && fewer * 4 < deaths, "all at once: wins {won} -> {better}, deaths {deaths} -> {fewer}");
}

#[test]
fn no_potion_does_the_impossible() {
    let wall = house(["...#..."; 4], &[[200, 400]]);
    let saws = house(["...#...", "...#...", "...#...", "......."], &[[448, 404], [448, 448], [448, 492]]);
    for (place, potions) in [(&wall, &ALL[..]), (&saws, &ALL[1..])] {
        let mut game = Game::new(place);
        for seed in 0..100 {
            let run = game.play_with(&Thief { skill: (seed % 5) as f64 / 4.0, health: 40, seed }, potions, |_| 9);
            assert!(!run.won, "{place:?} {run:?}");
        }
    }
}

/// The gang leaves the door one by one every 5 steps, and only the death of the last thief takes health.
#[test]
fn the_gang_dies_with_its_last_thief() {
    let place = house([".......", ".......", ".......", "......."], &[[600, 498]]);
    let (one, gang) = (replay(&place, &[]), replay_gang(&place, &[]));
    assert_eq!((one.end, gang.end), (End::Died(2), End::Died(2)));
    assert_eq!((gang.tick, gang.at), (one.tick + 25, one.at));
}
