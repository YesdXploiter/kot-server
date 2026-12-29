//! Dungeon walls and everything else that changes how the thief runs: platforms, trampolines, web and gravity switches. A map cell is 128.

use crate::body::Solid;
use crate::physics::{CELL, Frame, Point, RADIUS, SKIN, Strip, feelers, feels, near, nearest, overlap};
use crate::{Dungeon, PLATFORM, SPIDER, SWITCH, TRAMPOLINE};

/// A web is a square with this half side.
const WEB: f64 = 376.32 / 2.0;
/// The map is divided into such patches, and each records the walls near it.
const PATCH: f64 = 64.0;

/// Platform: half length and thickness. Its position is the middle of the top edge.
const LONG: f64 = 74.0;
const THICK: f64 = 6.0;

/// Platform or trampoline: from below and from the side the thief flies right through, and on top he stands.
#[derive(Clone, Copy)]
pub struct Platform {
    pub solid: Solid,
    /// Jumps from a trampoline go higher.
    pub springy: bool,
}

impl Platform {
    fn new([x, y]: Point, springy: bool) -> Platform {
        let above = Some(y - RADIUS + SKIN);
        Platform { solid: Solid { frame: [x - LONG, y, x + LONG, y + THICK], skin: SKIN, rough: false, above }, springy }
    }
}

/// Near a point we check only the walls that can be reached from there.
pub struct Walls {
    room: Vec<Vec<u8>>,
    close: Vec<Vec<Frame>>,
    /// How many patches across and down.
    patches: [i32; 2],
    /// Web centers.
    webs: Vec<Point>,
    pub switches: Vec<Point>,
    pub platforms: Vec<Platform>,
}

impl Walls {
    pub fn new(room: &[String]) -> Walls {
        let room: Vec<Vec<u8>> = room.iter().map(|row| row.bytes().collect()).collect();
        let (width, height) = (CELL * room[0].len() as f64, CELL * room.len() as f64);
        let mut all = Vec::new();
        for (y, row) in room.iter().enumerate() {
            for (x, _) in row.iter().enumerate().filter(|(_, cell)| **cell == b'#') {
                let (x, y) = (x as f64 * CELL, y as f64 * CELL);
                all.push([x, y, x + CELL, y + CELL]);
            }
        }
        all.extend([
            [-500.0, -500.0, 0.0, height + 500.0],
            [width, -500.0, width + 500.0, height + 500.0],
            [-500.0, -500.0, width + 500.0, 0.0],
            [-500.0, height, width + 500.0, height + 500.0],
        ]);
        let mut close = Vec::new();
        let patches = [width, height].map(|size| (size / PATCH) as i32 + 4);
        for y in 0..patches[1] {
            for x in 0..patches[0] {
                let (left, top) = ((x - 2) as f64 * PATCH - 60.0, (y - 2) as f64 * PATCH - 60.0);
                let patch = [left, top, left + PATCH + 120.0, top + PATCH + 120.0];
                close.push(all.iter().filter(|wall| overlap(&patch, wall)).copied().collect());
            }
        }
        Walls { room, close, patches, webs: Vec::new(), switches: Vec::new(), platforms: Vec::new() }
    }

    pub fn of(dungeon: &Dungeon) -> Walls {
        Walls { webs: dungeon.places(SPIDER).collect(), switches: dungeon.places(SWITCH).collect(), platforms: platforms(dungeon).collect(), ..Walls::new(&dungeon.room) }
    }

    /// Whether the thief is stuck in a web.
    pub fn sticky(&self, thief: Point) -> bool {
        self.webs.iter().any(|[x, y]| Strip::new([x - WEB, y - WEB, x + WEB, y + WEB], 0.0).apart(thief) < 0.0)
    }

    /// Which walls the thief touches on this side (0 left, 1 above, 2 right, 3 below): a bit per cell, the map edge is shared.
    pub fn felt(&self, [x, y]: Point, side: usize) -> u32 {
        let feeler = feelers(x, y)[[2, 1, 3, 0][side]];
        let walls = self.near(x, y).iter().filter(|wall| feels(&feeler, wall));
        walls.fold(0, |all, [left, top, right, _]| all | 1 << if right - left == CELL { (top / CELL * 7.0 + left / CELL) as u32 } else { 31 })
    }

    /// Whether this point of the map is empty.
    pub fn empty(&self, x: f64, y: f64) -> bool {
        let (x, y) = ((x / CELL).floor(), (y / CELL).floor());
        x >= 0.0 && y >= 0.0 && self.room.get(y as usize).and_then(|row| row.get(x as usize)).is_some_and(|cell| *cell != b'#')
    }

    pub fn near(&self, x: f64, y: f64) -> &[Frame] {
        let column = ((x / PATCH).floor() as i32 + 2).clamp(0, self.patches[0] - 1);
        let row = ((y / PATCH).floor() as i32 + 2).clamp(0, self.patches[1] - 1);
        &self.close[(row * self.patches[0] + column) as usize]
    }

    /// What bullets and the ball run into: for them a platform is a wall too.
    pub fn firm(&self, x: f64, y: f64) -> impl Iterator<Item = &Frame> + Clone {
        self.near(x, y).iter().chain(self.platforms.iter().map(|platform| &platform.solid.frame))
    }

    /// Whether a circle that flies through everything else touches a wall or a platform.
    pub fn hit(&self, x: f64, y: f64, radius: f64) -> bool {
        self.firm(x, y).any(|wall| near([x, y], nearest(wall, x, y), radius + SKIN))
    }
}

fn platforms(dungeon: &Dungeon) -> impl Iterator<Item = Platform> {
    [PLATFORM, TRAMPOLINE].into_iter().flat_map(|kind| dungeon.places(kind).map(move |at| Platform::new(at, kind == TRAMPOLINE)))
}
