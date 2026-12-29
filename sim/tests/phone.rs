//! Recordings from a phone: the model must end each attempt where the game ended it.
//!
//! `phone.jsonl` was collected on December 24 and 26, 2026 from real raids in our own homes: 11 homes, 49 attempts. In older recordings
//! cannons stood at an unknown angle, so there are no cannons there.

use serde::Deserialize;
use sim::{Dungeon, End, replay};

#[derive(Deserialize)]
struct Row {
    #[serde(flatten)]
    dungeon: Dungeon,
    ways: Vec<Vec<i32>>,
    /// The item the game disabled, and from which attempt.
    disarmed: Option<(usize, usize)>,
}

#[test]
fn every_attempt_ends_as_on_the_phone() {
    for row in include_str!("phone.jsonl").lines() {
        let row: Row = serde_json::from_str(row).unwrap();
        for (n, way) in row.ways.iter().enumerate() {
            let mut dungeon = row.dungeon.clone();
            if let Some((object, _)) = row.disarmed.filter(|(_, from)| n >= *from) {
                dungeon.objects.remove(object);
            }
            let Some(way) = way.strip_suffix(&[-1]) else {
                assert_eq!(replay(&dungeon, way).end, End::Won, "{way:?}: {dungeon:?}");
                continue;
            };
            let run = replay(&dungeon, &way[..way.len() - 1]);
            // if the thief ran into a trap in the middle of a step, the game learns of it at once
            let late = run.tick - way.iter().sum::<i32>();
            assert!(matches!(run.end, End::Died(_)) && (0..=1).contains(&late), "{way:?} {:?}, difference in ticks {late}: {dungeon:?}", run.end);
        }
    }
}
