//! Hopblob: stands on the floor, hops forward once a second, slides down a wall and bounces off the other way. It does not look at the thief,
//! so its whole path is known in advance. Numbers and order of operations are from the code of game 2.85.

use crate::body::{Body, Hold, solid};
use crate::physics::{FLY, Frame, GRAVITY, JUMP, Point, RADIUS, SKIN, SLIDE, Strip, TICK, WALL_JUMP, feels, gap, nearest, sides_of};
use crate::walls::Walls;

/// Half a side: the hopblob is square.
const HALF: f64 = 26.675 / 2.0;
const BODY: Body = Body { half: HALF, round: SKIN, springy: false };
/// It feels walls with segments, like the thief: how far they are beyond its edge and how much shorter at each end.
const SENSOR: f64 = 0.5;
/// It reaches no farther than this from its center.
pub const REACH: f64 = HALF + SENSOR + SKIN;
/// Seconds between hops and the longest wait on a wall.
const EVERY: f64 = 1.0;
const ON_WALL: f64 = 0.2;
/// For this many seconds after a hop a wall does not slow it down.
const FRESH: f64 = 0.3;

struct Hop {
    at: Point,
    speed: Point,
    /// A push that takes effect on the next step.
    push: f64,
    /// 1 - right, -1 - left.
    side: f64,
    /// Last hop: 0 standing or sliding, 1 from the ground, 2 off a wall.
    jump: u8,
    clock: f64,
    fresh: f64,
    /// Contacts: floor, ceiling, wall on the left, wall on the right.
    touch: [bool; 4],
    hold: Hold,
}

/// Where the center of the hopblob is at each step.
pub fn hops(walls: &Walls, at: Point, right: bool) -> impl Iterator<Item = Point> {
    let side = if right { 1.0 } else { -1.0 };
    let mut hop = Hop { at, speed: [0.0; 2], push: 0.0, side, jump: 0, clock: EVERY, fresh: 0.0, touch: [false; 4], hold: Hold::default() };
    std::iter::repeat_with(move || {
        hop.step(walls);
        hop.at
    })
}

pub fn body([x, y]: Point) -> Frame {
    [x - HALF, y - HALF, x + HALF, y + HALF]
}

/// How far it falls short of the thief. The segments it feels walls with kill too, but only the thief's circle.
pub fn apart(at: Point, thief: Point) -> f64 {
    let sides = sides_of(at, HALF + SENSOR, HALF - SENSOR).map(|side| gap(thief, nearest(&side, thief[0], thief[1])) - RADIUS - SKIN);
    sides.into_iter().fold(Strip::new(body(at), 0.0).apart(thief), f64::min)
}

impl Hop {
    fn step(&mut self, walls: &Walls) {
        let near = walls.near(self.at[0], self.at[1]);
        let now = sides_of(self.at, HALF + SENSOR, HALF - SENSOR).map(|feeler| near.iter().any(|wall| feels(&feeler, wall)));
        if now.iter().zip(self.touch).any(|(new, old)| *new && !old) {
            self.jump = 0;
        }
        self.touch = now;
        self.speed[1] += GRAVITY * TICK + std::mem::take(&mut self.push);
        BODY.advance(&mut self.at, &mut self.speed, &mut self.hold, solid(near), TICK, |_, _, _| {});
        self.fresh = (self.fresh - TICK).max(0.0);
        self.run();
        let [floor, ceiling, left, right] = now;
        self.clock -= TICK;
        if self.clock <= 0.0 {
            self.clock += EVERY;
            let push = if floor && self.jump != 1 {
                self.jump = 1;
                Some(JUMP)
            } else if self.jump != 2 && (left && self.side < 0.0 || right && self.side > 0.0) {
                (self.jump, self.side) = (2, -self.side);
                Some(WALL_JUMP)
            } else {
                None
            };
            if let Some(push) = push {
                (self.push, self.speed[1], self.fresh) = (-push, 0.0, FRESH);
                self.run();
            }
        }
        if (left || right) && !floor && !ceiling {
            self.clock = self.clock.min(ON_WALL);
        }
    }

    fn run(&mut self) {
        self.speed[0] = if self.jump == 0 { 0.0 } else { self.side * FLY };
        if self.fresh == 0.0 && (self.touch[2] || self.touch[3]) {
            self.speed[1] = self.speed[1].clamp(-SLIDE, SLIDE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Steps from the game code: the first hop after a second, on a level floor a hop is 42 steps and 140 units long.
    #[test]
    fn hops_along_the_floor_and_climbs_between_walls() {
        let floor = Walls::new(&["......."; 4].map(String::from));
        let way: Vec<Point> = hops(&floor, [64.0, 480.0], true).take(200).collect();
        let x = |tick: usize| way[tick - 1][0];
        assert!((x(59) - 64.0).abs() < 0.01 && (x(119) - 204.3).abs() < 0.1 && (x(179) - 344.6).abs() < 0.1, "{} {} {}", x(59), x(119), x(179));
        let well = Walls::new(&["###.###"; 4].map(String::from));
        let way: Vec<Point> = hops(&well, [448.0, 480.0], true).take(400).collect();
        assert!((way[71][0] - way[87][0]).abs() < 40.0 && way.iter().any(|[_, y]| *y < 113.0), "between walls it climbs up");
    }
}
