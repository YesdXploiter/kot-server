//! Traps in an empty room where the thief runs to the right wall and stands: whether the timings from the game code match.

use sim::{BLUE_GUARD, Dungeon, ELECTRO, End, FLAME, HOPBLOB, HOUND, PLATFORM, RED_GUARD, RICOCHET, ROASTER, Replay, SAW, SPIDER, SWITCH, TOTEM, WARDER, replay};

fn hall(totem: [i32; 2], trap: &[i32]) -> Dungeon {
    let objects = vec![vec![sim::DOOR, 832, 498], vec![TOTEM, totem[0], totem[1]], trap.to_vec()];
    Dungeon { room: vec![".......".into(); 4], objects, way: Vec::new() }
}

/// At which step the trap kills one who stands and waits.
fn waits(trap: &[i32]) -> Replay {
    let run = replay(&hall([96, 99], trap), &[]);
    assert_eq!(run.end, End::Died(2), "{trap:?}");
    run
}

/// The timings were computed by the game code itself. If the thief ran into a trap in the middle of a step, the model writes one step more.
#[test]
fn each_trap_kills_on_time() {
    let traps: [(&[i32], i32); 6] = [
        (&[ROASTER, 160, 96], 107),
        (&[FLAME, 736, 480, 180], 69),
        (&[ELECTRO, 736, 480, 180], 2),
        (&[WARDER, 608, 480, 180, 0, -64], 70),
        (&[HOUND, 736, 480, 270], 27),
        (&[HOPBLOB, 608, 480, 1], 157),
    ];
    for (trap, tick) in traps {
        let late = waits(trap).tick - tick;
        assert!((0..=1).contains(&late), "{trap:?} {late}");
    }
    // the spider's paw is visible only on screen: 5.8 seconds in the web, at the very end it flies to the thief
    let web = waits(&[SPIDER, 736, 352]);
    assert!((341..=348).contains(&web.tick), "{}", web.tick);
}

/// A jump on the run cools the thief, and the roaster starts over. A hound on another surface does not notice him.
#[test]
fn traps_that_watch_the_thief_can_be_fooled() {
    let mut hot = hall([96, 99], &[ROASTER, 160, 96]);
    hot.objects[0] = vec![sim::DOOR, 64, 498];
    assert_eq!(replay(&hot, &[]).tick, 108);
    assert_eq!(replay(&hot, &[60]).tick, 209);
    assert_eq!(replay(&hall([96, 99], &[HOUND, 736, 32, 90]), &[]).end, End::Lost);
}

/// In a web the same jump takes twice as long. The switch drops the thief to the ceiling, and there the chest can be reached without taps.
#[test]
fn web_slows_and_switch_turns_gravity() {
    let run = |trap: &[i32]| {
        let mut dungeon = hall([700, 483], trap);
        dungeon.objects[0] = vec![sim::DOOR, 64, 498];
        let run = replay(&dungeon, &[]);
        assert_eq!(run.end, End::Won, "{run:?}");
        run.tick
    };
    assert_eq!(run(&[SPIDER, 352, 352]) - run(&[SWITCH, 32, 32]), 272 - 161);
    let mut turned = hall([448, 40], &[SWITCH, 288, 480]);
    turned.objects[0] = vec![sim::DOOR, 64, 498];
    let run = replay(&turned, &[]);
    assert_eq!(run.end, End::Won, "{run:?}");
    assert!(run.at[1] < 100.0, "{run:?}");
}

/// Rules of the game's editor. The door here is at 832, 498, the chest at 128, 99.
#[test]
fn the_editor_keeps_traps_in_their_places() {
    let fits = |trap: &[i32]| hall([128, 99], trap).impossible().is_none();
    // Two half-cells in each direction from the door and one from the chest
    for (near, far) in [
        ([SAW, 736, 480], [SAW, 672, 480]), ([SAW, 864, 352], [SAW, 864, 288]), ([SAW, 160, 96], [SAW, 224, 96]), ([SAW, 96, 32], [SAW, 96, 160]),
        ([SWITCH, 704, 448], [SWITCH, 640, 448]), ([SWITCH, 192, 64], [SWITCH, 256, 64]),
    ] {
        assert!(!fits(&near) && fits(&far), "{near:?} {far:?}");
    }
    let door = |y: i32, trap: &[i32]| Dungeon { objects: vec![vec![sim::DOOR, 320, y], vec![TOTEM, 832, 483], trap.to_vec()], ..hall([128, 99], trap) }.impossible().is_none();
    // A blue guard is not allowed under the door either, a ricochet not at its right shoulder, the others may be there
    assert!(!door(114, &[BLUE_GUARD, 288, 224, 0, 64]) && door(114, &[SAW, 288, 224]) && door(114, &[BLUE_GUARD, 224, 224, 0, 64]));
    assert!(!door(242, &[RICOCHET, 480, 160, 45]) && door(242, &[SAW, 480, 160]) && door(242, &[RICOCHET, 480, 224, 45]));
    // Rotation, path length, wall behind
    for (wrong, right) in [
        (&[HOUND, 480, 416, 270][..], &[HOUND, 480, 480, 270][..]), (&[FLAME, 480, 480, 45], &[FLAME, 480, 480, 90]),
        (&[RED_GUARD, 480, 480, 128, 0], &[RED_GUARD, 480, 480, -192, 0]), (&[WARDER, 480, 480, 180, 0, 64], &[WARDER, 480, 480, 180, 0, -64]),
        (&[SAW, 480, 470], &[SAW, 480, 416]), (&[PLATFORM, 480, 384], &[PLATFORM, 448, 384]), (&[HOPBLOB, 480, 480, 0], &[HOPBLOB, 480, 480, -1]),
    ] {
        assert!(!fits(wrong) && fits(right), "{wrong:?} {right:?}");
    }
}
