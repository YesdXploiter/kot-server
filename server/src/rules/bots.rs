//! Bots: how many there are and how often they act. All numbers are made up.

use serde::Deserialize;

use super::rules;
use crate::clock::HOUR;
use crate::luck;

pub const CROWD: usize = 100; // how many bots live in the world unless the server owner decided otherwise
pub const EXTRA: usize = 50; // how many there can be on top of that; after that the forgotten ones leave
pub const RAIDS_ON_PEOPLE: f64 = 0.05; // the probability that a bot ready to raid picks a real player
/// Share of raids on those we don't store: otherwise a hundred bots would rob each other more often than thousands of players do.
pub const RAIDS_OUTSIDE: f64 = 0.88;
pub const STRANGER_GEM: (f64, f64) = (0.001, 0.01); // a stranger's gem is a share of the league goal. Over a season about a tenth of the goal adds up
pub const GRUDGES: usize = 6; // a bot stays angry for this many latest raids
pub const FRIENDS: usize = 6; // a bot looks for this many friends on its own
pub const SOCIABLE: f64 = 0.1; // the probability per visit of inviting someone else
/// Guilds: how many bots there are per guild, how often a bot without a guild joins one, leaves its own and writes in the chat.
pub const GUILD_FOR: usize = 15;
pub const GUILD_SIZE: (i64, i64) = (6, 12);
pub const JOINS: f64 = 0.3;
pub const LEAVES: f64 = 0.002;
pub const TALKS: f64 = 0.03;
pub const TREASURE: i64 = 10_000; // doesn't take cheaper gems to the Treasure Hall
pub const HELPS: f64 = 0.25; // the probability per visit of trying to retrieve a friend's gem
pub const MAZE: f64 = 0.3; // with this probability an unskilled bot takes the second and third star in the maze
pub const PAUSE: f64 = 0.04; // how often a thief gets distracted in the middle of a raid
pub const SHIELD_PRICE: i64 = 40; // orbs for a day-long shield
pub const REHEARSED: usize = 24; // we keep this many runs through a real player's dungeon ready
pub const REHEARSED_AT_ONCE: usize = 4;
pub const ORDER_ROUNDS: i64 = 6; // how many times to try an ordered raid
/// Where bots have the game from and how often.
const PLATFORMS: [(&str, f64); 4] = [("google", 0.62), ("apple", 0.33), ("amazon", 0.03), ("windows", 0.02)];
pub const POTION: f64 = 0.25; // how often a bot drinks a potion before a raid, if it has one

/// Fatigue and learning, in hours of play and rest: after this much in the game all stamina is gone, after this much without the game it
/// comes back, and in this much play a bot covers two thirds of the way to its ceiling.
pub const ENDURANCE: f64 = 0.75;
pub const REST: f64 = 5.0;
pub const LEARNING: f64 = 20.0;
pub const TIRED: f64 = 0.55; // this share of skill remains with no stamina at all
/// Skill ceiling: mean and spread, the lowest and the highest. Nobody is invulnerable.
pub const PEAK: (f64, f64) = (0.6, 0.17);
pub const PEAK_LIMITS: (f64, f64) = (0.2, 0.92);
pub const SWING: (f64, f64) = (0.03, 0.15);
/// What share of the ceiling a bot has reached by this level.
pub fn learnt(level: i64) -> f64 {
    (0.35 + 0.045 * level as f64).min(0.9)
}

/// How hard a dungeon the owner can handle: weaker than `WEAK` and they rebuild it, the bigger the difference, the more eagerly.
pub fn builds(skill: f64) -> f64 {
    1.5 + 6.0 * skill
}
pub const WEAK: f64 = 0.7;
/// A new bot's dungeon: how much easier or harder than the owner's skill it can be, and how many best-fitting layouts we choose from.
pub const TASTE: (f64, f64) = (-1.5, 0.8);
pub const CHOICE: usize = 40;
pub const BUILDS_IN_RITUAL: f64 = 0.25; // the probability of starting a trap upgrade while gems are burning
pub const CLAIMS: f64 = 0.8; // the probability of taking a Bazaar item
pub const RACES: f64 = 0.04; // the probability per visit of starting a Thieves Racing on its own
/// Thieves Racing. Those who rob less than the first number a day play as usual, above the second they go all out for the prize.
pub const EASY_GOING: (f64, f64) = (4.0, 16.0);
pub const RACE_VISITS: f64 = 4.0; // how many times more often the most persistent ones visit while the goal is not reached
pub const RACE_DEEDS: f64 = 3.0; // and they do this many times more raids, contributions or retrievals per visit, depending on the goal
pub const RACE_CALL: f64 = 0.5 * HOUR; // how soon on average a thief gets down to a race that has started
pub const RACE_SOON: f64 = 6.0 * HOUR; // those who were going to visit later are not invited to the race
pub const REPAINTS: f64 = 0.15; // and changes the dungeon skin
pub const REBUILDS: f64 = 0.15;
pub const STUBBORN: f64 = 0.6; // the probability of trying to beat their own dungeon again after a failure

/// How many times a bot dies on average: a newcomer in a hard dungeon a couple of times, a master almost never.
pub fn deaths(skill: f64, difficulty: f64) -> f64 {
    0.05 + 1.4 * (difficulty / 4.0).powi(3).min(4.0) * (1.0 - skill).max(0.0).powf(1.7)
}
/// Big events: Catacombs difficulty at the start and the increase with each checkpoint, Mystic Realm difficulty, and how many samples an
/// unskilled thief collects there per minute and how much more the best one does.
pub const CATACOMBS: (f64, f64) = (2.5, 0.22);
pub const REALM: f64 = 3.5;
pub const SAMPLES: (f64, f64) = (4.0, 14.0);
pub const FAIRS: f64 = 0.8; // the probability per visit of going to a big event
pub const GIVE_UP: f64 = 0.12; // the probability that a bot drops the raid after a death

#[derive(Deserialize)]
pub struct Names {
    pub whole: Vec<String>,
    pub pairs: Vec<Pairs>,
    pub guilds: Vec<String>,
    /// What bots write in the guild chat.
    pub talk: Vec<String>,
}

#[derive(Deserialize)]
pub struct Pairs {
    pub first: Vec<String>,
    pub second: Vec<String>,
}

pub fn platform() -> &'static str {
    PLATFORMS[luck::weighted(&PLATFORMS.map(|(_, share)| share))].0
}

/// An invented name: one word or two, sometimes with a number. There are no real players among them.
pub fn name() -> String {
    let words = &rules().names.pairs[luck::below(rules().names.pairs.len())];
    let one = |list: &[String]| list[luck::below(list.len())].clone();
    let name = if luck::chance(1.0 / 3.0) { format!("{} {}", one(&words.first), one(&words.second)) } else { one(&words.second) };
    if luck::chance(0.6) {
        return name;
    }
    let number = if luck::chance(0.5) { luck::between(1, 99) } else { luck::between(1990, 2012) };
    format!("{name}{}{number}", ["", " ", "_"][luck::below(3)])
}
