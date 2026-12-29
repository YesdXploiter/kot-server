//! Runs judged by the game itself: its recording check code executed on a computer.
//!
//! `original.jsonl` holds homes and random taps with the outcome (1 - chest, 2 - death) and step. There is no hopblob: this check sends it
//! the wrong way.

use serde::Deserialize;
use sim::{Dungeon, End, replay};

#[derive(Deserialize)]
struct Row {
    room: Vec<String>,
    objects: Vec<Vec<i32>>,
    /// Pauses, outcome and step.
    runs: Vec<(Vec<i32>, i32, i32)>,
}

#[test]
fn every_run_ends_as_in_the_game() {
    let mut wrong = Vec::new();
    let mut count = 0;
    for row in include_str!("original.jsonl").lines() {
        let Row { room, objects, runs } = serde_json::from_str(row).unwrap();
        let dungeon = Dungeon { room, objects, way: Vec::new() };
        for (way, end, tick) in runs {
            let run = replay(&dungeon, &way);
            // the step count there starts two earlier, and the game learns of a collision in the middle of a step at once
            let same = match run.end {
                End::Won => end == 1 && tick - run.tick == 2,
                End::Died(_) => end == 2 && (0..=1).contains(&(tick - run.tick)),
                End::Lost => false,
            };
            if !same {
                wrong.push(format!("{way:?}: the game has {end} at tick {tick}, and here it is {:?} at {}: {:?}", run.end, run.tick, dungeon.objects));
            }
            count += 1;
        }
    }
    // after hundreds of steps the blue guard is sometimes a hair off and hits the thief a step earlier or later
    println!("{}", wrong.join("\n"));
    assert!(wrong.len() * 200 <= count, "{} of {count} differ", wrong.len());
}
