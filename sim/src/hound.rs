//! Hound: a saw on a floor, ceiling or wall. It waits until the thief touches the same surface, winds up and rushes to its end on his side.
//! While he has not left the surface, it races from end to end. Numbers and order of operations are from the code of game 2.85.

use std::hash::Hasher;

use crate::body::{SINKS, Solid, impact};
use crate::physics::{Frame, Point, RADIUS as THIEF, SKIN, Strip, TICK, clear, gap, grazes};
use crate::room::Quick;
use crate::walls::Walls;

const RADIUS: f64 = 20.0844;
/// The grid the game measures the surface by.
const STEP: f64 = 64.0;
/// It winds up for this many steps.
const WINDS: i32 = 12;
const SPEED: f64 = 450.0;

pub struct Hound {
    pub object: usize,
    at: Point,
    /// Which side of it the surface is on: 0 left, 1 above, 2 right, 3 below.
    side: usize,
    /// Ends of the path: left or top, and right or bottom.
    ends: [Point; 2],
}

/// What the hound is doing now.
#[derive(Clone, Copy)]
pub struct Chase {
    at: Point,
    /// Where it was a step ago.
    was: Point,
    doing: Doing,
    /// Which walls of this side the thief touched a step ago, and how many of them count as this surface.
    felt: u32,
    on: i32,
}

#[derive(Clone, Copy)]
enum Doing {
    Rests,
    /// Which end it will go to and how many steps it has been winding up.
    Winds(usize, i32),
    /// Which end it is going to, from where and for how many steps.
    Runs(usize, Point, i32),
}

impl Hound {
    /// None if there is nowhere to go: the game turns such a hound off.
    pub fn new(walls: &Walls, object: usize, at: Point, [dx, dy]: [i32; 2]) -> Option<Hound> {
        let side = match (dx, dy) {
            (-1, _) => 0,
            (_, -1) => 1,
            (1, _) => 2,
            _ => 3,
        };
        let (dx, dy) = (f64::from(dx) * STEP, f64::from(dy) * STEP);
        let along = if dx == 0.0 { [STEP, 0.0] } else { [0.0, STEP] };
        let end = |way: f64| {
            let place = |n: i32| [at[0] + along[0] * way * f64::from(n), at[1] + along[1] * way * f64::from(n)];
            let good = |n: &i32| walls.empty(place(*n)[0], place(*n)[1]) && !walls.empty(place(*n)[0] + dx, place(*n)[1] + dy);
            place((1..).take_while(good).last().unwrap_or(0))
        };
        let ends = [end(-1.0), end(1.0)];
        (ends[0] != ends[1]).then_some(Hound { object, at, side, ends })
    }

    pub fn rest(&self) -> Chase {
        Chase { at: self.at, was: self.at, doing: Doing::Rests, felt: 0, on: 0 }
    }

    /// The axis it moves along.
    fn axis(&self) -> usize {
        self.side % 2 ^ 1
    }

    /// Whether the thief is on this surface: in the same grid strip and within a cell of the ends of the path.
    fn shares(&self, thief: Point) -> bool {
        let (along, across) = (self.axis(), 1 - self.axis());
        let cell = |value: f64| (value / STEP).floor();
        let here = cell(thief[along]);
        cell(thief[across]) == cell(self.at[across]) && cell(self.ends[0][along]) - 1.0 <= here && here <= cell(self.ends[1][along]) + 1.0
    }

    /// One step; thief - where the thief was before his step.
    pub fn step(&self, chase: &mut Chase, walls: &Walls, thief: Point) {
        let (felt, along) = (walls.felt(thief, self.side), self.axis());
        if self.shares(thief) {
            let (new, gone) = ((felt & !chase.felt).count_ones() as i32, (chase.felt & !felt).count_ones() as i32);
            chase.on += new;
            if new > 0 && matches!(chase.doing, Doing::Rests) {
                let (thief, here) = (thief[along], chase.at[along]);
                // the thief is exactly opposite: each side decides its own way
                let first = if [0, 3].contains(&self.side) { thief < here } else { thief <= here };
                self.wind(chase, usize::from(!first));
            }
            chase.on = (chase.on - gone).max(0);
        }
        (chase.felt, chase.was) = (felt, chase.at);
        match chase.doing {
            Doing::Rests => {}
            Doing::Winds(end, ticks) if ticks + 1 < WINDS => chase.doing = Doing::Winds(end, ticks + 1),
            Doing::Winds(end, _) => chase.doing = Doing::Runs(end, chase.at, 0),
            Doing::Runs(end, from, ticks) => {
                let (to, ran) = (self.ends[end], f64::from(ticks + 1) * TICK * SPEED);
                let length = gap(from, to);
                if ran < length {
                    chase.at = [0, 1].map(|n| from[n] + (to[n] - from[n]) * ran / length);
                    chase.doing = Doing::Runs(end, from, ticks + 1);
                } else {
                    (chase.at, chase.doing) = (to, Doing::Rests);
                    if chase.on > 0 {
                        self.wind(chase, 1 - end);
                    }
                }
            }
        }
    }

    fn wind(&self, chase: &mut Chase, end: usize) {
        if chase.at != self.ends[end] {
            chase.doing = Doing::Winds(end, 0);
        }
    }

    /// How far it falls short of the thief: both the circle and everything between it and the surface kill.
    pub fn clear(&self, chase: &Chase, thief: Point) -> f64 {
        (clear(thief, chase.at) - RADIUS).min(Strip::new(self.foot(chase.at), 0.0).apart(thief))
    }

    /// Whether it hits a thief who moved from from to to in one step.
    pub fn hits(&self, chase: &Chase, from: Point, to: Point) -> bool {
        let far = 4.0 * RADIUS + STEP;
        gap(chase.at, to) < far
            && (self.clear(chase, to) < 0.0
                || grazes(from, to, chase.was, RADIUS)
                || impact(&self.foot(chase.was), THIEF + SKIN - SINKS, from, to).is_some())
    }

    /// The rectangle between it and the surface.
    fn foot(&self, [x, y]: Point) -> Frame {
        let (middle, mut foot) = ([x, y][1 - self.axis()], [x - RADIUS, y - RADIUS, x + RADIUS, y + RADIUS]);
        foot[(self.side + 2) % 4] = middle;
        foot[self.side] = middle + if self.side < 2 { -STEP } else { STEP };
        foot
    }

    /// What the bird would run into.
    pub fn solids(&self, chase: &Chase) -> [Solid; 2] {
        let [x, y] = chase.at;
        [([x, y, x, y], RADIUS), (self.foot(chase.at), SKIN)].map(|(frame, skin)| Solid { frame, skin, rough: true, above: None })
    }
}

impl Chase {
    pub fn print(&self, print: &mut Quick) {
        self.at.iter().for_each(|value| print.write_u64(value.to_bits()));
        let (kind, end, ticks) = self.doing();
        print.write_i32(((kind * 2 + end as i32) * 1000 + ticks) * 8 + self.on);
    }

    /// Roughly the same, without the exact spot.
    pub fn mood(&self, print: &mut Quick) {
        let (kind, end, ticks) = self.doing();
        print.write_i32((kind * 2 + end as i32) * 1000 + ticks / 5);
        print.write_i32((self.at[0] + self.at[1]) as i32 / 32);
    }

    fn doing(&self) -> (i32, usize, i32) {
        match self.doing {
            Doing::Rests => (0, 0, 0),
            Doing::Winds(end, ticks) => (1, end, ticks),
            Doing::Runs(end, _, ticks) => (2, end, ticks),
        }
    }
}
