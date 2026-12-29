//! Catacombs. The thief runs in the game, and at each mark the game says how much was collected and lost.

use sim::Dungeon;

use super::{open, ticket};
use crate::account::{Account, What};
use crate::clock::now;
use crate::fair::Maze;
use crate::game::answer;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::events::maze::{self as spec, ESCAPE, HEAL, HEALTH, MARKS, PAUSE, SAW, SAW_WAKES, SKULLS, revive, section, skulls, traps};
use crate::rules::events::{Event, MOST};
use crate::rules::{dungeon, rules};
use crate::world::World;

const SKULL: i64 = 45; // item kind
const MARK: i64 = 1; // what the road ends with: a mark

pub fn begin(me: &mut Account) -> bool {
    let done = open(me, Event::Maze) && me.fair.maze.is_none() && ticket(me);
    if done {
        me.fair.maze = Some(Maze { health: HEALTH, ..Maze::default() });
        walk(me, 0);
    }
    done
}

/// The road to the next mark.
fn walk(me: &mut Account, mark: i64) {
    let run = me.fair.maze.as_mut().expect("a run is on");
    run.mark = mark;
    run.rooms = section(mark);
    run.skulls = run.rooms.iter().map(|room| skulls(&rules().maps.rooms[*room], mark)).collect();
}

/// What the thief collected and lost since last time. Never more than was lying on the road.
fn gather(run: &mut Maze, found: &[(i64, i64)], harm: i64) {
    for (kind, count) in found.iter().filter(|(kind, _)| (1..=4).contains(kind)) {
        let lay = run.skulls.iter().flatten().filter(|(_, one)| one == kind).count() as i64;
        run.found[*kind as usize - 1] += count.clamp(&0, &lay);
    }
    run.health = (run.health - harm.max(0)).max(0);
}

/// Reached a mark: health is restored, then a new road, and after the last mark - home with the loot.
pub fn reach(me: &mut Account, found: &[(i64, i64)], harm: i64) {
    let Some(run) = me.fair.maze.as_mut().filter(|run| !run.dead) else { return };
    gather(run, found, harm);
    run.health = (run.health.max(1) + (HEALTH as f64 * HEAL) as i64).min(HEALTH);
    let mark = run.mark + 1;
    if mark < MARKS { walk(me, mark) } else { leave(me) }
}

pub fn die(me: &mut Account, found: &[(i64, i64)]) {
    if let Some(run) = me.fair.maze.as_mut().filter(|run| !run.dead) {
        gather(run, found, HEALTH);
        run.dead = true;
    }
}

/// Revive at the start of the same road. The skulls on it are gone.
pub fn rise(me: &mut Account) -> bool {
    let Some(times) = me.fair.maze.as_ref().filter(|run| run.dead).map(|run| run.revived) else { return false };
    let done = me.pay_orbs(revive(times));
    if let Some(run) = me.fair.maze.as_mut().filter(|_| done) {
        (run.dead, run.health, run.revived) = (false, HEALTH, times + 1);
        run.skulls.iter_mut().for_each(Vec::clear);
    }
    done
}

/// Returned to an interrupted run: a bit less health.
fn resume(me: &mut Account) {
    if let Some(run) = me.fair.maze.as_mut().filter(|run| !run.dead) {
        run.health = (run.health - (HEALTH as f64 * ESCAPE) as i64).max(1);
    }
}

/// Leave. A dead thief loses everything, and a living one opens the full chests.
pub fn leave(me: &mut Account) {
    let level = me.level;
    let Some(run) = me.fair.maze.take().filter(|run| !run.dead) else { return };
    let boxes = (1..).zip(run.found).flat_map(|(kind, found)| std::iter::repeat_n(kind, (found / SKULLS) as usize));
    for (n, kind) in boxes.enumerate() {
        let (bones, prize) = spec::open(kind, level);
        me.parcel(format!("maze-{}-{n}", now()), What::Skulls { skulls: kind, bones, prize });
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 2 gifted pickaxes, 4 how many skulls of each colour are in the chest (none of the four can be omitted), 5 entry price, 6 price of a missing
/// one, 7 ms past a mark, 8 how many pickaxes there can be, 9 how many marks, 10 whether to write their number, 11 pickaxes for an ad, 12
/// pictures (usual), 13 texts about the catacombs, 14 there is a championship.
pub fn config(when: Msg) -> Msg {
    let spec = Event::Maze.spec();
    let chests: Vec<Msg> = (1..=4).map(|kind| msg! { 1 => kind, 2 => msg! { 2 => vec![SKULLS], 3 => true } }).collect();
    msg! { 1 => when, 2 => spec.gift, 4 => chests, 5 => spec.price, 6 => spec.orbs, 7 => PAUSE, 8 => MOST, 9 => MARKS, 10 => true, 11 => 0, 12 => "", 13 => 1, 14 => true }
}

/// Game physics, including the saw speed: the game itself does not know it, and without these numbers the saw stands still.
pub fn physics() -> Msg {
    let mut out = Msg::default();
    for (field, value) in &rules().physics {
        match value {
            serde_json::Value::Bool(value) => out.set(*field, *value),
            value if value.is_i64() => out.set(*field, value.as_i64().unwrap_or(0)),
            value => out.set(*field, value.as_f64().unwrap_or(0.0)),
        }
    }
    out.with(70, SAW.iter().map(|(mark, speed)| msg! { 1 => *mark, 2 => *speed }).collect::<Vec<_>>()).with(71, vec![msg! { 1 => 0, 2 => SAW_WAKES }])
}

/// 1 pickaxes, 2 bones bar, 3 daily gift waiting, 4 run, 5 pickaxes for an ad. Run: 1 what is going on, 2 chests {1 colour, 2 {1 skulls, 2
/// needed, 3 no more than, 6 full ones}}, 3 and 4 health, 5 trap level, 6 revive for an ad, 7 price to revive, 8 marks passed, 9 price to take
/// everything after death (there is no such button).
pub fn profile(me: &Account) -> Msg {
    let start = Maze { health: HEALTH, ..Maze::default() };
    let run = me.fair.maze.as_ref().unwrap_or(&start);
    let state = if run.rooms.is_empty() { 1 } else if run.dead { 3 } else { 2 };
    let chests: Vec<Msg> = (1..).zip(run.found).map(|(kind, found)| msg! { 1 => kind, 2 => msg! { 1 => found % SKULLS, 2 => SKULLS, 3 => false, 6 => found / SKULLS } }).collect();
    let run = msg! { 1 => state, 2 => chests, 3 => run.health, 4 => HEALTH, 5 => traps(run.mark), 6 => false, 7 => revive(run.revived), 8 => run.mark, 9 => 0 };
    msg! { 1 => me.fair.tickets, 2 => super::bar(me, Event::Maze), 3 => super::gift(me).is_some(), 4 => run, 5 => false, 6 => super::modifier(me) }
}

/// Rooms of the road: 1 dungeon, 2 what it ends with (on the last one), 3 name. Walls are bits of field 5, not items.
fn rooms(run: &Maze) -> Msg {
    let last = run.rooms.len().saturating_sub(1);
    let rooms: Vec<Msg> = run.rooms.iter().zip(&run.skulls).enumerate().map(|(n, (number, skulls))| {
        let room = &rules().maps.rooms[*number];
        let bits = room.room.iter().flat_map(|row| row.bytes()).enumerate().filter(|(_, cell)| *cell == b'#').map(|(bit, _)| 1i64 << bit).sum::<i64>();
        let empty = Dungeon { room: vec![], objects: room.traps.clone(), way: vec![] };
        let mut dungeon = dungeon::message(&empty).with(5, bits);
        let mut things: Vec<Msg> = dungeon.msgs(1).cloned().collect();
        if n == 0 {
            things.extend([dungeon::DOOR, dungeon::TOTEM].map(|kind| msg! { 1 => kind, 2 => 64, 3 => 256 })); // they are not visible on the road, but without them the game crashes
        }
        things.extend(skulls.iter().map(|(spot, kind)| msg! { 1 => SKULL, 2 => spot[0], 3 => spot[1], 16 => *kind }));
        dungeon.set(1, things);
        msg! { 1 => dungeon, 2 => Maybe((n == last).then_some(MARK)), 3 => number.to_string() }
    }).collect();
    msg! { 1 => rooms }
}

/// Field 114: 1 what to do, 2 collected skulls {1 colour, 2 how many}, 3 lost health. Reply: 1 road, 2 event, 3 parcels. Without a road where
/// the game expects one, it crashes.
pub fn turn(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(114);
    let found: Vec<(i64, i64)> = order.msgs(2).map(|one| (one.int(1).unwrap_or(0), one.int(2).unwrap_or(0))).collect();
    match order.int(1) {
        Some(1) => drop(begin(me)),
        Some(2 | 10) => reach(me, &found, order.int(3).unwrap_or(0)),
        Some(3) => resume(me),
        Some(4) => die(me, &found),
        Some(5) => drop(rise(me)),
        Some(7) => leave(me),
        _ => {}
    }
    let road = me.fair.maze.as_ref().filter(|run| !run.dead).map(rooms);
    msg! { answer::CATACOMBS => msg! { 1 => Maybe(road), 2 => profile(me), 3 => super::parcels(me, Event::Maze) } }
}

pub fn bar(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    msg! { answer::PARCELS => msg! { 1 => super::marks(me, Event::Maze) } }
}
