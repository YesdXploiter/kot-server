//! A whole dungeon: room, traps and goals, and a fast search for the answer "can the thief get from here to the goal".

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::rc::Rc;

use crate::physics::{BODY, CRYSTAL_REACH, Point, TOTEM_RADIUS, near, overlap, touches};
use crate::room::{Leap, Map, NEVER, Room, Set};
use crate::traps::{Hunters, LIMIT, SHOT_RADIUS, Shot, Still, Traps};
use crate::Dungeon;
use crate::replay::Spots;

/// Goal number: the chest.
pub const CHEST: usize = 0;
/// We remember this many places with a ready way.
const SURE: usize = 50_000;

/// Where we are running and how many steps it is from each place, looking only at walls and saws.
pub struct Goal {
    at: Point,
    /// The goal cannot be taken from farther than this along either axis.
    reach: f64,
    /// An item, not the chest: taking it is not enough, after that one must also land alive somewhere the chest can be reached from.
    item: bool,
    /// At which of its steps a move reaches the goal, or NEVER if it does not.
    pub hit: Vec<i32>,
    /// Moves on which the thief dies on a saw.
    pub dead: Vec<bool>,
    pub ticks: Vec<i32>,
}

impl Goal {
    fn taken(&self, thief: Point) -> bool {
        if self.item { near(thief, self.at, self.reach) } else { touches(thief, self.at, TOTEM_RADIUS) }
    }
}

/// How a move ended.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stop {
    /// Landed alive.
    Landed,
    /// Died at this step of the move.
    Dead(i32),
    /// Reached the goal in this many steps of the move. An item counts at the end of the move: taking it and dying at once is no success.
    Reached(i32),
}

/// A thief in play: step, position number and the traps that follow him.
#[derive(Clone)]
pub struct Moment {
    pub tick: i32,
    pub state: u32,
    pub hunters: Hunters,
}

/// Where the thief was at each step, starting from since.
#[derive(Clone)]
pub struct Trail {
    pub since: i32,
    pub points: Vec<Point>,
}

/// A ready way to the goal: at which step the thief gets there and at which steps to tap.
pub struct Arrival {
    pub tick: i32,
    pub taps: Vec<i32>,
}

/// Memory that the goal can definitely be reached from here.
struct Sure {
    left: i32,
    base: i32,
    taps: Rc<[i32]>,
    from: usize,
}

struct Node {
    moment: Moment,
    /// Where he came from and whether by a jump.
    from: u32,
    tap: bool,
}

pub struct World {
    pub room: Room,
    pub traps: Traps,
    pub goals: Vec<Goal>,
    pub spots: Spots,
    pub moving: bool,
    pub hunting: bool,
    dead: Map<(u32, u32), i32>,
    sure: Map<(u32, u32, i32), Sure>,
}

impl World {
    pub fn new(dungeon: &Dungeon) -> World {
        let spots = Spots::new(dungeon);
        let room = Room::new(dungeon, spots.door);
        let traps = Traps::new(&room.walls, dungeon);
        let (moving, hunting) = (traps.moving(), traps.hunting());
        let mut world =
            World { room, traps, goals: Vec::new(), spots, moving, hunting, dead: Map::default(), sure: Map::default() };
        world.goals.push(world.goal(world.spots.totem, BODY + TOTEM_RADIUS, false));
        for n in 0..world.spots.items.len() {
            // we aim a little deeper than the edge, to be sure of taking it
            world.goals.push(world.goal(world.spots.items[n], CRYSTAL_REACH - 3.0, true));
        }
        world
    }

    fn goal(&self, at: Point, reach: f64, item: bool) -> Goal {
        let room = &self.room;
        let mut goal = Goal { at, reach, item, hit: Vec::new(), dead: Vec::new(), ticks: Vec::new() };
        let mut fatal = vec![NEVER; room.edges.len()];
        for still in &self.traps.still {
            for (edge, k) in room.touching(still.at, BODY + still.radius, |from, to| still.hits(from, to)) {
                fatal[edge as usize] = fatal[edge as usize].min(k);
            }
        }
        let mut hit = vec![NEVER; room.edges.len()];
        for (edge, k) in room.touching(at, reach, |_, point| goal.taken(point)) {
            let (edge, (len, end)) = (edge as usize, room.edges[edge as usize]);
            if k >= fatal[edge] {
                continue;
            }
            hit[edge] = match self.goals.first() {
                Some(chest) if item => {
                    let done = chest.hit[edge];
                    if done < NEVER && k <= done {
                        done
                    } else if done == NEVER && fatal[edge] == NEVER && chest.ticks[end as usize] < NEVER {
                        len - 1
                    } else {
                        NEVER
                    }
                }
                _ => k,
            };
        }
        let dead: Vec<bool> = fatal.iter().zip(&hit).map(|(fatal, hit)| *fatal < NEVER && *hit == NEVER).collect();
        let mut ticks = vec![NEVER; room.places.len()];
        let mut queue: BinaryHeap<_> =
            hit.iter().enumerate().filter(|(_, k)| **k < NEVER).map(|(edge, k)| Reverse((k + 1, edge as u32 / 2))).collect();
        while let Some(Reverse((now, n))) = queue.pop() {
            if now >= ticks[n as usize] {
                continue;
            }
            ticks[n as usize] = now;
            for edge in &room.back[n as usize] {
                let edge = *edge as usize;
                let before = now + room.edges[edge].0;
                if !dead[edge] && hit[edge] == NEVER && before < ticks[edge / 2] {
                    queue.push(Reverse((before, edge as u32 / 2)));
                }
            }
        }
        (goal.hit, goal.dead, goal.ticks) = (hit, dead, ticks);
        goal
    }

    /// Roughly how many steps are left to the goal; NEVER - it cannot be reached from here.
    pub fn left(&self, goal: usize, state: u32) -> i32 {
        let (ticks, place) = (&self.goals[goal].ticks, self.room.place(state));
        let best = place.map_or(NEVER, |n| ticks[n as usize]);
        if best < NEVER {
            return best;
        }
        let near = self.room.neighbours(state).map(|n| ticks[n as usize]).min();
        // such a place has not been seen yet: the exact search will check
        near.unwrap_or(if place.is_some() { NEVER } else { 60 })
    }

    /// In what order the items can be visited: from the shortest way to the longest, looking only at walls and saws. If there are more than many
    /// items, the order is not enumerated.
    pub fn orders(&self, items: &[usize], many: usize) -> Vec<Vec<usize>> {
        let first = |n: usize| self.goals[n + 1].ticks[0];
        let between = |a: usize, b: usize| {
            let ends = self.goals[a].hit.iter().zip(&self.room.edges).filter(|(hit, _)| **hit < NEVER);
            ends.map(|(_, (_, end))| self.goals[b].ticks[*end as usize]).min().unwrap_or(NEVER)
        };
        let count = items.len();
        let steps: Vec<Vec<i32>> = items.iter().map(|a| items.iter().map(|b| between(a + 1, b + 1)).collect()).collect();
        let last: Vec<i32> = items.iter().map(|a| between(a + 1, CHEST)).collect();
        let mut queue = vec![Vec::new()];
        if count > many {
            queue[0].extend(0..count);
            queue[0].sort_by_key(|n| first(items[*n]));
        }
        let mut found = Vec::new();
        while let Some(order) = queue.pop() {
            if order.len() < count {
                queue.extend((0..count).filter(|n| !order.contains(n)).map(|n| [order.as_slice(), &[n]].concat()));
                continue;
            }
            let ends = order.first().zip(order.last()).map_or(0, |(a, b)| first(items[*a]) as i64 + last[*b] as i64);
            let length = ends + order.windows(2).map(|pair| steps[pair[0]][pair[1]] as i64).sum::<i64>();
            if length < NEVER as i64 {
                found.push((length, order.into_iter().map(|n| items[n]).collect::<Vec<_>>()));
            }
        }
        found.sort();
        found.into_iter().map(|(_, order)| order).collect()
    }

    /// The first place. None if the thief died or got there before he could jump.
    pub fn begin(&self) -> Option<Moment> {
        let hunters = self.traps.hunters();
        let (fall, state) = self.room.first;
        let Some(fall) = fall else { return Some(Moment { tick: 0, state, hunters }) };
        let (stop, hunters) = self.travel(&fall, 0, 0, &hunters, None);
        (stop == Stop::Landed).then_some(Moment { tick: fall.len, state, hunters })
    }

    /// Checks a move started at step tick from position before: how it ended and where the hunters are now.
    pub fn travel(&self, leap: &Leap, before: u32, tick: i32, hunters: &Hunters, goal: Option<usize>) -> (Stop, Hunters) {
        let points = self.room.points(leap);
        let Some(goal) = goal.map(|goal| &self.goals[goal]) else { return self.check(leap, points, before, tick, hunters, None) };
        if !goal.item {
            return self.check(leap, points, before, tick, hunters, Some(goal));
        }
        let (stop, hunters) = self.check(leap, points, before, tick, hunters, Some(&self.goals[CHEST]));
        let alive = match stop {
            Stop::Landed => leap.len,
            Stop::Reached(steps) => steps,
            Stop::Dead(_) => return (stop, hunters),
        };
        if points[..alive as usize].iter().any(|point| goal.taken(*point)) {
            return (Stop::Reached(alive), hunters);
        }
        // ran past the item into the chest
        (if stop == Stop::Landed { stop } else { Stop::Dead(0) }, hunters)
    }

    fn check(&self, leap: &Leap, points: &[Point], before: u32, tick: i32, hunters: &Hunters, goal: Option<&Goal>) -> (Stop, Hunters) {
        let (size, start) = (points.len(), self.room.state(before).at);
        let mut stop = size;
        for still in &self.traps.still {
            let (Still { at, radius, .. }, mut from) = (still, start);
            let reach = BODY + radius;
            if overlap(&leap.frame, &[at[0] - reach, at[1] - reach, at[0] + reach, at[1] + reach]) {
                stop = points[..stop].iter().position(|point| still.hits(std::mem::replace(&mut from, *point), *point)).unwrap_or(stop);
            }
        }
        for track in &self.traps.tracks {
            if overlap(&leap.frame, &track.frame) {
                stop = track.meets(start, &points[..stop], tick).unwrap_or(stop);
            }
        }
        let mut hit = size;
        if let Some(goal) = goal {
            let circle = [goal.at[0] - goal.reach, goal.at[1] - goal.reach, goal.at[0] + goal.reach, goal.at[1] + goal.reach];
            if overlap(&leap.frame, &circle) {
                hit = points[..stop].iter().position(|point| goal.taken(*point)).unwrap_or(hit);
            }
        }
        let mut hunters = hunters.clone();
        if self.hunting {
            stop = self.dodge(leap, points, tick, &mut hunters, stop, hit);
            if self.traps.following() {
                let grips = self.room.grips(leap);
                for k in 0..size.min(stop + 1).min(hit + 1) {
                    let from = if k == 0 { start } else { points[k - 1] };
                    if self.traps.follow(&self.room.walls, &mut hunters, from, points[k], grips[k], tick + k as i32) {
                        return (Stop::Dead(k as i32), hunters);
                    }
                }
            }
        }
        let stop = if hit < stop {
            Stop::Reached(hit as i32 + 1)
        } else if stop < size {
            Stop::Dead(stop as i32)
        } else {
            Stop::Landed
        };
        (stop, hunters)
    }

    /// How many steps earlier and later the traps could run for the thief on this trail from step from to stay alive: no more than most
    /// in each direction. Little means he was just lucky with the timing. Time cannot be shifted for whatever follows every step of the thief.
    pub fn slack(&self, trail: &Trail, from: i32, most: i32) -> (i32, i32) {
        let edge = |way: i32| (1..=most).take_while(|shift| self.lives(trail, from, way * shift)).last().unwrap_or(0) * way;
        (edge(-1), edge(1))
    }

    /// Whether the thief would stay alive if the traps were shift steps late.
    fn lives(&self, trail: &Trail, from: i32, shift: i32) -> bool {
        let Trail { since, points } = trail;
        let begin = (from - since) as usize;
        let (start, path) = (points[begin.saturating_sub(1)], &points[begin..]);
        let mut shots = Vec::new();
        for tick in self.traps.shot_ticks.iter().map(|tick| tick + shift).skip_while(|tick| tick < since) {
            let Some(target) = points.get((tick - since) as usize) else { break };
            self.traps.shoot(&self.room.walls, *target, tick, &mut shots);
        }
        let shot = |shot: &Rc<Shot>| {
            let begin = from.max(shot.start);
            let way = shot.way.get((begin - shot.start) as usize..).unwrap_or(&[]);
            points[(begin - since) as usize..].iter().zip(way).any(|(point, at)| touches(*point, *at, SHOT_RADIUS))
        };
        !self.traps.tracks.iter().any(|track| track.meets(start, path, from - shift).is_some()) && !shots.iter().any(shot)
    }

    /// Homing cannons: new shots during the move and collisions with bullets.
    fn dodge(&self, leap: &Leap, points: &[Point], tick: i32, hunters: &mut Hunters, mut stop: usize, hit: usize) -> usize {
        let last = tick + points.len().min(stop + 1).min(hit + 1) as i32;
        hunters.shots.retain(|shot| shot.start + shot.way.len() as i32 > tick);
        let first = self.traps.shot_ticks.partition_point(|shot| *shot < tick);
        for shot in self.traps.shot_ticks[first..].iter().take_while(|shot| **shot < last) {
            self.traps.shoot(&self.room.walls, points[(shot - tick) as usize], *shot, &mut hunters.shots);
        }
        for shot in &hunters.shots {
            if overlap(&leap.frame, &shot.frame) {
                let first = (shot.start - tick).max(0) as usize;
                let way = &shot.way[(tick - shot.start).max(0) as usize..];
                if first < stop {
                    let meet = points[first..stop].iter().zip(way).position(|(point, shot)| touches(*point, *shot, SHOT_RADIUS));
                    stop = meet.map_or(stop, |k| first + k);
                }
            }
        }
        stop
    }

    /// How to get from this place to the goal. The way is quick but not necessarily the quickest. budget limits the search by the number of
    /// moves, not by time: the answer does not depend on the computer.
    pub fn arrive(&mut self, from: &Moment, goal: usize, deadline: i32, budget: i32) -> Option<Arrival> {
        if from.tick + self.left(goal, from.state) > deadline + 5 {
            return None;
        }
        if !self.moving {
            return self.reach(from, goal, deadline, budget, 1, 1);
        }
        // First coarsely: nearly identical positions count as one. If that fails, once more and more precisely
        self.reach(from, goal, deadline, budget, 4, 4).or_else(|| self.reach(from, goal, deadline, budget, 1, 2))
    }

    /// The item is taken, but the chest can no longer be reached from the landing place.
    pub fn trapped(&mut self, leap: &Leap, tick: i32, hunters: &Hunters, steps: i32, goal: usize) -> bool {
        self.goals[goal].item && steps == leap.len && {
            let landing = Moment { tick: tick + leap.len, state: leap.end, hunters: hunters.clone() };
            self.arrive(&landing, CHEST, LIMIT, 600).is_none()
        }
    }

    /// Search: places closer to the goal go first. grain and beat - how close places and steps must be to count as one.
    fn reach(&mut self, from: &Moment, goal: usize, deadline: i32, budget: i32, grain: i32, beat: i32) -> Option<Arrival> {
        let (moving, origin) = (self.moving, (goal as u32, from.state));
        if !moving && self.dead.get(&origin).is_some_and(|known| *known >= deadline - from.tick) {
            return None;
        }
        let eager = if moving { 3 } else { 1 };
        let (mut count, mut leaf, mut seen, mut queue) = (0, 0, Set::default(), BinaryHeap::new());
        let mut nodes = vec![Node { moment: from.clone(), from: 0, tap: false }];
        queue.push((Reverse(0), 0, 0u32));
        while count < budget {
            let Some((_, _, node)) = queue.pop() else {
                if !moving {
                    self.dead.insert(origin, deadline - from.tick);
                }
                return None;
            };
            let Moment { tick, state, hunters } = nodes[node as usize].moment.clone();
            for tap in [true, false] {
                let leap = self.room.leap(state, tap);
                count += 1;
                let (stop, after) = self.travel(&leap, state, tick, &hunters, Some(goal));
                match stop {
                    Stop::Dead(_) => continue,
                    Stop::Reached(steps) => {
                        if tick + steps <= deadline && !self.trapped(&leap, tick, &after, steps, goal) {
                            return Some(self.remember(goal, &nodes, node, tap, tick + steps, &[]));
                        }
                        continue;
                    }
                    Stop::Landed => {}
                }
                let now = tick + leap.len;
                if leap.end == state && !moving {
                    continue;
                }
                if !self.hunting
                    && let Some(sure) = self.sure.get(&(goal as u32, leap.end, if moving { now } else { 0 }))
                    && now + sure.left <= deadline
                {
                    // a way from here has already been found
                    let rest: Vec<i32> = sure.taps[sure.from..].iter().map(|tap| tap - sure.base + now).collect();
                    let arrival = now + sure.left;
                    return Some(self.remember(goal, &nodes, node, tap, arrival, &rest));
                }
                let key = (self.room.key(leap.end, grain, grain), if moving { now / beat } else { 0 }, if self.hunting { after.mood() } else { 0 });
                if seen.contains(&key) {
                    continue;
                }
                let left = self.left(goal, leap.end);
                if now + left > deadline + 5 {
                    continue;
                }
                seen.insert(key);
                leaf += 1;
                queue.push((Reverse(now + eager * left), leaf, nodes.len() as u32));
                nodes.push(Node { moment: Moment { tick: now, state: leap.end, hunters: after }, from: node, tap });
            }
        }
        None
    }

    /// Assembles the found way and remembers all its places: the goal can definitely be reached from them.
    fn remember(&mut self, goal: usize, nodes: &[Node], last: u32, tap: bool, arrival: i32, rest: &[i32]) -> Arrival {
        let (mut line, mut taps, mut node, mut tap) = (Vec::new(), Vec::new(), last, tap);
        loop {
            let Node { moment, from, tap: before } = &nodes[node as usize];
            line.push((moment.tick, moment.state));
            if tap {
                taps.push(moment.tick);
            }
            if node == 0 {
                break;
            }
            (node, tap) = (*from, *before);
        }
        taps.reverse();
        taps.extend(rest);
        if !self.hunting {
            if self.sure.len() > SURE {
                self.sure.clear();
            }
            let shared: Rc<[i32]> = taps.as_slice().into();
            for (tick, state) in line {
                let from = shared.partition_point(|tap| *tap < tick);
                let key = (goal as u32, state, if self.moving { tick } else { 0 });
                self.sure.insert(key, Sure { left: arrival - tick, base: tick, taps: shared.clone(), from });
            }
        }
        Arrival { tick: arrival, taps }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::trace;

    /// The thief runs through a homing cannon exactly when it fires, and the bullet appears already behind him.
    #[test]
    fn a_lucky_jump_has_no_time_to_spare() {
        let room: Vec<String> = ["##.....", ".#.....", ".#.####", "...####"].map(String::from).to_vec();
        let objects = [vec![1, 832, 242], vec![2, 64, 227], vec![8, 288, 96], vec![14, 288, 224], vec![6, 416, 224]].to_vec();
        let world = World::new(&Dungeon { room, objects, way: Vec::new() });
        let points = trace(&world.room.walls, world.spots.door, &[53, 88, 213], 300);
        let (early, late) = world.slack(&Trail { since: 0, points: points.clone() }, 151, 24);
        assert!(late - early < 6, "{early} {late}");
        assert_eq!(world.slack(&Trail { since: 0, points: points[..53].to_vec() }, 11, 24), (-24, 24));
    }
}
