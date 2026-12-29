//! A room without traps: all the places the thief can jump from, and the flights between them.
//!
//! Every path consists of real `physics` steps, nothing is approximated. Traps do not affect how the thief runs, they only kill, so flights
//! are computed once per room. The exception is the spider's web: it is part of the room. A "place" is a position from which a jump fires at
//! once, a "move" is the path to the next place: without a tap (run a step, fall off an edge) or with a jump.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::Dungeon;
use crate::physics::{Frame, Point, State, overlap};
use crate::walls::Walls;

/// This many steps means "never".
pub const NEVER: i32 = 100_000_000;
/// We don't follow a move longer than this: the thief is stuck.
const LONGEST: usize = 600;

/// A fast hash for short keys: there is never outside data here.
#[derive(Default)]
pub struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 29
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|byte| self.write_u64(*byte as u64));
    }
    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    fn write_u32(&mut self, value: u32) {
        self.write_u64(value as u64);
    }
    fn write_i32(&mut self, value: i32) {
        self.write_u64(value as u64);
    }
    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }
}

pub type Map<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;
pub type Set<K> = std::collections::HashSet<K, BuildHasherDefault<Quick>>;

/// A move: path points lie in the room's shared list, end - number of the position at the end.
#[derive(Clone, Copy)]
pub struct Leap {
    from: u32,
    pub len: i32,
    pub end: u32,
    pub frame: Frame,
}

/// An approximate position: those that differ by less than one map unit count as the same.
#[derive(Clone, Copy)]
struct Spot {
    x: i32,
    y: i32,
    fall: i32,
    rest: u32,
}

impl Spot {
    fn new(state: &State) -> Spot {
        let touch = state.touch.iter().fold(0, |sum, touch| sum * 2 + *touch as u32);
        let round = |value: f64| value.round_ties_even() as i32;
        Spot {
            x: round(state.at[0]),
            y: round(state.at[1]),
            fall: round(state.speed[1] / 15.0),
            rest: state.snapped as u32 * 2048 + state.perch as u32 * 512 + state.springs as u32 * 256 + touch * 16 + state.upside as u32 * 8 + state.jump as u32 * 2 + (state.side > 0.0) as u32,
        }
    }

    fn moved(self, x: i32, y: i32, fall: i32) -> Spot {
        Spot { x: self.x + x, y: self.y + y, fall: self.fall + fall, ..self }
    }

    /// A key in which neighboring positions are merged: by place map units and by fall units of speed.
    fn key(self, place: i32, fall: i32) -> u64 {
        let part = |value: i32, size: i32| (value.div_euclid(size) + 4096) as u64 & 0xffff;
        part(self.x, place) << 48 | part(self.y, place) << 32 | part(self.fall, fall) << 16 | self.rest as u64
    }
}

pub struct Room {
    pub walls: Walls,
    states: Vec<State>,
    ids: Map<[u64; 9], u32>,
    /// Moves from each position: without a tap and with a jump.
    leaps: Vec<[Option<Leap>; 2]>,
    points: Vec<Point>,
    /// Whether the thief is touching anything at each of these points.
    grips: Vec<bool>,
    /// The first place and the move to it: from a shelf the thief falls first.
    pub first: (Option<Leap>, u32),
    /// Known places: position numbers. Move number 2n - without a tap from place n, 2n+1 - a jump.
    pub places: Vec<u32>,
    index: Map<u64, u32>,
    /// Move length and number of the place at the end.
    pub edges: Vec<(i32, u32)>,
    pub back: Vec<Vec<u32>>,
    /// Nearly identical places: when traps move, together with time there are too many of them otherwise.
    pub rough: Vec<u64>,
}

impl Room {
    pub fn new(dungeon: &Dungeon, door: Point) -> Room {
        let walls = Walls::of(dungeon);
        let start = State::start(door);
        let mut this = Room {
            walls,
            states: Vec::new(),
            ids: Map::default(),
            leaps: Vec::new(),
            points: Vec::new(),
            grips: Vec::new(),
            first: (None, 0),
            places: Vec::new(),
            index: Map::default(),
            edges: Vec::new(),
            back: Vec::new(),
            rough: Vec::new(),
        };
        let begin = this.id(start);
        this.first = if start.can_jump() > 0 {
            (None, begin)
        } else {
            let fall = this.leap(begin, false);
            (Some(fall), fall.end)
        };
        this.explore();
        this
    }

    fn explore(&mut self) {
        self.places.push(self.first.1);
        self.index.insert(self.spot(self.first.1).key(1, 1), 0);
        let mut n = 0;
        while n < self.places.len() {
            for tap in [false, true] {
                let leap = self.leap(self.places[n], tap);
                let key = self.spot(leap.end).key(1, 1);
                let end = *self.index.entry(key).or_insert(self.places.len() as u32);
                if end as usize == self.places.len() {
                    self.places.push(leap.end);
                }
                self.edges.push((leap.len, end));
            }
            n += 1;
        }
        self.back = vec![Vec::new(); self.places.len()];
        for (edge, (_, end)) in self.edges.iter().enumerate() {
            self.back[*end as usize].push(edge as u32);
        }
        self.rough = self.places.iter().map(|id| self.spot(*id).key(3, 3)).collect();
    }

    pub fn state(&self, id: u32) -> &State {
        &self.states[id as usize]
    }

    pub fn points(&self, leap: &Leap) -> &[Point] {
        &self.points[leap.from as usize..][..leap.len as usize]
    }

    pub fn grips(&self, leap: &Leap) -> &[bool] {
        &self.grips[leap.from as usize..][..leap.len as usize]
    }

    /// Number of an exact position.
    pub fn id(&mut self, state: State) -> u32 {
        let begin = state.fresh as u64 * 1024 + state.snapped as u64 * 128 + state.perch as u64 * 32 + state.springs as u64 * 16 + state.upside as u64 * 8 + state.jump as u64 * 2 + (state.side > 0.0) as u64;
        let flags = state.touch.iter().fold(begin, |sum, touch| sum * 2 + *touch as u64);
        let [x, y, vx, vy, waiting] =
            [state.at[0], state.at[1], state.speed[0], state.speed[1], state.waiting].map(|value| (value + 0.0).to_bits());
        let [a, b, c] = state.hold.bits();
        let next = self.states.len() as u32;
        let id = *self.ids.entry([x, y, vx, vy, waiting, flags, a, b, c]).or_insert(next);
        if id == next {
            self.states.push(state);
            self.leaps.push([None; 2]);
        }
        id
    }

    /// The move from this position to the next place.
    pub fn leap(&mut self, id: u32, tap: bool) -> Leap {
        if let Some(leap) = self.leaps[id as usize][tap as usize] {
            return leap;
        }
        let from = self.points.len();
        let mut state = self.states[id as usize].step(&self.walls, tap);
        let ([a, b], [c, d]) = (self.states[id as usize].at, state.at);
        let mut frame = [a.min(c), b.min(d), a.max(c), b.max(d)];
        self.points.push(state.at);
        self.grips.push(state.touch.contains(&true));
        while state.can_jump() == 0 && self.points.len() - from < LONGEST {
            state = state.step(&self.walls, false);
            let [x, y] = state.at;
            frame = [frame[0].min(x), frame[1].min(y), frame[2].max(x), frame[3].max(y)];
            self.points.push(state.at);
            self.grips.push(state.touch.contains(&true));
        }
        let leap = Leap { from: from as u32, len: (self.points.len() - from) as i32, end: self.id(state), frame };
        self.leaps[id as usize][tap as usize] = Some(leap);
        leap
    }

    /// A move between known places by its number.
    pub fn known(&self, edge: usize) -> Option<Leap> {
        self.leaps[self.places[edge / 2] as usize][edge % 2]
    }

    fn spot(&self, id: u32) -> Spot {
        Spot::new(&self.states[id as usize])
    }

    pub fn key(&self, id: u32, place: i32, fall: i32) -> u64 {
        self.spot(id).key(place, fall)
    }

    /// Number of the place, if this position resembles a known one.
    pub fn place(&self, id: u32) -> Option<u32> {
        self.index.get(&self.spot(id).key(1, 1)).copied()
    }

    /// The same, and if there is none, then the closest one with the same contacts and direction.
    pub fn nearest(&self, id: u32) -> Option<u32> {
        let spot = self.spot(id);
        self.place(id).or_else(|| {
            (1..5).find_map(|reach| {
                let around = (-reach..=reach).flat_map(|x| (-reach..=reach).flat_map(move |y| [0, -1, 1].map(|fall| (x, y, fall))));
                around.into_iter().find_map(|(x, y, fall)| self.index.get(&spot.moved(x, y, fall).key(1, 1)).copied())
            })
        })
    }

    /// Neighboring places: at a border fractions of a unit matter.
    pub fn neighbours(&self, id: u32) -> impl Iterator<Item = u32> {
        let spot = self.spot(id);
        [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().filter_map(move |(x, y)| self.index.get(&spot.moved(x, y, 0).key(1, 1)).copied())
    }

    /// Which moves between known places lead to where hit is true, and at which of their steps first. Farther than reach from at along either
    /// axis there must be none. hit learns where the thief came from and where he went.
    pub fn touching(&self, at: Point, reach: f64, hit: impl Fn(Point, Point) -> bool) -> Vec<(u32, i32)> {
        let circle = [at[0] - reach, at[1] - reach, at[0] + reach, at[1] + reach];
        let mut found = Vec::new();
        for (n, id) in self.places.iter().enumerate() {
            for (tap, leap) in self.leaps[*id as usize].iter().flatten().enumerate() {
                let mut from = self.state(*id).at;
                if overlap(&circle, &leap.frame)
                    && let Some(k) = self.points(leap).iter().position(|point| hit(std::mem::replace(&mut from, *point), *point))
                {
                    found.push(((2 * n + tap) as u32, k as i32));
                }
            }
        }
        found
    }
}
