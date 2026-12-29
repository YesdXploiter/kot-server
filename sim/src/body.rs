//! How a body moves among walls: a step of the physics engine the game is made on (Box2D), for bodies that do not rotate.
//! The order of actions and the tolerances are taken from it too, so the thief's path matches the real one to thousandths.

use crate::physics::{Frame, Point, SKIN, TICK, nearest};

/// Bodies can press into each other this much before they start pushing apart.
const SLOP: f64 = 0.1;
/// The body enters an obstacle this deep by the moment of impact.
pub const SINKS: f64 = 3.0 * SLOP;
/// Slower than this an elastic body does not bounce.
const BOUNCE_FROM: f64 = 100.0;

/// Obstacle.
#[derive(Clone, Copy)]
pub struct Solid {
    pub frame: Frame,
    /// How far its edge sticks out beyond the rectangle on all sides.
    pub skin: f64,
    /// Slows down those who rub against it. Walls are smooth.
    pub rough: bool,
    /// A platform holds only those whose middle is not below this, and lets the rest pass through.
    pub above: Option<f64>,
}

impl Solid {
    fn open(&self, at: Point) -> bool {
        self.above.is_some_and(|above| at[1] > above)
    }
}

/// Body shape: a square with this half side that sticks out by round on all sides. A circle is a square of zero size.
#[derive(Clone, Copy)]
pub struct Body {
    pub half: f64,
    pub round: f64,
    /// Bounces off at the same speed instead of stopping.
    pub springy: bool,
}

/// The middle of an obstacle: that is how they are told apart.
pub type Middle = [f32; 2];

/// The obstacle the body leaned on one step back, and with what force.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Grip {
    middle: Middle,
    press: f32,
}

/// What the engine remembers about a body between steps besides place and speed: it starts the next step with these forces.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hold {
    grips: [Grip; 3],
    /// How fast the body spins: only rough obstacles set it spinning.
    spin: f32,
}

impl Hold {
    /// Fingerprint for bodies that do not rotate.
    pub fn bits(&self) -> [u64; 3] {
        self.grips.map(|Grip { middle, press }| {
            let [x, y] = middle.map(|value| u64::from(value.to_bits()));
            (x ^ y.rotate_left(21)).rotate_left(32) ^ u64::from(press.to_bits())
        })
    }
}

/// Walls as obstacles.
pub fn solid<'a>(walls: impl IntoIterator<Item = &'a Frame, IntoIter: Clone>) -> impl Iterator<Item = Solid> + Clone {
    walls.into_iter().map(|wall| Solid { frame: *wall, skin: SKIN, rough: false, above: None })
}

impl Body {
    pub const fn ball(round: f64) -> Body {
        Body { half: 0.0, round, springy: false }
    }

    /// Moves a body at this speed for this many seconds. Whatever the body touched at the start of the step, it leans on. meets learns which
    /// obstacles the body touches at the start of the step and at the moment of each impact, and may change the speed.
    pub fn advance(
        &self,
        at: &mut Point,
        speed: &mut Point,
        hold: &mut Hold,
        solids: impl Iterator<Item = Solid> + Clone,
        time: f64,
        meets: impl FnMut(&mut dyn Iterator<Item = Middle>, Point, &mut Point),
    ) {
        self.slide(at, speed, hold, solids, time, meets);
        *at = at.map(rounded);
    }

    fn slide(
        &self,
        at: &mut Point,
        speed: &mut Point,
        hold: &mut Hold,
        solids: impl Iterator<Item = Solid> + Clone,
        time: f64,
        mut meets: impl FnMut(&mut dyn Iterator<Item = Middle>, Point, &mut Point),
    ) {
        let mut from = *at;
        let mut rests = Rests::new(self, from, solids.clone());
        rests.sort(from, *speed);
        meets(&mut rests.middles(), from, speed);
        rests.stop(speed, self, hold, true);
        *at = [from[0] + speed[0] * time, from[1] + speed[1] * time];
        rests.push(at, 0.2, SINKS, 3);
        // nothing depends on the platform the body was in at the start until the end of the step
        let start = from;
        let solids = solids.filter(move |solid| !(solid.open(start) && self.touching(start, solid).is_some()));
        // one cannot fly through a wall: at the moment of impact the body stops, and the rest of the step goes along the wall
        let mut left = 1.0;
        for _ in 0..8 {
            let hits = solids.clone().map(|solid| (solid, impact(&self.grown(&solid.frame), self.round + solid.skin - SINKS, from, *at).unwrap_or(1.0)));
            let hits = hits.filter(|(solid, part)| !solid.open(along(from, *at, *part)));
            let Some((hit, first)) = hits.min_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, part)| *part < 1.0) else { return };
            from = along(from, *at, first);
            left *= 1.0 - first;
            let mut rests = Rests::new(self, from, solids.clone());
            rests.sort(from, *speed);
            // the engine first counts the obstacle the body hit
            rests.all[..rests.count].sort_by_key(|rest| rest.middle != middle(&hit.frame));
            meets(&mut rests.middles(), from, speed);
            rests.push(&mut from, 0.75, 1.5 * SLOP, 20);
            rests.stop(speed, self, hold, false);
            // the web does not slow down this remainder
            *at = [from[0] + speed[0] * TICK * left, from[1] + speed[1] * TICK * left];
        }
    }

    /// The rectangle the middle of a body cannot enter.
    fn grown(&self, [left, top, right, bottom]: &Frame) -> Frame {
        [left - self.half, top - self.half, right + self.half, bottom + self.half]
    }

    /// Whether an obstacle holds the body: the direction from it to the body and the point the depth is measured from.
    pub fn rests(&self, at: Point, solid: &Solid) -> Option<(Point, Point)> {
        self.touching(at, solid).filter(|_| !solid.open(at))
    }

    fn touching(&self, at: Point, Solid { frame, skin, .. }: &Solid) -> Option<(Point, Point)> {
        let ([x, y], reach) = (at, self.round + skin);
        let grown = self.grown(frame);
        let point = nearest(&grown, x, y);
        if self.half > 0.0 {
            // squares push each other away along the axis on which they are further apart
            let (dx, dy) = ((grown[0] - x).max(x - grown[2]), (grown[1] - y).max(y - grown[3]));
            let way = |value: f64, from: f64, to: f64| if value + value < from + to { -1.0 } else { 1.0 };
            return (dx.max(dy) <= reach).then(|| {
                if dx > dy {
                    let way = way(x, grown[0], grown[2]);
                    ([way, 0.0], [x - way * dx, y])
                } else {
                    let way = way(y, grown[1], grown[3]);
                    ([0.0, way], [x, y - way * dy])
                }
            });
        }
        let (dx, dy) = (x - point[0], y - point[1]);
        let far = dx * dx + dy * dy;
        (0.0 < far && far <= reach * reach).then(|| {
            let far = far.sqrt();
            ([dx / far, dy / far], point)
        })
    }
}

/// The game stores a body's position in metres with f32 precision, a metre is a hundred map units, and drops the excess. Over hundreds of
/// steps this adds up.
fn rounded(value: f64) -> f64 {
    let exact = value / 100.0;
    let near = exact as f32;
    let over = f64::from(near).abs() > exact.abs();
    f64::from(if over { f32::from_bits(near.to_bits() - 1) } else { near }) * 100.0
}

fn along(from: Point, to: Point, part: f64) -> Point {
    [from[0] + (to[0] - from[0]) * part, from[1] + (to[1] - from[1]) * part]
}

fn middle(frame: &Frame) -> Middle {
    [(frame[0] + frame[2]) as f32 / 2.0, (frame[1] + frame[3]) as f32 / 2.0]
}

/// One of the obstacles the body presses against.
#[derive(Clone, Copy, Default)]
struct Rest {
    /// Direction from it to the body and a point on it.
    way: Point,
    point: Point,
    /// No closer than this is allowed, and how much closer the body was at first: below zero if pressed in.
    reach: f64,
    deep: f64,
    middle: Middle,
    rough: bool,
}

struct Rests {
    all: [Rest; 6],
    count: usize,
    /// A square touches a wall with two corners at once, and the engine pushes apart each.
    pairs: usize,
}

fn into(speed: &Point, [nx, ny]: &Point) -> f64 {
    speed[0] * nx + speed[1] * ny
}

impl Rests {
    fn new(body: &Body, at: Point, solids: impl Iterator<Item = Solid>) -> Rests {
        let mut rests = Rests { all: [Rest::default(); 6], count: 0, pairs: if body.half > 0.0 { 2 } else { 1 } };
        for solid in solids {
            if rests.count < rests.all.len()
                && let Some((way, point)) = body.rests(at, &solid)
            {
                let reach = body.round + solid.skin;
                rests.all[rests.count] = Rest { way, point, reach, deep: into(&[at[0] - point[0], at[1] - point[1]], &way) - reach, middle: middle(&solid.frame), rough: solid.rough };
                rests.count += 1;
            }
        }
        rests
    }

    fn middles(&self) -> impl Iterator<Item = Middle> {
        self.all().iter().map(|rest| rest.middle)
    }

    fn all(&self) -> &[Rest] {
        &self.all[..self.count]
    }

    /// The engine starts with the obstacles the body ended up near later, those in front.
    fn sort(&mut self, at: Point, speed: Point) {
        if self.count > 1 {
            let ahead = |rest: &Rest| into(&speed, &[f64::from(rest.middle[0]) - at[0], f64::from(rest.middle[1]) - at[1]]);
            self.all[..self.count].sort_by(|a, b| ahead(b).total_cmp(&ahead(a)));
        }
    }

    /// Cancels the speed directed into obstacles, and an elastic body bounces. keeps: start with the previous step's forces and remember new ones.
    fn stop(&self, speed: &mut Point, body: &Body, hold: &mut Hold, keeps: bool) {
        let mut back = [0.0; 6];
        if body.springy {
            for (rest, back) in self.all().iter().zip(&mut back) {
                *back = Some(-into(speed, &rest.way)).filter(|speed| *speed > BOUNCE_FROM).unwrap_or(0.0);
            }
        }
        let (mut pressed, mut rubbed, mut spin) = ([0.0; 6], [0.0; 6], f64::from(hold.spin));
        if keeps {
            for (rest, pressed) in self.all().iter().zip(&mut pressed) {
                *pressed = hold.grips.iter().find(|grip| grip.middle == rest.middle).map_or(0.0, |grip| f64::from(grip.press));
                *speed = [speed[0] + *pressed * rest.way[0], speed[1] + *pressed * rest.way[1]];
            }
        }
        let rough = self.all().iter().any(|rest| rest.rough);
        for _ in 0..if self.count > 1 || rough { 8 } else { 1 } {
            for (n, Rest { way, deep, rough, .. }) in self.all().iter().enumerate() {
                if *rough {
                    // a circle not only slides but also rolls; arm is from its middle to the point of contact
                    let (along, arm, before) = ([way[1], -way[0]], body.round + deep / 2.0, rubbed[n]);
                    let ease = 2.0 * arm / (body.round * body.round);
                    let slip = into(speed, &along) + spin * arm;
                    rubbed[n] = f64::clamp(before - slip / (1.0 + ease * arm), -pressed[n], pressed[n]);
                    let push = rubbed[n] - before;
                    *speed = [speed[0] + push * along[0], speed[1] + push * along[1]];
                    spin += ease * push;
                }
                let before = pressed[n];
                pressed[n] = f64::max(before - into(speed, way) + back[n], 0.0);
                *speed = [speed[0] + (pressed[n] - before) * way[0], speed[1] + (pressed[n] - before) * way[1]];
            }
        }
        hold.spin = spin as f32;
        if keeps {
            hold.grips = Default::default();
            for ((rest, press), grip) in self.all().iter().zip(pressed).zip(&mut hold.grips) {
                *grip = Grip { middle: rest.middle, press: press as f32 };
            }
        }
    }

    /// Pushes out of obstacles little by little until the body is pressed in by less than enough.
    fn push(&self, at: &mut Point, part: f64, enough: f64, times: usize) {
        for _ in 0..times {
            let mut worst = 0.0_f64;
            for Rest { way: [nx, ny], point: [px, py], reach, .. } in self.all() {
                for _ in 0..self.pairs {
                    let deep = (at[0] - px) * nx + (at[1] - py) * ny - reach;
                    // the impact depth is always right at the boundary, and at walls on the left and top the game rounds it upwards
                    worst = worst.min(deep - 1e-6 * (nx + ny));
                    let out = (part * -(deep + SLOP)).max(0.0);
                    *at = [at[0] + out * nx, at[1] + out * ny];
                }
            }
            if worst >= -enough {
                break;
            }
        }
    }
}

/// At what fraction of the way the point ends up closer than reach to the rectangle. Searches the same way as the engine: now halving the
/// segment, now going along the straight line.
pub fn impact(frame: &Frame, reach: f64, from: Point, to: Point) -> Option<f64> {
    const EXACT: f64 = SLOP / 4.0;
    let far = |low: usize| from[low].min(to[low]) - frame[low + 2] > reach + EXACT || frame[low] - from[low].max(to[low]) > reach + EXACT;
    if far(0) || far(1) {
        return None;
    }
    let mut start = 0.0;
    for _ in 0..20 {
        let [x, y] = along(from, to, start);
        let [px, py] = nearest(frame, x, y);
        let (dx, dy) = (x - px, y - py);
        let far = dx.hypot(dy);
        if far == 0.0 {
            return None;
        }
        if far < reach + EXACT {
            return Some(start);
        }
        let depth = |part: f64| {
            let [x, y] = along(from, to, part);
            ((x - px) * dx + (y - py) * dy) / far
        };
        let (mut low, mut high) = ((start, far), (1.0, depth(1.0)));
        if high.1 > reach + EXACT {
            return None;
        }
        if high.1 > reach - EXACT {
            start = 1.0;
            continue;
        }
        for turn in 0..50 {
            let part = if turn % 2 == 1 { low.0 + (reach - low.1) * (high.0 - low.0) / (high.1 - low.1) } else { (low.0 + high.0) / 2.0 };
            let now = depth(part);
            if (now - reach).abs() < EXACT {
                start = part;
                break;
            }
            if now > reach { low = (part, now) } else { high = (part, now) }
        }
    }
    None
}
