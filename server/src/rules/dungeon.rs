//! Dungeons as game messages, and the tutorial places.

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Deserialize;
use sim::{BLUE_GUARD, Dungeon, ELECTRO, FLAME, GUN, Graded, HOPBLOB, HOUND, Home, RED_GUARD, RICOCHET, WARDER};

use super::{raid, rules, totem};
use crate::luck;
use crate::msg;
use crate::proto::{self, Msg};

// Kinds of objects on the map
pub const DOOR: i64 = 1;
pub const TOTEM: i64 = 2;
pub const WALL: i64 = 3;
pub const SAW: i64 = 8;
pub const SKULL: i64 = 17;
pub const CRYSTAL: i64 = 18;

const LOOK: i64 = 1; // the "Cave" skin; the owner's dungeon is dressed by `game::skins`

#[derive(Deserialize)]
pub struct Lessons {
    /// Dungeons to start with. The editor lesson asks to put the last trap back, and the route is how another thief runs in the theft scene.
    pub homes: Vec<Dungeon>,
    /// Numbers of the dungeons to move to right after the tutorial.
    pub second: Vec<usize>,
    pub rival: Dungeon,
    pub thief: Dungeon,
}

pub const RIVAL: &str = "rival1"; // the first rival from the tutorial
pub const THIEF: &str = "thief1"; // the thief from the tutorial
pub const THIEF_NAME: &str = "Shady95"; // a game character: the game has the TUTORIAL_SHADY95_STEAL event
pub const THIEF_THRONE: &str = "outfit_white_shadow";
pub const THIEF_COSTUME: &str = "white_shadow";
pub const THIEF_GEM: (i64, i64) = (50, totem::YELLOW); // his own gem

/// Where a trap faces: we use degrees (0 left, 90 up, 180 right, 270 down), while the game expects an index in this list and treats any
/// unknown one as zero.
const TURNS: [i32; 8] = [0, 90, 180, 270, 45, 135, 225, 315];

/// Which message fields hold the trap's numbers that follow its position: 10 is rotation or side, 11 and 12 the offset.
fn extras(kind: i32) -> &'static [u32] {
    match kind {
        GUN | FLAME | ELECTRO | HOUND | RICOCHET | HOPBLOB => &[10],
        RED_GUARD | BLUE_GUARD => &[11, 12],
        WARDER => &[10, 11, 12],
        _ => &[],
    }
}

/// Its rotation is an index in the list, not degrees.
fn numbered(kind: i32) -> bool {
    [GUN, FLAME, ELECTRO, HOUND, WARDER].contains(&kind)
}

/// A dungeon: objects `{1 kind, 2 x, 3 y, 4 number}` and trap numbers.
pub fn message(place: &Dungeon) -> Msg {
    let mut things = Vec::new();
    for spec in &place.objects {
        let at = |n: usize| i64::from(spec.get(n).copied().unwrap_or(0));
        let mut thing = msg! { 1 => at(0), 2 => at(1), 3 => at(2), 4 => things.len() };
        for (n, field) in (3..).zip(extras(spec[0])) {
            let turn = || TURNS.iter().position(|turn| i64::from(*turn) == at(n)).unwrap_or(0) as i64;
            thing.set(*field, if *field == 10 && numbered(spec[0]) { turn() } else { at(n) });
        }
        things.push(thing);
    }
    for (y, row) in place.room.iter().enumerate() {
        for x in row.bytes().enumerate().filter(|(_, cell)| *cell == b'#').map(|(x, _)| x) {
            things.push(msg! { 1 => WALL, 2 => 128 * x, 3 => 128 * y, 4 => things.len() });
        }
    }
    msg! { 1 => things, 3 => LOOK }
}

/// A dungeon for writing to disk.
pub fn pack(message: &Msg) -> String {
    let bytes = proto::encode("Dungeon", message).unwrap_or_default();
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn unpack(text: &str) -> Msg {
    let bytes: Vec<u8> = (0..text.len() / 2).filter_map(|n| u8::from_str_radix(text.get(2 * n..2 * n + 2)?, 16).ok()).collect();
    proto::decode("Dungeon", &bytes).unwrap_or_default()
}

/// Back: from a message into a place for the simulator. Skulls are not needed. We send walls as objects, the game as a number: a bit per cell.
pub fn parse(message: &Msg) -> Dungeon {
    let (walls, mut objects) = (message.int(5).unwrap_or(0), Vec::new());
    let mut room: Vec<Vec<u8>> = (0..4).map(|y| (0..7).map(|x| if walls >> (7 * y + x) & 1 == 1 { b'#' } else { b'.' }).collect()).collect();
    for thing in message.msgs(1) {
        let at = |field| thing.int(field).unwrap_or(0) as i32;
        match thing.int(1).unwrap_or(1) {
            WALL => {
                if let Some(cell) = room.get_mut((at(3) / 128).max(0) as usize).and_then(|row| row.get_mut((at(2) / 128).max(0) as usize)) {
                    *cell = b'#';
                }
            }
            SKULL => {}
            kind => {
                let kind = kind as i32;
                let more = |field: &u32| if *field == 10 && numbered(kind) { TURNS.get(at(10) as usize).copied().unwrap_or(0) } else { at(*field) };
                objects.push([kind, at(2), at(3)].into_iter().chain(extras(kind).iter().map(more)).collect());
            }
        }
    }
    Dungeon { room: room.into_iter().map(|row| String::from_utf8(row).unwrap_or_default()).collect(), objects, way: vec![] }
}

/// Levels of other players' traps: one entry for each kind that is placed in the dungeon. The game expects no others.
pub fn trap_levels(objects: &[Vec<i32>], level: impl Fn(i64) -> i64) -> Vec<Msg> {
    rules().traps.iter().filter(|trap| objects.iter().any(|spec| i64::from(spec[0]) == trap.kind))
        .map(|trap| msg! { 1 => trap.kind, 3 => level(trap.kind) }).collect()
}

/// A gem: 1 rating, 2 cell number from zero (totem sockets come right after the cells), 3 burning in a ritual, 4 colour.
/// 1 and 2 must not be mixed up: the game looks up the spot on screen by the cell number and crashes if there is none.
pub fn gem(slot: i64, value: i64, colour: i64, burning: bool) -> Msg {
    msg! { 1 => value, 2 => slot, 3 => burning, 4 => colour }
}

/// The dungeon that was entered: 2 gold, 4 door, 5 dungeon, 13 gems, 16 sockets, 17 chance to steal, 20 trap levels,
/// 21 dungeon number. The game draws the totem by it: if the drawn one has fewer slots than there are gems, the loot window crashes.
pub struct Place<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub level: i64,
    pub gold: i64,
    pub door: i64,
    pub dungeon: Msg,
    pub gems: Vec<Msg>,
    pub sockets: i64,
    pub index: i64,
    pub chance: f64,
    pub traps: Vec<Msg>,
}

impl Place<'_> {
    pub fn message(self) -> Msg {
        msg! { 1 => self.id, 2 => self.gold, 4 => self.door, 5 => self.dungeon, 6 => false, 7 => self.name, 10 => self.level,
               13 => self.gems, 16 => self.sockets, 17 => self.chance, 20 => self.traps, 21 => self.index, 22 => 0, 25 => false }
    }
}

/// The tutorial rival.
pub fn lesson_rival() -> Msg {
    let place = &rules().lessons.rival;
    Place { id: RIVAL, name: "Rival", level: 3, gold: 5000, door: 0, dungeon: message(place),
            gems: vec![gem(0, 100, totem::YELLOW, false)], sockets: 1, index: 0, chance: raid::STEAL_CHANCE,
            traps: trap_levels(&place.objects, |_| 0) }.message()
}

/// Dungeon of the tutorial thief, where the stolen gem lies. No gold, second-level saws.
pub fn lesson_thief(value: i64, colour: i64, chance: f64) -> Msg {
    let place = &rules().lessons.thief;
    Place { id: THIEF, name: THIEF_NAME, level: 1, gold: 0, door: 0, dungeon: message(place),
            gems: vec![gem(0, value, colour, false)], sockets: 1, index: 0, chance, traps: trap_levels(&place.objects, |_| 1) }.message()
}
pub const LESSON_THIEF_CHANCE: f64 = 0.3; // on the wheel, as in the original

/// All layouts from the dungeon table: the dungeon, the set number and how the traps stand in it.
pub fn plans() -> impl Iterator<Item = (&'static Home, i64, &'static Graded)> {
    rules().homes.iter().flat_map(|home| (1..).zip(&home.sets).flat_map(move |(set, plans)| plans.iter().map(move |plan| (home, set, plan))))
}

/// Difficulty of a layout, if it is from our table.
pub fn difficulty(place: &Dungeon) -> Option<f64> {
    let same = |plan: &Dungeon| plan.room == place.room && place.objects.iter().filter(|thing| i64::from(thing[0]) != CRYSTAL).eq(&plan.objects);
    plans().find(|(_, _, plan)| same(&plan.dungeon)).map(|(_, _, plan)| plan.difficulty)
}

/// An object kind that doesn't exist: a removed trap is replaced with it so that the numbers of the others don't shift.
pub const NOTHING: i32 = 0;

pub const ROOMS_REMEMBERED: usize = 3; // this many latest rooms won't come up when moving

/// The dungeon with this number: one entry per ready trap set, as in an account. `FIRST` is not in the table.
pub fn place(number: usize) -> Option<Vec<Dungeon>> {
    let rules = rules();
    if number == FIRST { Some(start(&rules.lessons.homes[0])) } else { rules.homes.iter().find(|home| home.number == number).map(sets) }
}
/// Any of the starting dungeons.
const FIRST: usize = 1;

/// The dungeon a newcomer starts with.
pub fn first_home() -> Vec<Dungeon> {
    start(luck::pick(&rules().lessons.homes).expect("there are first dungeons"))
}
fn start(home: &Dungeon) -> Vec<Dungeon> {
    vec![home.clone(); totem::READY_SETS]
}
pub fn second_home() -> Vec<Dungeon> {
    place(*luck::pick(&rules().lessons.second).expect("there are second dungeons")).expect("they are in the table")
}

pub fn numbers() -> impl Iterator<Item = usize> {
    std::iter::once(FIRST).chain(rules().homes.iter().map(|home| home.number))
}

pub fn sets(home: &Home) -> Vec<Dungeon> {
    home.sets.iter().map(|plans| plans[0].dungeon.clone()).collect()
}

/// The dungeon number. None if such a dungeon is no longer built.
pub fn number(home: &[Dungeon]) -> Option<usize> {
    let rules = rules();
    let Some(own) = home.first() else { return Some(FIRST) };
    let known = rules.homes.iter().find(|home| home.bare.room == own.room && own.objects.starts_with(&home.bare.objects)).map(|home| home.number);
    known.or(rules.lessons.homes.iter().any(|home| home.room == own.room).then_some(FIRST))
}

/// Where to move: a random place, but not one with a room that was there recently.
pub fn random_home(rooms: &[Vec<String>]) -> Vec<Dungeon> {
    let fresh: Vec<&Home> = rules().homes.iter().filter(|home| !rooms.contains(&home.bare.room)).collect();
    sets(luck::pick(&fresh).expect("there are more dungeons than we remember"))
}

/// The dungeon through a thief's eyes: crystals lie on the owner's route. There are none if the route is unknown or has no place for them.
pub fn crystals(home: &Msg, way: &[i64]) -> Msg {
    let mut things: Vec<Msg> = home.msgs(1).cloned().collect();
    for spot in laid(home, way) {
        things.push(msg! { 1 => CRYSTAL, 2 => spot[1], 3 => spot[2], 4 => things.len() });
    }
    home.clone().with(1, things)
}

/// Searching for crystal spots takes long, and the same dungeon is often visited, so found ones are remembered.
fn laid(home: &Msg, way: &[i64]) -> Vec<Vec<i32>> {
    static KNOWN: Mutex<BTreeMap<String, Vec<Vec<i32>>>> = Mutex::new(BTreeMap::new());
    let key = format!("{}{way:?}", pack(home));
    if let Some(spots) = KNOWN.lock().expect("nobody panics").get(&key) {
        return spots.clone();
    }
    let place = Dungeon { way: way.iter().map(|pause| *pause as i32).collect(), ..parse(home) };
    let spots = sim::scatter(&place, sim::CRYSTALS).unwrap_or_default();
    let mut known = KNOWN.lock().expect("nobody panics");
    if known.len() >= HOMES_KNOWN {
        known.clear();
    }
    known.insert(key, spots.clone());
    spots
}
const HOMES_KNOWN: usize = 1000;

pub fn skulls(places: &[(i64, i64)], first: usize) -> Vec<Msg> {
    places.iter().enumerate().map(|(n, (x, y))| msg! { 1 => SKULL, 2 => *x, 3 => *y, 4 => first + n }).collect()
}
