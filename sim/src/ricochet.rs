//! Ricochet: a ball flies at constant speed and bounces off walls always at 45 degrees. On every fourth hit the game turns it back, and it
//! remembers the place of each of the eight hits and on the next cycle puts the ball exactly there, so it flies along one and the same path.
//! Numbers and order of operations are from the code of game 2.85.

use crate::body::{Body, Hold, Middle, solid};
use crate::physics::{Point, TICK, aim, direction, near};
use crate::walls::Walls;

const SPEED: f64 = 250.0;
const BODY: Body = Body { half: 0.0, round: 15.0, springy: true };
pub const RADIUS: f64 = BODY.round;
/// Hits closer than this to the previous one are the same hit that landed in a corner.
const SAME: f64 = 32.0;

struct Ball {
    at: Point,
    speed: Point,
    hold: Hold,
    /// Walls it is touching, and the last one it hit.
    touching: Vec<Middle>,
    last: Option<Middle>,
    /// Which hit it was by count, and where the ball was right after each.
    count: usize,
    places: [Option<Point>; 8],
}

/// Where the ball is at each step.
pub fn ricochet(walls: &Walls, at: Point, degrees: f64) -> impl Iterator<Item = Point> {
    let speed = direction(degrees.to_radians()).map(|value| -value * SPEED);
    let mut ball = Ball { at, speed, hold: Hold::default(), touching: Vec::new(), last: None, count: 0, places: [None; 8] };
    std::iter::repeat_with(move || {
        ball.step(walls);
        ball.at
    })
}

impl Ball {
    fn step(&mut self, walls: &Walls) {
        let Ball { at, speed, hold, touching, last, count, places } = self;
        let (mut hit, mut counted) = (false, false);
        let meets = |walls: &mut dyn Iterator<Item = Middle>, at: Point, speed: &mut Point| {
            let now: Vec<Middle> = walls.collect();
            for wall in &now {
                hit |= !touching.contains(wall);
                if *last == Some(*wall) {
                    continue;
                }
                *last = Some(*wall);
                if !counted && !places[*count % 8].is_some_and(|place| near(place, at, SAME)) {
                    (*count, counted) = (*count + 1, true);
                }
                if *count % 4 == 0 && *count > 0 {
                    *speed = speed.map(|value| -value);
                    *count %= 8;
                }
            }
            *touching = now;
        };
        BODY.advance(at, speed, hold, solid(walls.firm(at[0], at[1])), TICK, meets);
        if hit {
            let degrees = aim(speed.map(|value| -value)).to_degrees() as i32;
            let turned = (degrees + 180) / 90 * 90 - 135;
            *speed = direction(f64::from(turned).to_radians()).map(|value| -value * SPEED);
            *at = *places[*count].get_or_insert(*at);
        }
    }
}
