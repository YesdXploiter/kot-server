//! Big events of the week: which one is on now, what it is paid with, the reward track and the championship.
//!
//! Days and order of events are from `docs/calendar.md`, numbers from `docs/events.md`. What is missing there is made up: reward growth with
//! thief level, length of the far stages, prizes of the middle groups. Championship places are shares: in the game a group has thousands of
//! thieves, we have tens.

pub mod joe;
pub mod maze;
pub mod realm;
pub mod tower;
pub mod vault;

use serde::{Deserialize, Serialize};

use super::bazaar::Ware;
use super::totem::REWARD_POTIONS;
use crate::clock::DAY;
use crate::luck;

/// In the order they usually go.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Tower,
    Joe,
    Realm,
    Maze,
    Vault,
}
pub const EVENTS: [Event; 5] = [Event::Tower, Event::Joe, Event::Realm, Event::Maze, Event::Vault];

/// Ready maps: Catacombs rooms from simple to hard and Mystic Realm maps. They are made by the `maps` program from `sim`.
#[derive(Deserialize)]
pub struct Maps {
    pub rooms: Vec<maze::Room>,
    pub realms: Vec<realm::Map>,
}

/// What entry is paid with: not an item but a counter inside the event, and it disappears together with it.
pub struct Spec {
    pub title: &'static str,
    /// The name of what is paid with.
    pub ticket: &'static str,
    /// How much entry costs.
    pub price: i64,
    /// The gift of each day.
    pub gift: i64,
    /// Whether they are found in other players' dungeons.
    pub raids: bool,
    /// Orbs per one missing.
    pub orbs: i64,
    /// The costume among the event's rewards.
    pub costume: &'static str,
}
/// Gifts give no more than this.
pub const MOST: i64 = 40;
/// What the game gives for watching an ad costs this many orbs here. The price is from the game itself: the hidden floor of the Vault Heist
/// is paid for with either an ad or this.
pub const AD: i64 = 10;

impl Event {
    pub fn spec(self) -> Spec {
        let spec = |title, ticket, price, gift, raids, orbs, costume| Spec { title, ticket, price, gift, raids, orbs, costume };
        match self {
            Event::Tower => spec("@STRING_COMMUNITY_COSTUME_2023_TITLE", "Amethysts", 10, 20, true, 10, "pve_tower"),
            Event::Joe => spec("@CARD_PICKER_ENTER_DEFAULT_POPUP_TITLE", "Tickets", 5, 10, true, 10, "pokermaster"),
            Event::Realm => spec("@MYSTIC_REALM_MAIN_TITLE", "Cursed Eyes", 10, 40, false, 10, "scientist"),
            Event::Maze => spec("@CATACOMBS_MAIN_TITLE", "Pickaxes", 10, 10, true, 10, "indiana"),
            Event::Vault => spec("@VAULT_HEIST_MAIN_TITLE", "Bombs", 5, 10, true, 5, "chestman"),
        }
    }

    /// Event name in saves and commands.
    pub fn id(self) -> &'static str {
        match self {
            Event::Tower => "tower",
            Event::Joe => "joe",
            Event::Realm => "realm",
            Event::Maze => "maze",
            Event::Vault => "vault",
        }
    }
    /// The unique gem from the prizes: in Joe's Game it is the white glove, in Mystic Realm the gold pouch, the rest are made up.
    fn unique(self) -> i64 {
        match self {
            Event::Joe => 54,
            Event::Realm => 55,
            Event::Tower => 2,
            _ => 16,
        }
    }
    pub fn named(id: &str) -> Option<Event> {
        EVENTS.into_iter().find(|event| event.id() == id)
    }
}

/// From which level players are invited to events.
pub const LEVEL: i64 = 5;
const WEEK: f64 = 7.0 * DAY;
const FIRST: f64 = 20_812.0 * DAY; // Friday, December 25, 2026: Mystic Realm started that day
const LONG: f64 = 3.0 * DAY;
const SHORT: f64 = 2.0 * DAY;
/// The short event starts on Tuesday, this much later than the long one.
const TUESDAY: f64 = 4.0 * DAY;

/// An event by the calendar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub event: Event,
    pub starts: f64,
    pub ends: f64,
}

fn turn(number: i64) -> Turn {
    let (week, short) = (number.div_euclid(2), number.rem_euclid(2) == 1);
    let starts = FIRST + week as f64 * WEEK + if short { TUESDAY } else { 0.0 };
    Turn { event: EVENTS[(number + 2).rem_euclid(5) as usize], starts, ends: starts + if short { SHORT } else { LONG } }
}
/// The latest one started and the one after it.
pub fn turns(moment: f64) -> (Turn, Turn) {
    let week = ((moment - FIRST) / WEEK).floor() as i64;
    let number = 2 * week + i64::from(moment >= FIRST + week as f64 * WEEK + TUESDAY);
    (turn(number), turn(number + 1))
}

/// Day number: there is one gift per day.
pub fn day(moment: f64) -> i64 {
    (moment / DAY).floor() as i64
}

const FOUND: f64 = 0.3; // how often tickets lie in another player's chest
/// How many tickets were found in another player's dungeon. `luckier`: how many times more often than usual.
pub fn found(event: Event, luckier: f64) -> i64 {
    if event.spec().raids && luck::chance(FOUND * luckier) { luck::between(1, 3) } else { 0 }
}

/// The reward for a thief of this level: numbers from videos were taken around the eighth, and at the forty-sixth there is twice as much gold.
pub fn grown(base: f64, level: i64) -> i64 {
    let count = base * (1.0 + (level - 8).max(0) as f64 / 30.0);
    let step = if count >= 300.0 { 100.0 } else { 1.0 };
    ((count / step).round() * step).max(1.0) as i64
}
pub fn colour() -> i64 {
    luck::between(1, 5)
}

// --- booster ---
/// Name, price and how much it adds in total to event points together with the previous steps. Each one also gives tickets.
pub const BOOSTERS: [(&str, i64, f64); 3] = [("@OFFER_BOOSTER_NORMAL_TITLE", 150, 0.2), ("@OFFER_BOOSTER_SPECIAL_TITLE", 200, 0.5), ("@OFFER_BOOSTER_EXQUISITE_TITLE", 300, 1.0)];
pub const BOOSTER_TICKETS: i64 = 10;
/// The bonus from this many bought steps.
pub fn boost(steps: usize) -> f64 {
    steps.checked_sub(1).map_or(0.0, |last| BOOSTERS[last].2)
}

// --- bar ------
/// How many points a stage needs, counting from zero. Far stages: in the Catacombs the twenty-eighth costs 2500.
pub fn stage(event: Event, number: i64) -> i64 {
    let (known, step): (&[i64], f64) = match event {
        Event::Joe => (&[240, 480, 960, 1600, 2400], 1.2),
        Event::Tower => (&[100, 150, 230, 350, 500], 1.2),
        _ => (&[50, 70, 100, 150], 1.13),
    };
    let past = number as usize + 1;
    let far = known[known.len() - 1] as f64 * step.powi(past.saturating_sub(known.len()) as i32);
    known.get(number as usize).copied().unwrap_or(((far / 10.0).round() * 10.0) as i64).min(if event == Event::Maze { 2500 } else { 10_000 })
}
/// Orbs lie in the middle of the track.
pub fn middle(event: Event, number: i64) -> (i64, Ware) {
    (stage(event, number) / 2, Ware::Orbs(3 + 2 * number.min(6)))
}

/// The main reward of a stage. The fixed part always drops, and from the rest a number of items drop, each with its own chance.
pub struct Chest {
    pub sure: Vec<Ware>,
    pub some: Vec<(f64, Ware)>,
    pub count: usize,
}
/// The costume chance grows with the stage (wiki).
const COSTUME: [f64; 9] = [0.0, 0.0, 0.05, 0.1, 0.2, 0.4, 0.65, 0.8, 0.85];

pub fn chest(event: Event, number: i64, level: i64) -> Chest {
    let better = 1.0 + 0.7 * number as f64;
    let gem = |base: f64| Ware::Gem { value: grown(base * better, level), colour: 1 + number % 5 };
    let potion = |count| move |name: &&str| Ware::Potion((*name).into(), count);
    if event == Event::Maze {
        let name = REWARD_POTIONS[number as usize % REWARD_POTIONS.len()];
        return Chest { sure: vec![potion(2 + (number / 2).min(3))(&name), gem(3000.0)], some: vec![], count: 0 };
    }
    let (base, count) = if event == Event::Joe { (7000.0, 4) } else { (1000.0, 5) };
    let mut some = vec![(1.0, gem(base)), (1.0, Ware::Gold(grown(14_000.0 * (1.0 + 0.3 * number as f64), level))), (1.0, Ware::Suns(40 + 20 * number.min(20)))];
    some.extend(REWARD_POTIONS.iter().map(potion(1 + number / 3)).map(|ware| (1.0, ware)));
    some.push((COSTUME[(number as usize).min(COSTUME.len() - 1)], Ware::Costume(event.spec().costume.into())));
    Chest { sure: vec![], some, count }
}

impl Chest {
    pub fn open(self) -> Vec<Ware> {
        let (mut wares, mut left): (_, Vec<Ware>) = (self.sure, self.some.into_iter().filter(|(chance, _)| luck::chance(*chance)).map(|(_, ware)| ware).collect());
        luck::shuffle(&mut left);
        left.sort_by_key(|ware| !matches!(ware, Ware::Costume(_)));
        wares.extend(left.into_iter().take(self.count));
        wares
    }
}

// --- champions ---
pub const GROUPS: usize = 6;
const FIRST_LEVELS: [i64; GROUPS] = [1, 11, 21, 31, 41, 61];
pub fn group(level: i64) -> usize {
    FIRST_LEVELS.iter().rposition(|first| level >= *first).unwrap_or(0)
}
pub fn levels(group: usize) -> (i64, i64) {
    (FIRST_LEVELS[group], FIRST_LEVELS.get(group + 1).map_or(super::LEVEL_MOST, |next| next - 1))
}

/// Gems for places: of the lowest and highest groups. Between them the prizes grow evenly, by the same factor from group to group. And what
/// share of participants each one reaches.
const PRIZES: [(f64, f64, f64); 8] = [
    (0.0, 91_000.0, 600_000.0), (0.03, 72_000.0, 550_000.0), (0.1, 60_000.0, 500_000.0), (0.25, 40_000.0, 400_000.0), (0.4, 30_000.0, 300_000.0), (0.6, 25_000.0, 200_000.0),
    (0.8, 20_000.0, 150_000.0), (1.0, 15_000.0, 100_000.0),
];
/// Suns and Supersuns go to the higher groups, and at the last places everyone gets gold.
const RICH: usize = 4;
const STRONG: [i64; 3] = [3, 2, 1];
const SUNS: [i64; 3] = [7500, 4500, 2500];
const GOLD: (f64, f64) = (10_000.0, 75_000.0);
const UNIQUES: [i64; 8] = [5, 5, 4, 4, 3, 2, 1, 1];

pub struct Prize {
    pub first: usize,
    pub last: usize,
    pub wares: Vec<Ware>,
}

pub fn prizes(event: Event, group: usize, thieves: usize) -> Vec<Prize> {
    let between = |young: f64, old: f64| (young * (old / young).powf(group as f64 / (GROUPS - 1) as f64) / 1000.0).round() as i64 * 1000;
    let mut first = 1;
    PRIZES.iter().enumerate().map(|(n, (share, young, old))| {
        let mut wares = vec![Ware::Gem { value: between(*young, *old), colour: 1 + n as i64 % 5 }];
        wares.extend(match n {
            0..=2 if group >= RICH => Some(Ware::Strong(STRONG[n])),
            3..=5 if group >= RICH => Some(Ware::Suns(SUNS[n - 3])),
            6.. => Some(Ware::Gold(between(GOLD.0, GOLD.1))),
            _ => None,
        });
        if group >= RICH {
            wares.push(Ware::Unique(event.unique(), UNIQUES[n]));
        }
        let last = ((thieves as f64 * share).ceil() as usize).max(first);
        let prize = Prize { first, last, wares };
        first = last + 1;
        prize
    }).collect()
}
