//! Trap movement. At the start of each attempt they take their initial positions and from then on move without randomness.
//! Most do not depend on the thief, their paths are computed in advance. The bird, homing cannon, spider, warder and Bloodhound follow the
//! thief, their movement is computed along with the run.
//! Numbers and formulas are from the game code, each trap has been checked against it (`docs/physics.md`).

use std::f64::consts::{FRAC_PI_2, PI};
use std::hash::Hasher;
use std::rc::Rc;

use crate::hop::{self, REACH as HOPBLOB_REACH, hops};
use crate::hound::{Chase, Hound};
use crate::body::{Body, Hold, SINKS, Solid, impact, solid};
use crate::physics::{BODY, CELL, Frame, Point, RADIUS, SKIN, Strip, TICK, aim, clear, direction, gap, grazes, overlap, touches};
use crate::ricochet::{RADIUS as BALL_RADIUS, ricochet};
use crate::room::Quick;
use crate::walls::Walls;
use crate::{AIMING_GUN, BIRD, BLUE_GUARD, Dungeon, ELECTRO, FLAME, GUN, HOPBLOB, HOUND, RED_GUARD, RICOCHET, ROASTER, SAW, SPIDER, WARDER, ahead};

pub const SAW_RADIUS: f64 = 35.211 * 0.4;
const GUARD_SPEED: f64 = 200.0;
/// The blue guard circles: radians per second.
const GUARD_TURN: f64 = 2.34;
/// The cannon is preloaded: the first shot comes almost at once, then one every SHOT_EVERY seconds.
const SHOT_FIRST: f64 = 1.53;
const SHOT_EVERY: f64 = 1.7;
const SHOT_FLIGHT: f64 = 200.0 * TICK;
/// The bullet appears in front of the cannon.
const SHOT_START: f64 = 64.0 * 0.7;
pub const SHOT_RADIUS: f64 = 10.67 * 0.3;
const BIRD_PUSH: f64 = 1000.0 * TICK;
const BIRD_SPEED: f64 = 180.0;
const BIRD_BODY: Body = Body::ball(21.34 / 4.0);
/// Warder: moves evenly, shoots more often than a cannon, and the bullet appears at the nearest grid node.
const WARDER_SPEED: f64 = 64.0;
const WARDER_EVERY: f64 = 1.0;
const WARDER_GRID: f64 = 32.0;
/// Lil' Scorcher: how often it breathes, how many seconds the fire grows and how much longer it lasts, from where to where it reaches,
/// thickness.
const FLAME_EVERY: f64 = 3.1;
const FLAME_GROWS: f64 = 1.4;
const FLAME_LASTS: f64 = 1.6;
const FLAME_FROM: f64 = 20.0;
const FLAME_REACH: f64 = 224.0;
const FLAME_WIDE: f64 = 26.0;
/// Electro Cannon: how often it fires, how many seconds the beam burns, where it starts, how far it goes into the wall, thickness. While
/// the beam burns, a circle around the cannon itself kills too.
const BEAM_EVERY: f64 = 1.7;
const BEAM_LASTS: f64 = 0.2;
const BEAM_FROM: f64 = 50.0;
const BEAM_INTO_WALL: f64 = 20.0;
const BEAM_WIDE: f64 = 6.0;
const BEAM_ROUND: f64 = 25.0;
/// What part of half the shorter side is cut off at the corners of the fire and the beam.
const CORNERS: f64 = 0.99;
/// Roaster: for this many steps in a row one may be touching something.
const ROASTED: i32 = 108;
/// Spider: at which consecutive step in the web the paw lunges and at which the thief is done for. The paw lies in the middle of the web.
const PAW_LEAPS: i32 = 341;
const PAW_CATCHES: i32 = 348;
const PAW_RADIUS: f64 = 21.34 / 4.0;

/// We don't consider a run longer than 30 seconds.
pub const LIMIT: i32 = 1800;
/// Trap paths are computed this many steps ahead.
const HORIZON: usize = LIMIT as usize + 700;
const AWAY: Point = [-9999.0, -9999.0];
const NOWHERE: Frame = [-9999.0; 4];

/// The game clock runs with f32 precision: it decides at which step a cannon fires and a guard turns.
fn single(value: f64) -> f64 {
    value as f32 as f64
}

/// A trap whose path is known in advance.
pub struct Track {
    /// Index of the object in the dungeon.
    pub object: usize,
    way: Way,
    firm: Firm,
    /// Where it can be, with room for the thief's body.
    pub frame: Frame,
}

/// Where the trap is at each step, and while it does not exist - far off the map.
enum Way {
    /// A circle of this radius.
    Ball(f64, Vec<Point>),
    /// A rectangle with this part of half the shorter side cut off.
    Strip(f64, Vec<Frame>),
    Hopblob(Vec<Point>),
}

/// The thief cannot slip through a solid trap, even if by the end of the step he is next to it again.
#[derive(Clone, Copy, PartialEq)]
enum Firm {
    /// Bullet: only where it and the thief ended up after the step matters.
    No,
    /// While the thief moves, it stands where it was a step ago.
    Stands,
    /// Moves along with him.
    Flies,
}

impl Track {
    fn ball(object: usize, radius: f64, firm: Firm, way: Vec<Point>) -> Track {
        let frame = frame(way.iter().filter(|point| **point != AWAY), BODY + radius);
        Track { object, way: Way::Ball(radius, way), firm, frame }
    }

    fn strip(object: usize, corners: f64, firm: Firm, way: Vec<Frame>) -> Track {
        let ends: Vec<Point> = way.iter().filter(|strip| **strip != NOWHERE).flat_map(|[left, top, right, bottom]| [[*left, *top], [*right, *bottom]]).collect();
        Track { object, way: Way::Strip(corners, way), firm, frame: frame(ends.iter(), BODY + SKIN) }
    }

    /// Whether it hits a thief who moved from from to to at this step.
    pub fn hits(&self, from: Point, to: Point, tick: i32) -> bool {
        let tick = tick as usize;
        let before = if self.firm == Firm::No { None } else { tick.checked_sub(1) };
        match &self.way {
            Way::Ball(radius, way) => {
                let (was, now) = (before.map(|tick| way[tick]), way[tick]);
                touches(to, now, *radius) || was.is_some_and(|was| grazes(from, self.passed(to, was, now), was, *radius))
            }
            Way::Strip(corners, way) => {
                let close = |thief: Point, frame: &Frame| overlap(&around(thief, BODY + SKIN), frame);
                let (was, now) = (before.map(|tick| way[tick]), way[tick]);
                let grazed = |was: Frame| {
                    let (to, strip) = (self.passed(to, [was[0], was[1]], [now[0], now[1]]), strip(&was, *corners));
                    impact(&strip.core, RADIUS + SKIN + strip.round - SINKS, from, to).is_some()
                };
                close(to, &now) && strip(&now, *corners).apart(to) < 0.0 || was.is_some_and(|was| close(to, &was) && grazed(was))
            }
            Way::Hopblob(way) => {
                let (was, now) = (way[tick.saturating_sub(1)], way[tick]);
                overlap(&around(to, BODY + HOPBLOB_REACH), &dot(now))
                    && (hop::apart(now, to) < 0.0 || impact(&hop::body(was), RADIUS + SKIN - SINKS, from, self.passed(to, was, now)).is_some())
            }
        }
    }

    /// Where the thief ended up, taking the trap as standing still.
    fn passed(&self, to: Point, was: Point, now: Point) -> Point {
        if self.firm == Firm::Flies { [to[0] - now[0] + was[0], to[1] - now[1] + was[1]] } else { to }
    }

    /// How far it falls short of the thief.
    fn clear(&self, thief: Point, tick: i32) -> f64 {
        match &self.way {
            Way::Ball(radius, way) => clear(thief, way[tick as usize]) - radius,
            Way::Strip(corners, way) => strip(&way[tick as usize], *corners).apart(thief),
            Way::Hopblob(way) => hop::apart(way[tick as usize], thief),
        }
    }

    /// At which of these points, by count, starting from step tick, it will kill the thief. from - where he was before the first of them.
    pub fn meets(&self, mut from: Point, points: &[Point], tick: i32) -> Option<usize> {
        points.iter().zip(tick..).position(|(point, tick)| self.hits(std::mem::replace(&mut from, *point), *point, tick.max(0)))
    }

    /// What the bird would run into. Bullets do not hinder it, the ricochet flies through it.
    fn solid(&self, tick: usize) -> Option<Solid> {
        match &self.way {
            Way::Ball(SAW_RADIUS, way) => Some(saw(way[tick])),
            Way::Strip(corners, way) if self.firm != Firm::No => {
                let strip = strip(&way[tick], *corners);
                Some(Solid { frame: strip.core, skin: strip.round + SKIN, rough: true, above: None })
            }
            Way::Hopblob(way) => Some(Solid { frame: hop::body(way[tick]), skin: SKIN, rough: true, above: None }),
            _ => None,
        }
    }
}

fn strip(frame: &Frame, corners: f64) -> Strip {
    Strip::new(*frame, corners * (frame[2] - frame[0]).min(frame[3] - frame[1]) / 2.0)
}

fn around([x, y]: Point, reach: f64) -> Frame {
    [x - reach, y - reach, x + reach, y + reach]
}

/// A saw or a guard as an obstacle for the bird.
fn saw(at: Point) -> Solid {
    Solid { frame: dot(at), skin: SAW_RADIUS, rough: true, above: None }
}

fn dot([x, y]: Point) -> Frame {
    [x, y, x, y]
}

/// Edges of the path with a margin.
fn frame<'a>(way: impl Iterator<Item = &'a Point>, spare: f64) -> Frame {
    let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for [x, y] in way {
        out = [out[0].min(x - spare), out[1].min(y - spare), out[2].max(x + spare), out[3].max(y + spare)];
    }
    out
}

/// A homing cannon bullet: the shot step and the path to the wall.
pub struct Shot {
    pub object: usize,
    pub start: i32,
    pub way: Vec<Point>,
    pub frame: Frame,
}

#[derive(Clone)]
pub struct Bird {
    pub at: Point,
    speed: Point,
    /// Where it was a step ago.
    was: Point,
    hold: Hold,
}

/// Traps that follow the thief.
#[derive(Clone, Default)]
pub struct Hunters {
    pub birds: Vec<Bird>,
    /// Homing cannon bullets.
    pub shots: Vec<Rc<Shot>>,
    /// Hounds.
    chases: Vec<Chase>,
    /// For how many steps in a row the thief has been touching something: that is how long the roaster has been heating him.
    heat: i32,
    /// For how many steps in a row he has been in the web.
    stuck: i32,
}

impl Hunters {
    /// The lead thief of the gang died: the roaster and the spider start over on the next one.
    pub fn forget(&mut self) {
        (self.heat, self.stuck) = (0, 0);
    }

    /// Fingerprint: identical hunters have the same one.
    pub fn print(&self) -> u64 {
        let mut print = Quick::default();
        for value in self.birds.iter().flat_map(|bird| bird.at.iter().chain(&bird.speed)) {
            print.write_u64(value.to_bits());
        }
        for shot in &self.shots {
            print.write_i32(shot.start);
            print.write_u64(shot.way.first().map_or(0, |at| at[0].to_bits() ^ at[1].to_bits().rotate_left(1)));
        }
        self.chases.iter().for_each(|chase| chase.print(&mut print));
        print.write_i32(self.heat * 1000 + self.stuck);
        print.finish()
    }

    /// The same roughly: how heated and stuck the thief is and what the hounds are doing. With birds and bullets steps are told apart instead.
    pub fn mood(&self) -> u64 {
        let mut print = Quick::default();
        self.chases.iter().for_each(|chase| chase.mood(&mut print));
        print.write_i32(self.heat / 12 * 1000 + self.stuck / 24);
        print.finish()
    }
}

/// A trap that stands still.
pub struct Still {
    pub object: usize,
    pub at: Point,
    pub radius: f64,
}

impl Still {
    /// Whether it hits a thief who moved from from to to in one step.
    pub fn hits(&self, from: Point, to: Point) -> bool {
        touches(to, self.at, self.radius) || grazes(from, to, self.at, self.radius)
    }
}

pub struct Traps {
    /// Saws and spiders.
    pub still: Vec<Still>,
    pub tracks: Vec<Track>,
    birds: Vec<(usize, Point)>,
    guns: Vec<(usize, Point)>,
    /// Steps at which the cannons fire.
    pub shot_ticks: Vec<i32>,
    hounds: Vec<Hound>,
    /// Indices of the spider and the roaster. A second one of a kind changes nothing: each watches only the thief.
    spider: Option<(usize, Point)>,
    roaster: Option<usize>,
}

impl Traps {
    pub fn new(walls: &Walls, dungeon: &Dungeon) -> Traps {
        let all = |kind| {
            let found = dungeon.objects.iter().enumerate().filter(move |(_, thing)| thing[0] == kind);
            found.map(|(n, thing)| (n, [thing[1] as f64, thing[2] as f64], thing))
        };
        // the game disables whatever stands in a wall, except the warder and the roaster
        let working = |kind| all(kind).filter(|(_, at, _)| walls.empty(at[0], at[1]));
        let shot_ticks = ticks(SHOT_FIRST, SHOT_EVERY);
        let mut tracks = Vec::new();
        for (n, at, thing) in all(RED_GUARD) {
            tracks.push(Track::ball(n, SAW_RADIUS, Firm::Stands, guard_walk(at, offset(thing, 3))));
        }
        for (n, at, thing) in all(BLUE_GUARD) {
            tracks.push(Track::ball(n, SAW_RADIUS, Firm::Stands, guard_circle(at, offset(thing, 3))));
        }
        for (n, at, thing) in working(GUN) {
            let angle = degrees(thing).to_radians();
            let flight = flight(walls, muzzle(at, angle), angle);
            tracks.extend(lanes(shot_ticks.iter().map(|tick| (*tick, flight.clone()))).into_iter().map(|way| Track::ball(n, SHOT_RADIUS, Firm::No, way)));
        }
        for (n, at, thing) in all(WARDER) {
            let (walk, angle) = (warder_walk(at, offset(thing, 4)), degrees(thing).to_radians());
            let shots = ticks(SHOT_FIRST, WARDER_EVERY).into_iter().map(|tick| {
                let start = muzzle(walk[tick as usize], angle).map(|value| (value / WARDER_GRID + 0.5).floor() * WARDER_GRID);
                (tick, flight(walls, start, angle))
            });
            tracks.extend(lanes(shots).into_iter().map(|way| Track::ball(n, SHOT_RADIUS, Firm::No, way)));
        }
        for (n, at, thing) in working(RICOCHET) {
            tracks.push(Track::ball(n, BALL_RADIUS, Firm::Flies, ricochet(walls, at, degrees(thing)).take(HORIZON).collect()));
        }
        for (n, at, thing) in working(FLAME) {
            let Some(way) = ahead(thing[3]) else { continue };
            let full = distance(walls, at, way).min(FLAME_REACH) - FLAME_FROM;
            let flame = |clock: f64| ray(at, way, FLAME_FROM, FLAME_FROM + full * (clock / FLAME_GROWS).min(1.0), FLAME_WIDE);
            tracks.push(Track::strip(n, CORNERS, Firm::Stands, blasts(FLAME_EVERY, FLAME_LASTS).map(|clock| clock.map_or(NOWHERE, flame)).collect()));
        }
        for (n, at, thing) in working(ELECTRO) {
            let Some(way) = ahead(thing[3]) else { continue };
            let beam = ray(at, way, BEAM_FROM, distance(walls, at, way) + BEAM_INTO_WALL, BEAM_WIDE);
            tracks.push(Track::strip(n, CORNERS, Firm::Stands, blasts(BEAM_EVERY, BEAM_LASTS).map(|clock| clock.map_or(NOWHERE, |_| beam)).collect()));
            let glow = around(at, BEAM_ROUND);
            tracks.push(Track::strip(n, CORNERS, Firm::No, blasts(BEAM_EVERY, BEAM_LASTS).map(|clock| clock.map_or(NOWHERE, |_| glow)).collect()));
        }
        for (n, at, thing) in working(HOPBLOB) {
            let way: Vec<Point> = hops(walls, at, thing[3] >= 0).take(HORIZON).collect();
            let frame = frame(way.iter(), BODY + HOPBLOB_REACH);
            tracks.push(Track { object: n, way: Way::Hopblob(way), firm: Firm::Flies, frame });
        }
        let still = |kind, radius| all(kind).map(move |(object, at, _)| Still { object, at, radius });
        Traps {
            still: still(SAW, SAW_RADIUS).chain(still(SPIDER, PAW_RADIUS)).collect(),
            tracks,
            birds: all(BIRD).map(|(n, at, _)| (n, at)).collect(),
            guns: working(AIMING_GUN).map(|(n, at, _)| (n, at)).collect(),
            shot_ticks,
            hounds: working(HOUND).filter_map(|(n, at, thing)| Hound::new(walls, n, at, ahead(thing[3])?)).collect(),
            spider: all(SPIDER).next().map(|(n, at, _)| (n, at)),
            roaster: all(ROASTER).next().map(|(n, ..)| n),
        }
    }

    /// Whether there are traps that do not stand still.
    pub fn moving(&self) -> bool {
        !self.tracks.is_empty() || self.hunting()
    }

    pub fn hunting(&self) -> bool {
        !self.guns.is_empty() || self.following()
    }

    /// Whether there are traps for which every step of the thief matters.
    pub fn following(&self) -> bool {
        !self.birds.is_empty() || !self.hounds.is_empty() || self.spider.is_some() || self.roaster.is_some()
    }

    /// Hunters at the start of an attempt.
    pub fn hunters(&self) -> Hunters {
        Hunters {
            birds: self.birds.iter().map(|(_, at)| Bird { at: *at, speed: [0.0; 2], was: *at, hold: Hold::default() }).collect(),
            chases: self.hounds.iter().map(Hound::rest).collect(),
            ..Hunters::default()
        }
    }

    /// The thief's step from from to to: what the hunters other than cannons do. grip - whether he is touching anything. true - the thief died.
    pub fn follow(&self, walls: &Walls, hunters: &mut Hunters, from: Point, to: Point, grip: bool, tick: i32) -> bool {
        // the bird notices the thief only after the first step
        if tick > 0 {
            self.fly(walls, hunters, from, tick);
        }
        for (hound, chase) in self.hounds.iter().zip(&mut hunters.chases) {
            hound.step(chase, walls, from);
        }
        if self.roaster.is_some() {
            hunters.heat = if grip { hunters.heat + 1 } else { 0 };
        }
        if self.spider.is_some() {
            hunters.stuck = if walls.sticky(from) { hunters.stuck + 1 } else { 0 };
        }
        hunters.heat >= ROASTED || hunters.stuck >= PAW_LEAPS && self.paw(hunters, to) < 0.0 || self.bitten(hunters, from, to)
    }

    /// Whether a bird or a hound hit the thief.
    pub fn bitten(&self, hunters: &Hunters, from: Point, to: Point) -> bool {
        let pecks = |Bird { at, was, .. }: &Bird| {
            let passed = [to[0] - at[0] + was[0], to[1] - at[1] + was[1]];
            touches(to, *at, BIRD_BODY.round) || grazes(from, passed, *was, BIRD_BODY.round)
        };
        hunters.birds.iter().any(pecks) || self.hounds.iter().zip(&hunters.chases).any(|(hound, chase)| hound.hits(chase, from, to))
    }

    /// How far the spider's paw falls short of the thief: at the very end it flies to him wherever he is.
    fn paw(&self, hunters: &Hunters, thief: Point) -> f64 {
        let Some((_, at)) = self.spider else { return f64::MAX };
        if hunters.stuck >= PAW_CATCHES {
            return -PAW_RADIUS;
        }
        let near = (1.0 - (1.0 - f64::from(hunters.stuck) * TICK / 5.8) / 0.02).max(0.0);
        clear(thief, [0, 1].map(|n| at[n] + (thief[n] - at[n]) * near)) - PAW_RADIUS
    }

    /// Birds move toward where the thief was before his step. Walls, platforms, saws, guards, fire, beam, hound and hopblob are solid for them.
    fn fly(&self, walls: &Walls, hunters: &mut Hunters, target: Point, tick: i32) {
        let Hunters { birds, chases, .. } = hunters;
        for Bird { at, speed: [vx, vy], was, hold } in birds {
            let (dx, dy, fast) = (target[0] - at[0], target[1] - at[1], vx.hypot(*vy));
            let far = Some(dx.hypot(dy)).filter(|far| *far > 0.0).unwrap_or(1.0);
            let slower = if fast > BIRD_SPEED { BIRD_SPEED / fast } else { 1.0 };
            let mut speed = [*vx * slower + BIRD_PUSH * dx / far, *vy * slower + BIRD_PUSH * dy / far];
            *was = *at;
            let saws = self.still.iter().filter(|still| still.radius == SAW_RADIUS).map(|still| saw(still.at));
            let tracks = self.tracks.iter().filter_map(|track| track.solid(tick as usize - 1));
            let hounds = self.hounds.iter().zip(chases.iter()).flat_map(|(hound, chase)| hound.solids(chase));
            let window = around(*at, 2.0 * SAW_RADIUS);
            let around: Vec<Solid> = saws.chain(tracks).chain(hounds).filter(|solid| overlap(&window, &solid.frame)).collect();
            let near = solid(walls.firm(at[0], at[1]));
            BIRD_BODY.advance(at, &mut speed, hold, near.chain(around.iter().copied()), TICK, |_, _, _| {});
            [*vx, *vy] = speed;
        }
    }

    /// Shots of homing cannons at the thief who is now at this point.
    pub fn shoot(&self, walls: &Walls, target: Point, tick: i32, shots: &mut Vec<Rc<Shot>>) {
        for (object, at) in &self.guns {
            let angle = aim([at[0] - target[0], at[1] - target[1]]);
            let way = flight(walls, muzzle(*at, angle), angle);
            let frame = frame(way.iter(), BODY + SHOT_RADIUS);
            shots.push(Rc::new(Shot { object: *object, start: tick, way, frame }));
        }
    }

    /// Which trap hit the thief: index of the object closest to him.
    pub fn killer(&self, thief: Point, tick: i32, hunters: &Hunters) -> usize {
        if let Some(roaster) = self.roaster.filter(|_| hunters.heat >= ROASTED) {
            return roaster;
        }
        let still = self.still.iter().map(|still| (clear(thief, still.at) - still.radius, still.object));
        let tracks = self.tracks.iter().map(|track| (track.clear(thief, tick), track.object));
        let paw = self.spider.map(|(n, _)| (self.paw(hunters, thief), n));
        let hounds = self.hounds.iter().zip(&hunters.chases).map(|(hound, chase)| (hound.clear(chase, thief), hound.object));
        let birds = self.birds.iter().zip(&hunters.birds).map(|((n, _), bird)| (clear(thief, bird.at) - BIRD_BODY.round, *n));
        let shots = hunters.shots.iter().filter_map(|shot| {
            let at = shot.way.get(usize::try_from(tick - shot.start).ok()?)?;
            Some((clear(thief, *at) - SHOT_RADIUS, shot.object))
        });
        still.chain(tracks).chain(paw).chain(hounds).chain(birds).chain(shots).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0, |found| found.1)
    }
}

/// The offset written starting at this place.
fn offset(thing: &[i32], from: usize) -> Point {
    [from, from + 1].map(|n| thing.get(n).copied().unwrap_or(0) as f64)
}

fn degrees(thing: &[i32]) -> f64 {
    thing.get(3).copied().unwrap_or(0) as f64
}

/// At which steps a clock fires that shows first at the start of the attempt and resets every every seconds.
fn ticks(first: f64, every: f64) -> Vec<i32> {
    let (mut clock, step, every) = (single(first), single(TICK), single(every));
    let mut ticks = Vec::new();
    for tick in 0..HORIZON as i32 {
        clock = single(clock + step);
        if clock >= every {
            clock = 0.0;
            ticks.push(tick);
        }
    }
    ticks
}

/// Every every seconds - a burst lasting lasts seconds: how many seconds it has been burning at each step. The first starts at once.
fn blasts(every: f64, lasts: f64) -> impl Iterator<Item = Option<f64>> {
    let (mut clock, step, every, lasts) = (0.0, single(TICK), single(every), single(lasts));
    (0..HORIZON).map(move |_| {
        // at the shot step itself there is no fire yet, and it goes out one step after its time
        let now = (0.0 < clock && clock < lasts + step).then_some(clock);
        clock = single(clock + step);
        if clock >= every {
            clock = 0.0;
        }
        now
    })
}

/// Sorts bullets into paths so that each holds one: several fly at once.
fn lanes(shots: impl Iterator<Item = (i32, Vec<Point>)>) -> Vec<Vec<Point>> {
    let mut lanes: Vec<(usize, Vec<Point>)> = Vec::new();
    for (tick, flight) in shots {
        let from = tick as usize;
        let free = lanes.iter().position(|(until, _)| *until <= from).unwrap_or_else(|| {
            lanes.push((0, vec![AWAY; HORIZON]));
            lanes.len() - 1
        });
        let (until, way) = &mut lanes[free];
        *until = from + flight.len();
        way[from..].iter_mut().zip(&flight).for_each(|(here, point)| *here = *point);
    }
    lanes.into_iter().map(|(_, way)| way).collect()
}

/// The distance from the trap to the wall in this direction.
fn distance(walls: &Walls, at: Point, [dx, dy]: [i32; 2]) -> f64 {
    let ([x, y], [dx, dy]) = (at, [dx, dy].map(f64::from));
    let cells = (0..).take_while(|n| walls.empty(x + dx * CELL * f64::from(*n), y + dy * CELL * f64::from(*n))).count() as f64;
    let ahead = if dx + dy > 0.0 { CELL - (x * dx + y * dy).rem_euclid(CELL) } else { (-x * dx - y * dy).rem_euclid(CELL) };
    ahead + (cells - 1.0) * CELL
}

/// A band along a direction: from from to to away from the trap.
fn ray([x, y]: Point, way: [i32; 2], from: f64, to: f64, wide: f64) -> Frame {
    let [dx, dy] = way.map(f64::from);
    let (sx, sy) = (dy.abs() * wide / 2.0, dx.abs() * wide / 2.0);
    let (near, far) = ([x + dx * from, y + dy * from], [x + dx * to, y + dy * to]);
    [near[0].min(far[0]) - sx, near[1].min(far[1]) - sy, near[0].max(far[0]) + sx, near[1].max(far[1]) + sy]
}

/// Warder: back and forth without acceleration. offset - the other end of the path.
fn warder_walk(at: Point, offset: Point) -> Vec<Point> {
    let length = single(gap(offset, [0.0; 2]) / WARDER_SPEED);
    if length == 0.0 {
        return vec![at; HORIZON];
    }
    let (mut clock, mut back, step) = (0.0, false, single(TICK));
    (0..HORIZON)
        .map(|_| {
            clock = single(clock + step);
            if clock >= length {
                (clock, back) = (0.0, !back);
            }
            let part = if back { 1.0 - clock / length } else { clock / length };
            [at[0] + offset[0] * part, at[1] + offset[1] * part]
        })
        .collect()
}

/// Red guard: back and forth, smoothly speeding up and slowing down. offset - the other end of the path.
fn guard_walk(at: Point, offset: Point) -> Vec<Point> {
    let length = single(gap(offset, [0.0; 2]) / GUARD_SPEED);
    if length == 0.0 {
        return vec![at; HORIZON];
    }
    let (mut clock, mut back, step) = (0.0, false, single(TICK));
    (0..HORIZON)
        .map(|_| {
            let part = clock / length * 2.0;
            let part = if part < 1.0 { part * part / 2.0 } else { 1.0 - (part - 2.0) * (part - 2.0) / 2.0 }.min(1.0);
            let part = if back { 1.0 - part } else { part };
            clock = single(clock + step);
            if clock >= length {
                (clock, back) = (0.0, !back);
            }
            [at[0] + offset[0] * part, at[1] + offset[1] * part]
        })
        .collect()
}

/// Blue guard: a circle whose center lies at offset from it, strictly to the side, above or below.
fn guard_circle(at: Point, offset: Point) -> Vec<Point> {
    let [dx, dy] = offset;
    let angle = if dx > 0.0 {
        PI
    } else if dx < 0.0 {
        0.0
    } else if dy > 0.0 {
        1.5 * PI
    } else {
        FRAC_PI_2
    };
    let (radius, mut clock) = (gap(offset, [0.0; 2]), 0.0);
    (0..HORIZON)
        .map(|_| {
            clock = single(clock + single(TICK));
            let [x, y] = direction(angle + GUARD_TURN * clock);
            [at[0] + dx + radius * x, at[1] + dy + radius * y]
        })
        .collect()
}

/// Where the bullet appears. Angle 0 - left, 90 degrees - up, 180 - right, 270 - down.
fn muzzle(at: Point, angle: f64) -> Point {
    let [dx, dy] = direction(angle);
    [at[0] - SHOT_START * dx, at[1] - SHOT_START * dy]
}

/// Bullet path to the wall.
fn flight(walls: &Walls, [mut x, mut y]: Point, angle: f64) -> Vec<Point> {
    let [dx, dy] = direction(angle).map(|value| -value * SHOT_FLIGHT);
    // at the shot step the bullet is still in place
    let mut way = vec![[x, y]];
    while !walls.hit(x, y, SHOT_RADIUS) {
        (x, y) = (x + dx, y + dy);
        way.push([x, y]);
    }
    way
}
