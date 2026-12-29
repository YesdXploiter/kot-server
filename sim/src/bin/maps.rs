//! Maps of the big events in `content/maps.json`.
//!
//!     cargo run --release -p sim --bin maps -- rooms 120     rooms of the Catacombs
//!     cargo run --release -p sim --bin maps -- realms 10     maps of the Mystic Realm
//!
//! New ones are appended to the existing ones. Traps here go out after the first hit, so the main thing is that the thief gets stuck nowhere.

use std::collections::HashSet;
use std::path::PathBuf;

use rand::rngs::StdRng;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use sim::open::{Open, PATCH, Patch};
use sim::{AIMING_GUN, BIRD, BLUE_GUARD, BLUE_RADIUS, DOOR, Dungeon, GUN, RED_GUARD, RED_WALK, SAW, TOTEM, WARDER, WARDER_WALK, rate};

const CELL: i32 = 128;
const HALF: i32 = 64;

/// A Catacombs room: the thief runs in at the bottom left and runs out on the right.
#[derive(Serialize, Deserialize)]
struct Room {
    room: Vec<String>,
    /// Traps, as in a dungeon.
    traps: Vec<Vec<i32>>,
    /// Where a skull can lie.
    spots: Vec<[i32; 2]>,
    /// In how many steps the fastest one runs through it, and how hard it is to get through unharmed.
    ticks: i32,
    difficulty: f64,
}

/// A map of the Mystic Realm.
#[derive(Serialize, Deserialize)]
struct Realm {
    room: Vec<String>,
    start: [i32; 2],
    traps: Vec<Vec<i32>>,
    boss: Vec<i32>,
    /// Where samples can lie: the further down the list, the harder to get there.
    spots: Vec<[i32; 2]>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Maps {
    rooms: Vec<Room>,
    realms: Vec<Realm>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut maps: Maps = std::fs::read_to_string(file()).ok().map(|text| serde_json::from_str(&text)).transpose()?.unwrap_or_default();
    let count: usize = args.get(1).and_then(|word| word.parse().ok()).ok_or("how many?")?;
    let seed = args.get(2).and_then(|word| word.parse().ok()).unwrap_or(1u64);
    let luck = &mut StdRng::seed_from_u64(seed);
    match args[0].as_str() {
        "rooms" => {
            let easy = |room: &Room| room.difficulty < 0.8;
            let flat = |room: &Room| room.ticks < STRAIGHT + 20;
            while maps.rooms.len() < count {
                let few = |kind: &dyn Fn(&Room) -> bool, share: usize| maps.rooms.iter().filter(|room| kind(room)).count() < count / share;
                let Some(room) = room(luck).filter(|room| (!easy(room) || few(&easy, 8)) && (!flat(room) || few(&flat, 3))) else { continue };
                println!("{:>3}  ticks {:>4}  difficulty {:.1}  traps {}", maps.rooms.len() + 1, room.ticks, room.difficulty, room.traps.len());
                maps.rooms.push(room);
            }
            maps.rooms.sort_by(|one, two| one.difficulty.total_cmp(&two.difficulty));
        }
        "realms" => {
            while maps.realms.len() < count {
                let Some(realm) = realm(BOSSES[maps.realms.len() % BOSSES.len()], luck) else { continue };
                println!("{}\n{} places, traps {}\n", realm.room.join("\n"), realm.spots.len(), realm.traps.len());
                maps.realms.push(realm);
                save(&maps)?; // each one is searched for about a minute
            }
        }
        _ => return Err("rooms or realms".into()),
    }
    save(&maps)
}

fn file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content/maps.json")
}
fn save(maps: &Maps) -> Result<(), Box<dyn std::error::Error>> {
    let draft = file().with_extension("new");
    std::fs::write(&draft, serde_json::to_string(maps)?)?;
    std::fs::rename(&draft, file())?;
    Ok(())
}

fn at(spec: &[i32]) -> [i32; 2] {
    [spec[1], spec[2]]
}
fn far(one: [i32; 2], two: [i32; 2]) -> f64 {
    f64::from(one[0] - two[0]).hypot(f64::from(one[1] - two[1]))
}
fn middle(patch: &Patch) -> [i32; 2] {
    [patch.0, patch.1].map(|n| n * PATCH as i32 + PATCH as i32 / 2)
}

/// Where the trap can be: the point itself, and for guards also the path.
fn way(trap: &[i32]) -> Vec<[i32; 2]> {
    let [x, y] = at(trap);
    match trap[0] {
        RED_GUARD => (0..=8).map(|n| [x + trap[3] * n / 8, y + trap[4] * n / 8]).collect(),
        BLUE_GUARD => {
            let (middle, radius) = ([x + trap[3], y + trap[4]], f64::from(trap[3]).hypot(f64::from(trap[4])));
            (0..12).map(|n| std::f64::consts::TAU * f64::from(n) / 12.0).map(|turn| [middle[0] + (radius * turn.cos()) as i32, middle[1] + (radius * turn.sin()) as i32]).collect()
        }
        _ => vec![[x, y]],
    }
}

struct Field<'a>(&'a [String]);
impl Field<'_> {
    fn free(&self, [x, y]: [i32; 2]) -> bool {
        x >= 0 && y >= 0 && self.0.get((y / CELL) as usize).and_then(|row| row.as_bytes().get((x / CELL) as usize)).is_some_and(|cell| *cell != b'#')
    }
    /// Whether the point is free together with what is around it.
    fn wide(&self, [x, y]: [i32; 2], reach: i32) -> bool {
        [(-1, -1), (-1, 1), (1, -1), (1, 1)].into_iter().all(|(dx, dy)| self.free([x + dx * reach, y + dy * reach]))
    }

    /// A random trap on the editor grid: a guard where it has room to move, a cannon with its back to a wall.
    fn trap(&self, kinds: &[i32], luck: &mut StdRng) -> Option<Vec<i32>> {
        let (width, height) = (self.0[0].len() as i32 * 2, self.0.len() as i32 * 2);
        let place = [luck.random_range(0..width) * HALF + HALF / 2, luck.random_range(0..height) * HALF + HALF / 2];
        let (kind, step) = (*kinds.choose(luck)?, [(1, 0), (-1, 0), (0, 1), (0, -1)].choose(luck)?);
        let trap = match kind {
            RED_GUARD => {
                let walk = luck.random_range(*RED_WALK.start() / HALF..=*RED_WALK.end() / HALF) * HALF;
                vec![RED_GUARD, place[0], place[1], step.0 * walk, step.1 * walk]
            }
            BLUE_GUARD => {
                let radius = if luck.random_bool(0.5) { *BLUE_RADIUS.start() } else { *BLUE_RADIUS.end() };
                vec![BLUE_GUARD, place[0], place[1], step.0 * radius, step.1 * radius]
            }
            GUN => {
                let (turn, behind) = [(0, HALF), (180, -HALF)].choose(luck).copied()?;
                if self.free([place[0] + behind, place[1]]) {
                    return None;
                }
                vec![GUN, place[0], place[1], turn]
            }
            // walls do not hinder it, as long as it does not drive off the map
            WARDER => {
                let walk = luck.random_range(WARDER_LEAST..=*WARDER_WALK.end() / HALF) * HALF;
                let turn = *if step.0 == 0 { [0, 180] } else { [90, 270] }.choose(luck)?;
                let end = [place[0] + step.0 * walk, place[1] + step.1 * walk];
                let inside = (0..width * HALF).contains(&end[0]) && (0..height * HALF).contains(&end[1]);
                return (inside && self.free(place)).then(|| vec![WARDER, place[0], place[1], turn, step.0 * walk, step.1 * walk]);
            }
            _ => vec![kind, place[0], place[1]],
        };
        way(&trap).into_iter().all(|point| self.wide(point, 20)).then_some(trap)
    }
}

/// Places no closer than `gap` to each other and not next to traps.
fn scatter(mut patches: Vec<Patch>, traps: &[Vec<i32>], gap: f64, luck: &mut StdRng) -> Vec<[i32; 2]> {
    patches.sort_unstable();
    patches.shuffle(luck);
    let danger: Vec<[i32; 2]> = traps.iter().flat_map(|trap| way(trap)).collect();
    let mut spots: Vec<[i32; 2]> = vec![];
    for spot in patches.iter().map(middle) {
        if danger.iter().all(|point| far(*point, spot) > 60.0) && spots.iter().all(|other| far(*other, spot) >= gap) {
            spots.push(spot);
        }
    }
    spots
}

// --- Catacombs ---
const PAD: usize = 2; // this much more flat floor on both sides of the room
const STRAIGHT: i32 = 336; // this many steps the thief runs on flat ground from the start to the exit
const SLOWEST: i32 = 800;

fn room(luck: &mut StdRng) -> Option<Room> {
    let share = luck.random_range(0.1..0.55);
    let mut cells = vec![vec![b'.'; 7]; 4];
    for (y, row) in cells.iter_mut().enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            let gate = (x == 0 || x == 6) && y >= 2;
            if !gate && luck.random_bool(share) {
                *cell = b'#';
            }
        }
    }
    let room: Vec<String> = cells.into_iter().map(|row| String::from_utf8(row).expect("made of letters")).collect();
    let padded: Vec<String> = room.iter().enumerate().map(|(y, row)| if y >= 2 { format!("..{row}..") } else { format!("##{row}##") }).collect();
    let (door, exit) = ([f64::from(HALF), 498.0], ((PAD + 7) as i32 * CELL) as f64);
    let (safe, stuck, ticks) = Open::new(&padded, door).through(exit)?;
    if stuck > 0 || ticks > SLOWEST {
        return None;
    }
    let shift = PAD as i32 * CELL;
    let field = Field(&padded);
    let (mut traps, wanted) = (vec![], luck.random_range(1..=3));
    let mut kind = 0;
    for turn in 0..160 {
        if traps.len() == wanted {
            break;
        }
        if turn % 40 == 0 {
            kind = *[SAW, SAW, RED_GUARD, BLUE_GUARD, GUN].choose(luck)?; // it is harder to find a place for guards, so each kind gets many attempts
        }
        let Some(trap) = field.trap(&[kind], luck) else { continue };
        // The entrance is clear: the thief appears there or runs in at speed
        let inside = way(&trap).iter().all(|point| (shift + 32..shift + 7 * CELL - 32).contains(&point[0]) && (point[1] < 2 * CELL || point[0] > shift + CELL + 32));
        let apart = traps.iter().all(|other: &Vec<i32>| far(at(other), at(&trap)) >= 128.0);
        if inside && apart {
            traps.push(trap);
        }
    }
    let objects = [vec![DOOR, HALF, 498], vec![TOTEM, exit as i32 + CELL, 483]].into_iter().chain(traps.iter().cloned()).collect();
    let rating = rate(&Dungeon { room: padded.clone(), objects, way: vec![] })?;
    if rating.difficulty > 7.0 {
        return None;
    }
    let inside: Vec<Patch> = safe.into_iter().filter(|patch| (shift + 32..shift + 7 * CELL - 32).contains(&middle(patch)[0])).collect();
    let spots: Vec<[i32; 2]> = scatter(inside, &traps, 90.0, luck).into_iter().map(|[x, y]| [x - shift, y]).collect();
    let traps = traps.into_iter().map(|mut trap| {
        trap[1] -= shift;
        trap
    }).collect();
    (spots.len() >= 6).then_some(Room { room, traps, spots, ticks, difficulty: (rating.difficulty * 100.0).round() / 100.0 })
}

// --- Mystic Realm ---
const SIZE: (usize, usize) = (18, 11);
const TRAPS: usize = 16;
/// Bosses the game itself supports. Maps take them in turn.
const BOSSES: [i32; 3] = [BIRD, AIMING_GUN, WARDER];
const WARDER_LEAST: i32 = 6; // it does not crawl any shorter, half-cells
const TRIES: usize = 4000;
const ENOUGH: usize = 1500; // this many patches of path are four fifths of an open map

/// How many patches are accessible and how many are ones where the thief gets stuck.
fn worth(cells: &[Vec<u8>], door: [f64; 2]) -> (f64, HashSet<Patch>, usize) {
    let room: Vec<String> = cells.iter().map(|row| String::from_utf8(row.clone()).expect("made of letters")).collect();
    let (safe, stuck) = Open::new(&room, door).round();
    let open = cells.iter().flatten().filter(|cell| **cell != b'#').count() as f64 * 16.0;
    let share = safe.len() as f64 / open;
    (safe.len() as f64 * (0.5 + share) - 6.0 * stuck as f64, safe.into_iter().collect(), stuck)
}

fn realm(boss: i32, luck: &mut StdRng) -> Option<Realm> {
    let (width, height) = SIZE;
    let mut cells: Vec<Vec<u8>> = (0..height).map(|_| (0..width).map(|_| if luck.random_bool(0.34) { b'#' } else { b'.' }).collect()).collect();
    let (x, y) = (width / 2, height / 2);
    let door = [(x * 128 + 64) as f64, (y * 128 + 114) as f64];
    let still = |cx: usize, cy: usize| cy == y && (x - 1..=x + 1).contains(&cx) || (cx, cy) == (x, y + 1);
    let clear = |cells: &mut Vec<Vec<u8>>| {
        (x - 1..=x + 1).for_each(|cx| cells[y][cx] = b'.');
        cells[y + 1][x] = b'#';
    };
    clear(&mut cells);
    let mut best = worth(&cells, door);
    for _ in 0..TRIES {
        if best.1.len() >= ENOUGH && best.2 == 0 {
            break;
        }
        let mut other = cells.clone();
        for _ in 0..luck.random_range(1..=4) {
            let (cx, cy) = (luck.random_range(0..width), luck.random_range(0..height));
            if !still(cx, cy) {
                other[cy][cx] = if other[cy][cx] == b'#' { b'.' } else { b'#' };
            }
        }
        let next = worth(&other, door);
        if next.0 >= best.0 {
            (cells, best) = (other, next);
        }
    }
    let (_, safe, stuck) = best;
    if stuck > 0 || safe.len() < ENOUGH {
        println!("failed: {} and {stuck}", safe.len());
        return None;
    }
    // where the thief cannot get, there is stone
    for (cy, row) in cells.iter_mut().enumerate() {
        for (cx, cell) in row.iter_mut().enumerate() {
            if !safe.iter().any(|patch| (patch.0 / 4, patch.1 / 4) == (cx as i32, cy as i32)) {
                *cell = b'#';
            }
        }
    }
    let room: Vec<String> = cells.into_iter().map(|row| String::from_utf8(row).expect("made of letters")).collect();
    let (field, start) = (Field(&room), [door[0] as i32, door[1] as i32]);
    let mut traps: Vec<Vec<i32>> = vec![];
    for _ in 0..3000 {
        if traps.len() == TRAPS {
            break;
        }
        let Some(trap) = field.trap(&[SAW, SAW, SAW, RED_GUARD, RED_GUARD, BLUE_GUARD], luck) else { continue };
        let reached = way(&trap).iter().any(|point| safe.contains(&(point[0] / PATCH as i32, point[1] / PATCH as i32)));
        if reached && way(&trap).iter().all(|point| far(*point, start) > 300.0) && traps.iter().all(|other| far(at(other), at(&trap)) >= 256.0) {
            traps.push(trap);
        }
    }
    let alone = |place: [i32; 2]| traps.iter().flat_map(|trap| way(trap)).all(|point| far(point, place) >= 192.0);
    let boss = (0..500).filter_map(|_| field.trap(&[boss], luck)).find(|trap| (500.0..900.0).contains(&far(at(trap), start)) && alone(at(trap)))?;
    let mut spots = scatter(safe.into_iter().collect(), &traps, 150.0, luck);
    spots.retain(|spot| far(*spot, start) > 200.0);
    spots.sort_by(|one, two| far(*one, start).total_cmp(&far(*two, start)));
    Some(Realm { room, start, traps, boss, spots })
}
