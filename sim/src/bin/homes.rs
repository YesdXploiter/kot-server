//! Dungeons of `content/homes.json`: draws the rooms and places traps in them.
//!
//!     cargo run --release -p sim --bin homes -- rooms 60    draw new rooms until there are this many
//!     cargo run --release -p sim --bin homes                find trap sets for dungeons that have none or unsuitable ones
//!     cargo run --release -p sim --bin homes -- levels      new way for solo levels where the old one falls short or crystals are off it
//!
//! A layout the game does not allow is dropped, and one that can no longer be completed along the recorded way gets a new way. Results are
//! written at once, so the program can be stopped and resumed later.

use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use rand::Rng;
use rand::rngs::ThreadRng;
use rand::seq::{IndexedRandom, IteratorRandom};
use serde::{Deserialize, Serialize};
use sim::{CRYSTAL, DOOR, Designer, Dungeon, Graded, Home, SAW, SHARES, SWITCH, TOTEM, TRAPS_IN_HOUSE, allowed, goes_with, on_way, rate, retrace};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

/// How hard the sets are that a dungeon comes to its owner with: simple and master. If none are found, we take the closest ones.
const SETS: [Range<f64>; 2] = [3.0..4.5, 4.5..6.5];
/// The master set is at least this much harder than the simple one.
const HARDER: f64 = 0.7;
/// The other layouts of a set differ in difficulty by at least this much.
const STEP: f64 = 0.8;
/// This many seconds we search for a dungeon's sets, and as many if there is already a pair and we only want difficulty closer to the needed
/// one. There are few workers, so that the computer can still be used.
const PATIENCE: u64 = 120;
const POLISH: u64 = 30;
const WORKERS: usize = 2;
/// How often, instead of new traps, we improve the most suitable of the found layouts: move one trap onto its easiest way.
const IMPROVE: f64 = 0.6;
fn main() -> Outcome<()> {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../content");
    let words: Vec<String> = std::env::args().skip(1).collect();
    match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => homes(&content.join("homes.json")),
        ["rooms", count] => rooms(&content.join("homes.json"), count.parse()?),
        ["levels"] => levels(&content.join("levels.json")),
        _ => Err("homes, homes rooms 60 or homes levels".into()),
    }
}

// --- rooms ------------------------------------------------------------------------------------------------------------
const WIDE: usize = 7;
const HIGH: usize = 4;
const CELL: i32 = 128;
/// The door and the chest stand on the floor of their cell.
const DOOR_AT: [i32; 2] = [64, 114];
const TOTEM_AT: [i32; 2] = [64, 99];
/// How many cells are walls, and how far the chest is from the door, in cells.
const WALLS: Range<usize> = 4..15;
const FAR: usize = 4;
/// One room in this many has a gravity switch.
const SWITCHED: u32 = 8;
/// A new room differs from every other one by at least this many cells.
const UNLIKE: usize = 5;

type Cells = [[bool; WIDE]; HIGH];

fn rooms(path: &Path, count: usize) -> Outcome<()> {
    let mut all: Vec<Home> = std::fs::read_to_string(path).ok().map(|text| serde_json::from_str(&text)).transpose()?.unwrap_or_default();
    let mut luck = rand::rng();
    while all.len() < count {
        let Some(bare) = draw(&mut luck).filter(|bare| all.iter().all(|home| unlike(&home.bare.room, &bare.room) >= UNLIKE)) else { continue };
        // The owner needs a way without traps, and it must not be a couple of steps
        if Designer::new(&bare).is_none() || rate(&bare).is_none_or(|rating| rating.way.len() < 3) {
            continue;
        }
        let number = (2..).find(|number| all.iter().all(|home| home.number != *number)).expect("numbers never run out");
        println!("{number}\n{}", bare.room.join("\n"));
        all.push(Home { number, bare, sets: vec![] });
        save(path, &all)?;
    }
    Ok(())
}

fn unlike(one: &[String], two: &[String]) -> usize {
    one.iter().zip(two).flat_map(|(a, b)| a.bytes().zip(b.bytes())).filter(|(a, b)| a != b).count()
}

/// Walls are drawn in strokes. All the free cells are connected, and the chest is far from the door.
fn draw(luck: &mut ThreadRng) -> Option<Dungeon> {
    let mut wall: Cells = [[false; WIDE]; HIGH];
    for _ in 0..luck.random_range(2..7) {
        let (mut x, mut y, flat) = (luck.random_range(0..WIDE), luck.random_range(0..HIGH), luck.random_bool(0.6));
        for _ in 0..luck.random_range(1..=if flat { 4 } else { 3 }) {
            wall[y][x] = true;
            if flat { x = (x + 1).min(WIDE - 1) } else { y = (y + 1).min(HIGH - 1) }
        }
    }
    let count = wall.iter().flatten().filter(|cell| **cell).count();
    let stands: Vec<(usize, usize)> = cells().filter(|(x, y)| !wall[*y][*x] && (*y == HIGH - 1 || wall[*y + 1][*x])).collect();
    let door = *stands.choose(luck)?;
    let steps = walk(&wall, door);
    if !WALLS.contains(&count) || steps.iter().flatten().flatten().count() != WIDE * HIGH - count {
        return None;
    }
    let totem = *stands.iter().filter(|(x, y)| steps[*y][*x].is_some_and(|steps| steps >= FAR)).choose(luck)?;
    let thing = |kind: i32, (x, y): (usize, usize), [dx, dy]: [i32; 2]| vec![kind, x as i32 * CELL + dx, y as i32 * CELL + dy];
    let mut objects = vec![thing(DOOR, door, DOOR_AT), thing(TOTEM, totem, TOTEM_AT)];
    if luck.random_ratio(1, SWITCHED) {
        let free = cells().filter(|cell| !wall[cell.1][cell.0] && ![door, totem].contains(cell)).choose(luck)?;
        objects.push(thing(SWITCH, free, [CELL / 2; 2]));
    }
    let room = wall.map(|row| row.map(|cell| if cell { '#' } else { '.' }).iter().collect()).to_vec();
    Some(Dungeon { room, objects, way: Vec::new() })
}

fn cells() -> impl Iterator<Item = (usize, usize)> {
    (0..HIGH).flat_map(|y| (0..WIDE).map(move |x| (x, y)))
}

/// How many cells each free cell is from the first one.
fn walk(wall: &Cells, first: (usize, usize)) -> [[Option<usize>; WIDE]; HIGH] {
    let (mut steps, mut queue) = ([[None; WIDE]; HIGH], VecDeque::from([(first, 0)]));
    while let Some(((x, y), far)) = queue.pop_front() {
        if x < WIDE && y < HIGH && !wall[y][x] && steps[y][x].is_none() {
            steps[y][x] = Some(far);
            queue.extend([(x + 1, y), (x.wrapping_sub(1), y), (x, y + 1), (x, y.wrapping_sub(1))].map(|next| (next, far + 1)));
        }
    }
    steps
}

// --- traps ------------------------------------------------------------------------------------------------------------
fn homes(path: &Path) -> Outcome<()> {
    let all: Vec<Home> = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let (next, count, all) = (AtomicUsize::new(0), all.len(), Mutex::new(all));
    let lock = || all.lock().expect("workers don't panic");
    let work = || {
        while let Some(n) = Some(next.fetch_add(1, Ordering::Relaxed)).filter(|n| *n < count) {
            let (now, home) = (Instant::now(), lock()[n].clone());
            let mut designer = Designer::new(&home.bare).expect("an empty dungeon can be beaten");
            let others = lock().clone(); // on its own line: in the call it would hold the lock to the end
            let sets = furnish(&home, &mut designer, &others);
            let found: Vec<String> = sets.iter().map(|plans| format!("{:?} {:.1?}", kinds(&plans[0].dungeon).collect::<Vec<_>>(), plans.iter().map(|plan| plan.difficulty).collect::<Vec<_>>())).collect();
            println!("dungeon {}: {}, {:.0} s", home.number, if found.is_empty() { "failed".into() } else { found.join(" and ") }, now.elapsed().as_secs_f64());
            let mut all = lock();
            all[n].sets = sets;
            save(path, &all).expect("the table can be written");
        }
    };
    std::thread::scope(|scope| (0..WORKERS).for_each(|_| drop(scope.spawn(work))));
    let all = all.into_inner()?;
    let short: Vec<usize> = all.iter().filter(|home| home.sets.len() < SETS.len()).map(|home| home.number).collect();
    println!("dungeons {}, layouts {}, without sets {short:?}", all.len(), plans(&all).count());
    Ok(())
}

/// Everything found for a dungeon: traps -> their layouts.
type Pool = BTreeMap<Vec<i32>, Vec<Graded>>;

/// The simple set and the master set, each in several layouts. The first has the most suitable difficulty. Empty if it did not work out.
/// What the dungeon already has is not re-evaluated: if the rules changed, remove the old sets first.
fn furnish(home: &Home, designer: &mut Designer, all: &[Home]) -> Vec<Vec<Graded>> {
    let (begin, mut luck, mut pool) = (Instant::now(), rand::rng(), Pool::new());
    for plan in home.sets.iter().flatten().filter(|plan| allowed(&plan.dungeon) && on_way(&plan.dungeon)) {
        pool.entry(sorted(&plan.dungeon)).or_default().push(plan.clone());
    }
    loop {
        let best = pair(&pool);
        let simple = pool.values().flatten().any(|plan| plan.difficulty >= SETS[0].start);
        let lack = best.as_ref().map_or(Some(SETS[usize::from(simple)].clone()), |best| best.lack.clone());
        let patience = if best.is_some() { POLISH } else { PATIENCE };
        let Some(lack) = lack.filter(|_| begin.elapsed().as_secs() < patience) else {
            return best.map_or_else(Vec::new, |best| best.sets.map(|(traps, difficulty)| variants(&pool[&traps], difficulty)).into());
        };
        // A layout gets harder when its easy way is closed, while an easier one is only ever a different one
        let near = pool.values().flatten().filter(|plan| plan.difficulty < lack.start).max_by(|a, b| a.difficulty.total_cmp(&b.difficulty));
        let made = match near.filter(|_| luck.random_bool(IMPROVE)) {
            // We swap one trap for another, otherwise there will be no pair of two different sets
            Some(Graded { dungeon, .. }) => {
                let moved = dungeon.traps().choose(&mut luck).expect("there are three traps");
                let rest = dungeon.traps().filter(|n| *n != moved).map(|n| dungeon.objects[n][0]).collect();
                let kind = choose(home, all, rest, &mut luck)[TRAPS_IN_HOUSE - 1];
                designer.harden(dungeon, moved, kind, &mut luck)
            }
            None => designer.arrange(&choose(home, all, vec![], &mut luck), &mut luck),
        };
        if let Some(plan) = made {
            pool.entry(sorted(&plan.dungeon)).or_default().push(plan);
        }
    }
}

fn sorted(dungeon: &Dungeon) -> Vec<i32> {
    let mut traps: Vec<i32> = kinds(dungeon).collect();
    traps.sort_unstable();
    traps
}

/// The simple set and the master set: traps and difficulty. `lack` is the difficulty that was missing.
struct Pair {
    sets: [(Vec<i32>, f64); 2],
    lack: Option<Range<f64>>,
}

/// The most suitable pair of different sets where the master one is at least `HARDER` harder.
fn pair(pool: &Pool) -> Option<Pair> {
    let miss = |wanted: &Range<f64>, difficulty: f64| (wanted.start - difficulty).max(difficulty - wanted.end).max(0.0);
    let plans = || pool.iter().flat_map(|(traps, plans)| plans.iter().map(move |plan| (traps, plan.difficulty)));
    let pairs = plans().flat_map(|simple| plans().filter(move |master| master.0 != simple.0 && master.1 >= simple.1 + HARDER).map(move |master| [simple, master]));
    let missed = |[simple, master]: &[(&Vec<i32>, f64); 2]| [miss(&SETS[0], simple.1), miss(&SETS[1], master.1)];
    let best = pairs.min_by(|a, b| missed(a).iter().sum::<f64>().total_cmp(&missed(b).iter().sum()))?;
    let lack = missed(&best).iter().position(|miss| *miss > 0.0).map(|set| SETS[set].clone());
    Some(Pair { sets: best.map(|(traps, difficulty)| (traps.clone(), difficulty)), lack })
}

/// A layout of this difficulty, followed by those noticeably different from it and from each other.
fn variants(plans: &[Graded], first: f64) -> Vec<Graded> {
    let mut out: Vec<Graded> = Vec::new();
    let mut plans: Vec<&Graded> = plans.iter().collect();
    plans.sort_by(|a, b| (a.difficulty - first).abs().total_cmp(&(b.difficulty - first).abs()));
    for plan in plans {
        if out.iter().all(|other| (plan.difficulty - other.difficulty).abs() >= STEP) {
            out.push(plan.clone());
        }
    }
    out
}

fn plans(all: &[Home]) -> impl Iterator<Item = &Graded> {
    all.iter().flat_map(|home| home.sets.iter().flatten())
}

/// Adds other traps to these to make three: more often those the table has fewer of than needed.
fn choose(home: &Home, all: &[Home], mut chosen: Vec<i32>, luck: &mut ThreadRng) -> Vec<i32> {
    let stand: Vec<i32> = all.iter().flat_map(|home| home.sets.iter().flat_map(|set| kinds(&set[0].dungeon))).collect();
    let share = |kind: i32| 100.0 * stand.iter().filter(|other| **other == kind).count() as f64 / stand.len().max(1) as f64;
    while chosen.len() < TRAPS_IN_HOUSE {
        let free: Vec<(i32, f64)> = SHARES.into_iter().filter(|(kind, _)| goes_with(&home.bare, &chosen, *kind)).collect();
        let weight = |(kind, part): &(i32, f64)| part * (part / (share(*kind) + 1.0));
        chosen.push(free.choose_weighted(luck, weight).expect("there is always a saw").0);
    }
    chosen
}

fn kinds(home: &Dungeon) -> impl Iterator<Item = i32> {
    home.traps().map(|n| home.objects[n][0])
}

// --- solo levels ------------------------------------------------------------------------------------------------------
/// Everything except the way and the crystals stays as it is.
#[derive(Serialize, Deserialize)]
struct Level {
    room: Vec<String>,
    door: [i32; 2],
    totem: [i32; 2],
    saws: Vec<[i32; 2]>,
    traps: Vec<Vec<i32>>,
    crystals: Vec<[i32; 2]>,
    way: Vec<i32>,
}

impl Level {
    fn dungeon(&self) -> Dungeon {
        let named = |kind: i32, [x, y]: &[i32; 2]| vec![kind, *x, *y];
        let ends = [named(DOOR, &self.door), named(TOTEM, &self.totem)];
        let saws = self.saws.iter().map(|at| named(SAW, at));
        let crystals = self.crystals.iter().map(|at| named(CRYSTAL, at));
        Dungeon { room: self.room.clone(), objects: ends.into_iter().chain(saws).chain(self.traps.iter().cloned()).chain(crystals).collect(), way: self.way.clone() }
    }
}

fn levels(path: &Path) -> Outcome<()> {
    let mut all: Vec<Level> = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    for (n, level) in all.iter_mut().enumerate() {
        let place = level.dungeon();
        if on_way(&place) {
            continue;
        }
        let made = retrace(&place);
        println!("level {}: {}", n + 1, made.as_ref().map_or("failed".into(), |made| format!("{:?}", made.way)));
        if let Some(made) = made {
            level.crystals = made.objects.iter().filter(|thing| thing[0] == CRYSTAL).map(|thing| [thing[1], thing[2]]).collect();
            level.way = made.way;
        }
    }
    save(path, &all)
}

/// One line per entry.
fn save<T: Serialize>(path: &Path, all: &[T]) -> Outcome<()> {
    let rows: Result<Vec<String>, _> = all.iter().map(serde_json::to_string).collect();
    Ok(std::fs::write(path, format!("[\n{}\n]\n", rows?.join(",\n")))?)
}
