//! Path plan: which route is easiest on the hand and how many truly different routes there are.
//!
//! Works on the known places of a room, which differ from the exact ones by at most one map unit. So a plan is only a
//! sketch: the exact taps and windows are then computed by `solver` on the model.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::rc::Rc;

use crate::physics::{BUFFER, CELL, Point};
use crate::room::{NEVER, Set};
use crate::traps::{Hunters, LIMIT};
use crate::world::{CHEST, Goal, Moment, Stop, World};

/// A window of half a second or wider is no difficulty.
pub const EASY: i32 = 30;
/// We don't measure a window wider than a second.
const WIDEST: i32 = 60;
/// The tap itself and a step of waiting (a second is 0.24) cost something too.
pub const TAP_PRICE: f64 = 0.5;
pub const TICK_PRICE: f64 = 0.004;
/// Being late by more than a second and a half already means a second pass.
pub const LATE: i32 = 90;
/// A miss that only costs time is four times lighter than a deadly one.
pub const RETRY: f64 = 4.0;

/// How hard it is to hit a window: 0 - half a second or wider, 1 - a quarter of a second, 24 - exactly one step.
pub fn tightness(window: i32) -> f64 {
    if window < EASY { (EASY as f64 / window as f64).log2().powi(2) } else { 0.0 }
}

/// Which obstacles the thief went around and on which side.
pub type Trail = Rc<[i8]>;

/// A finished sketch: price, taps (jump step, first and last step of the window) and the way.
#[derive(Clone)]
pub struct Plan {
    pub price: f64,
    pub taps: Vec<(i32, i32, i32)>,
    pub trail: Trail,
}

/// What to search for.
pub struct Wish {
    pub goal: usize,
    /// No more than this many different ways.
    pub count: usize,
    pub budget: Option<i32>,
    /// How much worse than the best the others may be.
    pub spread: f64,
}

impl Wish {
    pub fn to(goal: usize) -> Self {
        Wish { goal, count: 1, budget: None, spread: f64::INFINITY }
    }
}

/// The price of the way to the goal from each place, looking only at walls and saws: a hint for the search.
struct Ease {
    price: Vec<f64>,
    /// Whether one can jump from this place and not perish.
    ok: Vec<bool>,
}

impl Ease {
    fn new(world: &World, goal: &Goal) -> Ease {
        let (edges, last) = (&world.room.edges, &world.goals[CHEST]);
        let count = world.room.places.len();
        let ok: Vec<bool> = (0..count)
            .map(|n| goal.hit[2 * n + 1] < NEVER || !goal.dead[2 * n + 1] && last.ticks[edges[2 * n + 1].1 as usize] < NEVER)
            .collect();
        // windows add up along a run without taps
        let chain: Vec<Option<usize>> = (0..count)
            .map(|n| {
                let (length, end) = (edges[2 * n].0, edges[2 * n].1 as usize);
                (ok[n] && ok[end] && length <= BUFFER + 1 && !goal.dead[2 * n] && end != n).then_some(end)
            })
            .collect();
        let (mut ahead, mut behind, mut order) = (vec![None; count], vec![BUFFER; count], Vec::with_capacity(count));
        for n in 0..count {
            let (mut line, mut here) = (Vec::new(), Some(n));
            while let Some(n) = here.filter(|n| ahead[*n].is_none()) {
                ahead[n] = Some(-1);
                line.push(n);
                here = chain[n];
            }
            for n in line.into_iter().rev() {
                ahead[n] = Some(match chain[n] {
                    Some(next) => WIDEST.min(edges[2 * n].0 + ahead[next].unwrap_or(0).max(0)),
                    None if edges[2 * n].1 as usize == n && ok[n] => WIDEST,
                    None => 0,
                });
                order.push(n);
            }
        }
        for n in order.into_iter().rev() {
            if let Some(next) = chain[n] {
                behind[next] = behind[next].max(WIDEST.min(behind[n] + edges[2 * n].0));
            }
        }
        let jump: Vec<f64> = (0..count).map(|n| tightness(ahead[n].unwrap_or(0) + behind[n] + 1) + TAP_PRICE).collect();
        let cost = |edge: usize| if edge % 2 == 1 { jump[edge / 2] } else { 0.0 };
        let open = |edge: usize| edge.is_multiple_of(2) || ok[edge / 2];
        let mut price = vec![f64::INFINITY; count];
        let mut queue = BinaryHeap::new();
        for (edge, k) in goal.hit.iter().enumerate().filter(|(edge, k)| **k < NEVER && open(*edge)) {
            queue.push(Cheap((k + 1) as f64 * TICK_PRICE + cost(edge), 0, edge / 2));
        }
        while let Some(Cheap(now, _, n)) = queue.pop() {
            if now >= price[n] {
                continue;
            }
            price[n] = now;
            for edge in world.room.back[n].iter().map(|edge| *edge as usize) {
                if goal.dead[edge] || goal.hit[edge] < NEVER || !open(edge) {
                    continue;
                }
                let before = now + edges[edge].0 as f64 * TICK_PRICE + cost(edge);
                if before < price[edge / 2] {
                    queue.push(Cheap(before, 0, edge / 2));
                }
            }
        }
        Ease { price, ok }
    }
}

/// Queue: cheap ones first, among equals the ones added later.
struct Cheap<T>(f64, u32, T);

impl<T> PartialEq for Cheap<T> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl<T> Eq for Cheap<T> {}
impl<T> PartialOrd for Cheap<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for Cheap<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0).then(self.1.cmp(&other.1))
    }
}

/// Obstacles that can be passed on either side: saws and pieces of wall that do not touch the edge. From each we draw a line
/// upward: which lines the thief crossed and in which direction shows which way he went.
fn islands(world: &World, room: &[String]) -> Vec<Point> {
    let mut marks: Vec<Point> = world.traps.still.iter().map(|still| still.at).collect();
    let (width, height) = (room[0].len() as i32, room.len() as i32);
    let mut cells: Vec<(i32, i32)> = (0..width)
        .flat_map(|x| (0..height).map(move |y| (x, y)))
        .filter(|(x, y)| room[*y as usize].as_bytes()[*x as usize] == b'#')
        .collect();
    while let Some(first) = cells.pop() {
        let mut piece = vec![first];
        let mut n = 0;
        while n < piece.len() {
            let (x, y) = piece[n];
            let (close, rest) = cells.iter().partition(|(a, b)| (a - x).abs() <= 1 && (b - y).abs() <= 1);
            cells = rest;
            piece.extend::<Vec<_>>(close);
            n += 1;
        }
        if piece.iter().all(|(x, y)| 0 < *x && *x < width - 1 && 0 < *y && *y < height - 1)
            && let Some((x, y)) = piece.iter().min()
        {
            marks.push([CELL * *x as f64 + 64.5, CELL * *y as f64 + 64.0]);
        }
    }
    marks
}

/// Appends new lines to the way travelled. None if the thief started a second lap.
fn follow(trail: &Trail, crossed: &[i8]) -> Option<Trail> {
    if crossed.is_empty() {
        return Some(trail.clone());
    }
    let mut out = trail.to_vec();
    for mark in crossed {
        if out.last() == Some(&-mark) {
            out.pop();
        } else if out.contains(mark) || out.contains(&-mark) {
            return None;
        } else {
            out.push(*mark);
        }
    }
    Some(out.into())
}

/// A jump from a place the thief runs past.
#[derive(Clone)]
enum Jump {
    No,
    /// With hunters it takes long to compute: we check a jump from every fourth step, and this one is most likely the same.
    Skipped,
    Yes(Stop, Hunters),
}

/// A place on a run without taps.
struct Here {
    tick: i32,
    place: usize,
    jump: Jump,
    trail: Trail,
}

/// A list of taps with a common start.
struct Taps {
    tap: (i32, i32, i32),
    before: Option<Rc<Taps>>,
}

/// A search node: a place or a finished way (place - None).
struct Leaf {
    spent: f64,
    place: Option<usize>,
    tick: i32,
    hunters: Hunters,
    taps: Option<Rc<Taps>>,
    trail: Trail,
    flown: i32,
}

pub struct Planner {
    marks: Vec<Point>,
    eases: Vec<Option<Rc<Ease>>>,
    crossed: Vec<Option<Rc<[i8]>>>,
    /// How many runs have been looked through: the search uses it to decide that it is enough.
    pub work: i32,
    /// How many times more expensive to count time: then the thief waits less.
    pub hurry: f64,
}

impl Planner {
    pub fn new(world: &World, room: &[String]) -> Planner {
        let eases = world.goals.iter().map(|_| None).collect();
        Planner { marks: islands(world, room), eases, crossed: vec![None; world.room.edges.len()], work: 0, hurry: 1.0 }
    }

    fn ease(&mut self, world: &World, goal: usize) -> Rc<Ease> {
        self.eases[goal].get_or_insert_with(|| Rc::new(Ease::new(world, &world.goals[goal]))).clone()
    }

    /// Which lines this way crosses and in which direction.
    fn crossing(&self, points: &[Point], from: f64) -> Vec<i8> {
        let (mut out, mut before) = (Vec::new(), from);
        for [x, y] in points {
            for (n, [mx, my]) in self.marks.iter().enumerate() {
                if y < my && (before < *mx) != (x < mx) {
                    out.push(if *x > before { n as i8 + 1 } else { -(n as i8) - 1 });
                }
            }
            before = *x;
        }
        out
    }

    fn cross(&mut self, world: &World, edge: usize, trail: &Trail) -> Option<Trail> {
        if self.crossed[edge].is_none() {
            let place = world.room.places[edge / 2];
            let marks = world.room.known(edge).map_or(Vec::new(), |leap| self.crossing(world.room.points(&leap), world.room.state(place).at[0]));
            self.crossed[edge] = Some(marks.into());
        }
        follow(trail, self.crossed[edge].as_ref()?)
    }

    /// The easiest sketches to the goal, from easy to hard.
    pub fn plans(&mut self, world: &World, from: &Moment, wish: &Wish) -> Vec<Plan> {
        let (moving, hunting, room) = (world.moving, world.hunting, &world.room);
        let (goal, edges) = (&world.goals[wish.goal], &room.edges);
        let ease = self.ease(world, wish.goal);
        let tick_price = TICK_PRICE * self.hurry;
        let mut found: Vec<Plan> = Vec::new();
        let Some(start) = room.nearest(from.state).map(|n| n as usize).filter(|n| ease.price[*n] < f64::INFINITY) else {
            return found;
        };
        let many = wish.count > 1;
        let eager = if hunting { 2.0 } else if moving { 1.5 } else { 1.0 };
        let mut budget = wish.budget.unwrap_or(if hunting { 150 } else { 400 });
        let (mut seen, mut leaf) = (Set::default(), 0);
        let mut queue = BinaryHeap::from([Cheap(
            eager * ease.price[start],
            0,
            Leaf {
                spent: 0.0,
                place: Some(start),
                tick: from.tick,
                hunters: from.hunters.clone(),
                taps: None,
                trail: Rc::from([]),
                flown: BUFFER,
            },
        )]);
        while budget > 0
            && let Some(Cheap(total, _, Leaf { spent, place, tick, hunters, taps, trail, flown })) = queue.pop()
        {
            if found.first().is_some_and(|best| total > best.price + wish.spread) {
                break;
            }
            let Some(place) = place else {
                if found.iter().all(|other| other.trail != trail) {
                    found.push(Plan { price: spent, taps: unroll(&taps), trail });
                    if found.len() >= wish.count {
                        break;
                    }
                }
                continue;
            };
            let key = if moving { (room.rough[place], tick / 5, if hunting { hunters.mood() } else { 0 }) } else { (place as u64, 0, 0) };
            if !seen.insert((key, if many { trail.clone() } else { Rc::from([]) })) {
                continue;
            }
            budget -= 1;
            self.work += if hunting { 4 } else { 1 };
            // We go without taps and look where one can jump from
            let (mut line, mut now, mut here): (Vec<Here>, i32, usize) = (Vec::new(), tick, place);
            let (mut around, mut way) = (hunters, trail);
            let stop_at = tick + if hunting { 220 } else if moving { 330 } else { 130 };
            let entered = tick - BUFFER.min((flown - 1).max(0));
            let mut extra = 0;
            while now < stop_at.min(LIMIT) {
                let run = |edge: usize, around: &Hunters| -> (Stop, Hunters) {
                    if !moving {
                        let (len, k) = (edges[edge].0, goal.hit[edge]);
                        let stop = if k < NEVER { Stop::Reached(k + 1) } else if goal.dead[edge] { Stop::Dead(len) } else { Stop::Landed };
                        return (stop, Hunters::default());
                    }
                    match room.known(edge) {
                        Some(leap) => world.travel(&leap, room.places[edge / 2], now, around, Some(wish.goal)),
                        None => (Stop::Dead(0), Hunters::default()),
                    }
                };
                let jump = if !ease.ok[here] {
                    Jump::No
                } else if hunting && (now - tick) % 4 != 0 {
                    if line.last().is_some_and(|last| !matches!(last.jump, Jump::No)) { Jump::Skipped } else { Jump::No }
                } else {
                    match run(2 * here + 1, &around) {
                        (Stop::Dead(_), _) => Jump::No,
                        (stop, after) => Jump::Yes(stop, after),
                    }
                };
                line.push(Here { tick: now, place: here, jump, trail: way.clone() });
                let edge = 2 * here;
                let (stop, after) = run(edge, &around);
                if many {
                    match self.cross(world, edge, &way) {
                        Some(trail) => way = trail,
                        None => break,
                    }
                }
                match stop {
                    Stop::Dead(_) => break,
                    Stop::Reached(steps) => {
                        leaf += 1;
                        let cost = spent + (now + steps - tick) as f64 * tick_price;
                        let done = Leaf {
                            spent: cost,
                            place: None,
                            tick: now + steps,
                            hunters: Hunters::default(),
                            taps: taps.clone(),
                            trail: way.clone(),
                            flown: 0,
                        };
                        queue.push(Cheap(cost, leaf, done));
                        break;
                    }
                    Stop::Landed => {}
                }
                if edges[edge].1 as usize == here && !moving {
                    extra = WIDEST; // standing at a wall and in no hurry
                    break;
                }
                now += edges[edge].0;
                (here, around) = (edges[edge].1 as usize, after);
            }
            for (low, high, places) in groups(&line, entered, extra) {
                let window = high - low + 1;
                let hard = tightness(window) + TAP_PRICE;
                let reach: Vec<i32> = places.iter().map(|here| reaches(here, edges, goal)).collect();
                let (middle, size) = ((low + high.min(low + 2 * WIDEST)) as f64 / 2.0, places.len());
                let step = if size <= 9 { 1 } else { size / 9 };
                for k in (0..size).step_by(step).chain((size > 9).then_some(size - 1)) {
                    let Here { tick: now, place, jump: Jump::Yes(stop, after), trail: way } = &places[k] else { continue };
                    // neighboring steps from which there is no need for a second pass
                    let (mut first, mut last) = (k, k);
                    while first > 0 && reach[first - 1] <= reach[k] + LATE && now - places[first].tick < EASY {
                        first -= 1;
                    }
                    while last < size - 1 && reach[last + 1] <= reach[k] + LATE && places[last].tick - now < EASY {
                        last += 1;
                    }
                    let clean = places[last].tick - if first > 0 { places[first].tick } else { low } + 1;
                    let again = (tightness(clean) / RETRY - hard + TAP_PRICE).max(0.0);
                    let near = (*now as f64 - BUFFER as f64 / 2.0).max(middle.min(*now as f64));
                    let off = ((near - middle).abs() / window.max(1) as f64 * 2.0).min(1.0);
                    let mut cost = spent + (now - tick) as f64 * tick_price + hard + again + off;
                    let edge = 2 * place + 1;
                    let (length, end) = edges[edge];
                    let mut way = way.clone();
                    if many {
                        match self.cross(world, edge, &way) {
                            Some(trail) => way = trail,
                            None => continue,
                        }
                    }
                    leaf += 1;
                    let path = Some(Rc::new(Taps { tap: (*now, low, high), before: taps.clone() }));
                    if let Stop::Reached(steps) = stop {
                        cost += *steps as f64 * tick_price;
                        let done = Leaf {
                            spent: cost,
                            place: None,
                            tick: now + steps,
                            hunters: Hunters::default(),
                            taps: path,
                            trail: way,
                            flown: 0,
                        };
                        queue.push(Cheap(cost, leaf, done));
                    } else if ease.price[end as usize] < f64::INFINITY {
                        cost += length as f64 * tick_price;
                        let next = Leaf {
                            spent: cost,
                            place: Some(end as usize),
                            tick: now + length,
                            hunters: after.clone(),
                            taps: path,
                            trail: way,
                            flown: length,
                        };
                        queue.push(Cheap(cost + eager * ease.price[end as usize], leaf, next));
                    }
                }
            }
        }
        found
    }
}

/// At roughly which step the thief reaches the goal if he jumps from here.
fn reaches(here: &Here, edges: &[(i32, u32)], goal: &Goal) -> i32 {
    if let Jump::Yes(Stop::Reached(steps), _) = here.jump {
        return here.tick + steps;
    }
    let (length, end) = edges[2 * here.place + 1];
    here.tick + length + goal.ticks[end as usize]
}

/// Splits a run into windows: consecutive steps from which a jump succeeds. Returns (first step, last, places).
fn groups(line: &[Here], entered: i32, extra: i32) -> Vec<(i32, i32, &[Here])> {
    let (mut out, mut from, mut low, mut last) = (Vec::new(), None, entered, entered - 1);
    for (n, here) in line.iter().enumerate() {
        if let Some(first) = from
            && (here.tick - last - 1 > BUFFER || matches!(here.jump, Jump::No))
        {
            out.push((low, last, &line[first..n]));
            from = None;
        }
        if !matches!(here.jump, Jump::No) && from.is_none() {
            low = (last + 1).max(here.tick - BUFFER);
            from = Some(n);
        }
        last = here.tick;
    }
    if let Some(first) = from {
        out.push((low, last + extra, &line[first..]));
    }
    out
}

fn unroll(taps: &Option<Rc<Taps>>) -> Vec<(i32, i32, i32)> {
    let (mut out, mut here) = (Vec::new(), taps);
    while let Some(taps) = here {
        out.push(taps.tap);
        here = &taps.before;
    }
    out.reverse();
    out
}
