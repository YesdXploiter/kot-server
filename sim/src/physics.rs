//! Thief movement: numbers and order of operations are from the code of game 2.85. A map cell is 128.
//! The thief runs by himself, to the right at first, and only a jump off a wall changes direction.

use std::f64::consts::{FRAC_PI_2, PI};

use crate::body::{Body, Hold, SINKS, solid};
use crate::walls::{Platform, Walls};

pub const CELL: f64 = 128.0;
/// Game step in seconds.
pub const TICK: f64 = 0.0167;
pub const RADIUS: f64 = 26.675 / 2.0;
/// The thief's body reaches no farther than this from his center, sideways, up or down.
pub const BODY: f64 = RADIUS + SENSOR + SKIN;
pub const TOTEM_RADIUS: f64 = 40.0;
/// The distance at which the thief picks up a crystal: measured on a phone with rows of crystals around the door.
pub const CRYSTAL_REACH: f64 = RADIUS + 12.0;
/// A tap can come this many steps early: the jump will fire by itself.
pub const BUFFER: i32 = 11;

pub const GRAVITY: f64 = 1500.0;
/// Speeds: running, flight after a jump, sliding down a wall.
const RUN: f64 = 220.0;
pub const FLY: f64 = 200.0;
pub const SLIDE: f64 = 100.0;
/// Push off the ground and off a wall.
pub const JUMP: f64 = 31300.0 * TICK;
pub const WALL_JUMP: f64 = 34174.0 * TICK;
const SPRING_JUMP: f64 = 48696.0 * TICK;
/// For this many steps after a jump a wall does not slow him down.
const FRESH: u8 = 18;
/// For this many seconds a tap waits until a jump becomes possible.
const WAITS: f64 = 0.2;
/// The thief feels walls with four segments: they are this much beyond the circle and this much shorter than it at each end.
const SENSOR: f64 = 2.0;
/// All straight edges in the game have thickness: they touch slightly before they meet.
pub const SKIN: f64 = 0.2;
const THIEF: Body = Body::ball(RADIUS);
/// The game snaps to this grid a thief who jumped level with a platform.
const GRID: f64 = 64.0;
/// The thief's time runs twice as slow in a web, while the speed is the same.
const WEB_SLOWS: f64 = 0.5;
/// Gravity switch: a circle that flips gravity until the end of the attempt.
pub const SWITCH_RADIUS: f64 = 40.0;

pub type Point = [f64; 2];
/// Edges: left, top, right, bottom.
pub type Frame = [f64; 4];

pub fn near(a: Point, b: Point, reach: f64) -> bool {
    let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
    dx * dx + dy * dy < reach * reach
}

pub fn gap(a: Point, b: Point) -> f64 {
    let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
    (dx * dx + dy * dy).sqrt()
}

/// The angle of a direction as the game computes it: it is off by up to four degrees, so the homing cannon shoots slightly past the thief.
pub fn aim([x, y]: Point) -> f64 {
    let angle = FRAC_PI_2 * y.abs() / (x.abs() + y.abs()).max(f64::MIN_POSITIVE);
    (if x < 0.0 { PI - angle } else { angle }).copysign(y)
}

/// Cosine and sine as the game computes them: approximate, with an error of up to a thousandth.
pub fn direction(angle: f64) -> Point {
    let sine = |angle: f64| {
        let turn = (angle / PI + 1.0).rem_euclid(2.0) - 1.0;
        let rough = 4.0 * turn * (1.0 - turn.abs());
        rough + 0.225 * (rough * rough.abs() - rough)
    };
    [sine(angle + FRAC_PI_2), sine(angle)]
}

/// How far a trap point falls short of the thief's body. The body is a circle and the segments he feels walls with: in the game a trap
/// kills by touching any part, and the chest too is taken with any part.
pub fn clear(thief: Point, trap: Point) -> f64 {
    let (far, aside) = sides(thief, trap);
    let sensor = (far - RADIUS - SENSOR).hypot((aside - RADIUS + SENSOR).max(0.0)) - SKIN;
    sensor.min(gap(thief, trap) - RADIUS)
}

/// The same as `clear(thief, trap) < radius`, but faster.
pub fn touches(thief: Point, trap: Point, radius: f64) -> bool {
    let (far, aside) = sides(thief, trap);
    let (out, past) = (far - RADIUS - SENSOR, (aside - RADIUS + SENSOR).max(0.0));
    let (round, sensor) = (RADIUS + radius, radius + SKIN);
    out < sensor && (far * far + aside * aside < round * round || out * out + past * past < sensor * sensor)
}

/// Distances along the axes: the larger first. Closest to the trap is the segment on the side where it is farther.
fn sides(thief: Point, trap: Point) -> (f64, f64) {
    let (dx, dy) = ((thief[0] - trap[0]).abs(), (thief[1] - trap[1]).abs());
    if dx > dy { (dx, dy) } else { (dy, dx) }
}

/// A band of fire or of a beam: a rectangle whose corners are cut by round with an arc of three straight lines. round 0 is just a rectangle.
#[derive(Clone, Copy)]
pub struct Strip {
    /// What is left after taking round off every side.
    pub core: Frame,
    pub round: f64,
}

impl Strip {
    pub fn new([left, top, right, bottom]: Frame, round: f64) -> Strip {
        Strip { core: [left + round, top + round, right - round, bottom - round], round }
    }

    /// How far it falls short of the thief's body.
    pub fn apart(&self, [x, y]: Point) -> f64 {
        // a segment next to the band is the same as a point next to a band that is longer by that segment
        let feelers = feelers(x, y).map(|[left, top, right, bottom]| {
            let (dx, dy, [a, b, c, d]) = ((right - left) / 2.0, (bottom - top) / 2.0, self.core);
            self.far([a - dx, b - dy, c + dx, d + dy], (left + right) / 2.0, (top + bottom) / 2.0) - SKIN
        });
        feelers.into_iter().fold(self.far(self.core, x, y) - RADIUS, f64::min) - SKIN
    }

    fn far(&self, core: Frame, x: f64, y: f64) -> f64 {
        let near = nearest(&core, x, y);
        let (dx, dy) = ((x - near[0]).abs(), (y - near[1]).abs());
        if dx == 0.0 || dy == 0.0 || self.round == 0.0 {
            return (dx.hypot(dy) - self.round).max(0.0);
        }
        let corner = |turn: f64| [self.round * turn.to_radians().cos(), self.round * turn.to_radians().sin()];
        let side = |turn: f64| {
            let (a, b) = (corner(turn), corner(turn + 30.0));
            let (ax, ay) = (b[0] - a[0], b[1] - a[1]);
            let part = (((dx - a[0]) * ax + (dy - a[1]) * ay) / (ax * ax + ay * ay)).clamp(0.0, 1.0);
            let outside = ax * (dy - a[1]) - ay * (dx - a[0]) < 0.0;
            if outside { gap([dx, dy], [a[0] + ax * part, a[1] + ay * part]) } else { f64::MAX }
        };
        let far = side(0.0).min(side(30.0)).min(side(60.0));
        if far == f64::MAX { 0.0 } else { far }
    }
}

/// Whether the thief's circle, going from from to to, runs into a stationary obstacle of this radius. In one step he can both graze it
/// with his edge and move away.
pub fn grazes(from: Point, to: Point, trap: Point, radius: f64) -> bool {
    let ([dx, dy], [x, y]) = ([to[0] - from[0], to[1] - from[1]], [trap[0] - from[0], trap[1] - from[1]]);
    let length = dx * dx + dy * dy;
    let part = if length == 0.0 { 0.0 } else { ((x * dx + y * dy) / length).clamp(0.0, 1.0) };
    near([x, y], [dx * part, dy * part], RADIUS + radius - SINKS)
}

pub fn overlap(a: &Frame, b: &Frame) -> bool {
    a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
}

/// The segments the thief feels the floor, ceiling, left wall and right wall with.
pub fn feelers(x: f64, y: f64) -> [Frame; 4] {
    sides_of([x, y], RADIUS + SENSOR, RADIUS - SENSOR)
}

/// Segments below, above, left and right of the center: at what distance from it and of what half length.
pub fn sides_of([x, y]: Point, far: f64, half: f64) -> [Frame; 4] {
    [[x - half, y + far, x + half, y + far], [x - half, y - far, x + half, y - far], [x - far, y - half, x - far, y + half], [x + far, y - half, x + far, y + half]]
}

/// A segment is a rectangle too.
pub fn feels(feeler: &Frame, wall: &Frame) -> bool {
    let apart = |low: usize| (wall[low] - feeler[low + 2]).max(feeler[low] - wall[low + 2]).max(0.0);
    let (dx, dy) = (apart(0), apart(1));
    dx.max(dy) < 2.0 * SKIN && (dx.min(dy) == 0.0 || dx.hypot(dy) < 2.0 * SKIN)
}

pub fn nearest(wall: &Frame, x: f64, y: f64) -> Point {
    [x.max(wall[0]).min(wall[2]), y.max(wall[1]).min(wall[3])]
}

/// What the thief feels under him if there is a platform. On the way up he does not notice it, and if he stays pressed against it like that,
/// he will not be able to jump even after standing on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Perch {
    Nothing,
    Unnoticed,
    Floor,
}

/// The thief's state at a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub at: Point,
    pub speed: Point,
    /// 1 - right, -1 - left, 0 - still standing at the door.
    pub side: f64,
    /// Last jump: 0 none, 1 from the ground, 2 off a wall.
    pub jump: u8,
    /// How many more seconds a tap waits.
    pub waiting: f64,
    /// How many more steps walls will not slow him down.
    pub fresh: u8,
    /// Contacts: floor, ceiling, wall on the left, wall on the right.
    pub touch: [bool; 4],
    pub perch: Perch,
    /// The game has just put him on a platform.
    pub snapped: bool,
    /// Whether he is touching a trampoline.
    pub springs: bool,
    /// Gravity is flipped: the thief runs on the ceiling.
    pub upside: bool,
    /// Which walls he was leaning on a step ago.
    pub hold: Hold,
}

impl State {
    pub fn start(door: Point) -> State {
        State { at: door, speed: [0.0; 2], side: 0.0, jump: 0, waiting: 0.0, fresh: 0, touch: [false; 4], perch: Perch::Nothing, snapped: false, springs: false, upside: false, hold: Hold::default() }
    }

    /// 1 - will jump from the ground, 2 - off a wall, 0 - no way.
    pub fn can_jump(&self) -> u8 {
        let [floor, ceiling, left, right] = self.touch;
        if (if self.upside { ceiling } else { floor }) && self.jump != 1 {
            1
        } else if self.jump != 2 && (left && self.side < 0.0 || right && self.side > 0.0) {
            2
        } else {
            0
        }
    }

    /// A game step: the thief decides where to move, then the world moves him and places him against the walls.
    pub fn step(&self, walls: &Walls, tap: bool) -> State {
        let mut thief = *self;
        let push = if self.side == 0.0 {
            // the very first step: the thief is still standing, but a tap is already waiting
            (thief.side, thief.waiting) = (1.0, if tap { WAITS - TICK } else { 0.0 });
            0.0
        } else {
            thief.decide(tap)
        };
        if thief.snapped && !thief.touch[0] {
            (thief.perch, thief.jump) = (Perch::Floor, 0);
        }
        let near = walls.near(self.at[0], self.at[1]);
        thief.touch = feelers(self.at[0], self.at[1]).map(|feeler| near.iter().any(|wall| feels(&feeler, wall)));
        let snaps = !walls.platforms.is_empty() && thief.meet(walls);
        if thief.touch.iter().zip(self.touch).any(|(new, old)| *new && !old) {
            thief.jump = 0;
        }
        thief.upside |= walls.switches.iter().any(|switch| touches(self.at, *switch, SWITCH_RADIUS));
        let slower = if walls.sticky(self.at) { WEB_SLOWS } else { 1.0 };
        thief.speed[1] += (if thief.upside { -GRAVITY } else { GRAVITY }) * slower * TICK + push;
        THIEF.advance(&mut thief.at, &mut thief.speed, &mut thief.hold, solid(near).chain(walls.platforms.iter().map(|platform| platform.solid)), slower * TICK, |_, _, _| {});
        if snaps {
            thief.at[1] = (thief.at[1] / GRID).ceil() * GRID - RADIUS;
            thief.speed[1] = 0.0;
        }
        thief.snapped = snaps;
        thief
    }

    /// Feels platforms. If the thief has already risen above one of them but is still flying up, the game puts him on it.
    fn meet(&mut self, walls: &Walls) -> bool {
        let [floor, sides @ ..] = feelers(self.at[0], self.at[1]);
        let felt = |feeler: &Frame, platform: &Platform| feels(feeler, &platform.solid.frame);
        self.perch = match self.perch {
            _ if !walls.platforms.iter().any(|platform| felt(&floor, platform)) => Perch::Nothing,
            Perch::Nothing => if self.speed[1] < 0.0 { Perch::Unnoticed } else { Perch::Floor },
            same => same,
        };
        self.touch[0] |= self.perch == Perch::Floor;
        let body = |platform: &Platform| near(self.at, nearest(&platform.solid.frame, self.at[0], self.at[1]), RADIUS + SKIN);
        self.springs = walls.platforms.iter().any(|platform| platform.springy && (body(platform) || felt(&floor, platform) || sides.iter().any(|side| felt(side, platform))));
        self.speed[1] < 0.0 && !self.upside && walls.platforms.iter().any(|platform| THIEF.rests(self.at, &platform.solid).is_some())
    }

    /// Sets the velocity and returns how hard the thief pushed off.
    fn decide(&mut self, tap: bool) -> f64 {
        let down = if self.upside { -1.0 } else { 1.0 };
        self.speed[0] = self.side * if self.jump > 0 { FLY } else { RUN };
        self.fresh = self.fresh.saturating_sub(1);
        if (self.touch[2] || self.touch[3]) && self.fresh == 0 {
            self.speed[1] = self.speed[1].clamp(-SLIDE, SLIDE);
        }
        // first the earlier tap if it is still waiting, then the new one: he will not jump twice in one step
        let push = if self.waiting > 0.0 { self.leap(self.waiting) } else { 0.0 };
        if !tap {
            push * down
        } else if push == 0.0 {
            self.leap(WAITS) * down
        } else {
            self.waiting = WAITS - TICK;
            push * down
        }
    }

    /// Jumps if there is something to jump from, otherwise the tap waits this many more seconds.
    fn leap(&mut self, waits: f64) -> f64 {
        let way = self.can_jump();
        if way == 0 {
            self.waiting = (waits - TICK).max(0.0);
            return 0.0;
        }
        (self.waiting, self.fresh, self.jump, self.speed[1]) = (0.0, FRESH, way, 0.0);
        if way == 2 {
            self.side = -self.side;
            self.speed[0] = self.side * FLY;
        }
        -match way {
            1 if self.springs => SPRING_JUMP,
            1 => JUMP,
            _ => WALL_JUMP,
        }
    }
}
