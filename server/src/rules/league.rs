//! Leagues: season, goals and rewards.

use rand::{Rng, SeedableRng};
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use serde::Deserialize;

use super::rules;
use crate::clock::{DAY, HOUR};

const DAYS: f64 = 3.0; // a season lasts three days (wiki) and ends at 01:00 UTC, as in the original
/// Rating at which players move up without waiting for the season's end (`docs/leagues.md`, `docs/numbers.md`). Leagues above these nine have
/// no early exit. In the original a league's goal differs a little from table to table, except the first.
const GOALS: [i64; 9] = [61_000, 220_000, 411_000, 563_000, 679_000, 955_000, 1_339_000, 1_621_000, 1_731_000];
const SPREAD: f64 = 0.10;
/// How many times stronger the table neighbours are in each league above these nine. Made up.
const STEP: f64 = 1.15;
/// Rating of table neighbours above the first league: from a share of the previous goal to a share of the current one.
const WEAKEST: f64 = 0.35;
const STRONGEST: f64 = 0.85;
/// From this league, Spherus, the place depends not on the rating but on how much it grew over the season (`docs/leagues.md`).
pub const BY_GROWTH: i64 = 11;
pub const SIZE: usize = 25; // places in the table
const LAST: usize = 8; // how many of the last places above the Spherus league are moved down

#[derive(Deserialize)]
pub struct Leagues {
    pub leagues: Vec<League>,
    /// Rating of table neighbours at the start and end of a first league season, as in the original.
    pub ratings: Vec<(i64, i64)>,
}

#[derive(Deserialize)]
pub struct League {
    pub id: String,
    pub title: String,
}

pub fn count() -> i64 {
    rules().leagues.leagues.len() as i64
}

pub fn league(number: i64) -> &'static League {
    &rules().leagues.leagues[(number.clamp(1, count()) - 1) as usize]
}

/// The rating that lets you go further without waiting for the end of season `ends`.
pub fn goal(number: i64, ends: f64) -> Option<i64> {
    let usual = *GOALS.get(number as usize - 1)?;
    if number == 1 {
        return Some(usual);
    }
    let mut luck = StdRng::seed_from_u64(ends as u64 * 100 + number as u64);
    Some((usual as f64 * luck.random_range(1.0 - SPREAD..1.0 + SPREAD) / 1000.0).round() as i64 * 1000)
}

/// The rating people play around in this league: its goal, and where there is none, a continuation of the series.
pub fn worth(number: i64) -> f64 {
    let last = GOALS.len() as i64;
    GOALS[(number.min(last) - 1) as usize] as f64 * STEP.powi((number - last).max(0) as i32)
}

/// The rating with which a bot is seated at this league's table: a weaker one is no rival to anyone there.
pub fn least(number: i64) -> i64 {
    if number > 1 { (WEAKEST * worth(number - 1) * 0.8) as i64 } else { 0 }
}

/// Reward for places: `step` is by how many leagues one is moved.
pub struct Prize {
    pub first: usize,
    pub last: usize,
    pub orbs: i64,
    pub gold: i64,
    pub step: i64,
}

pub fn prizes(number: i64) -> Vec<Prize> {
    let row = |first, last, orbs, gold, step| Prize { first, last, orbs, gold, step };
    // Numbers from videos and screenshots (`docs/numbers.md`): second place gold is half of the first place reward
    if number == 1 {
        return vec![row(1, 4, 50, 50000, 1), row(5, 10, 20, 25000, 1), row(11, SIZE, 0, 1000, 0)];
    }
    if number == count() {
        return vec![row(1, 1, 1000, 300_000, 0), row(2, 5, 200, 150_000, 0), row(6, SIZE - LAST, 100, 100_000, 0), row(SIZE - LAST + 1, SIZE, 100, 100_000, -1)];
    }
    let winners = if number == 13 { 2 } else { 4 };
    let down = if number > BY_GROWTH { -1 } else { 0 };
    let (orbs, gold) = match number {
        2 => (75, 40000),
        3 => (100, 60000),
        4 => (125, 80000),
        12 => (175, 120_000),
        13 => (200, 140_000),
        _ => (150, 100_000),
    };
    let middle = match number {
        ..=3 => 10,
        4..BY_GROWTH => 8,
        _ => SIZE - LAST,
    };
    vec![row(1, winners, orbs, gold, 1), row(winners + 1, middle, 0, gold / 2, 0), row(middle + 1, SIZE, 0, 1000 * (number - 1).min(4), down)]
}

pub fn prize(number: i64, place: usize) -> Prize {
    let place = place.clamp(1, SIZE);
    prizes(number).into_iter().find(|prize| (prize.first..=prize.last).contains(&place)).expect("rewards cover all places")
}

/// The first season end that is more than two days away.
pub fn season_end(now: f64) -> f64 {
    ((now + (DAYS - 1.0) * DAY - HOUR) / DAY).floor() * DAY + DAY + HOUR
}

/// What a league participant can be like.
pub struct Newcomer {
    pub name: String,
    pub rating: i64,
    pub level: i64,
}

/// Table neighbours by this share of the season, from strong to weak. New bots are created from these rows.
pub fn newcomers(number: i64, season: u64, passed: f64) -> Vec<Newcomer> {
    let rules = rules();
    let mut luck = StdRng::seed_from_u64(season);
    let names = rules.names.whole.choose_multiple(&mut luck, rules.leagues.ratings.len());
    let mut rows: Vec<Newcomer> = names.zip(&rules.leagues.ratings).enumerate().map(|(n, (name, (first, last)))| {
        let raids = (7 + n * 5 % 13) as f64;
        let steps = (passed.min(1.0) * raids).floor() / raids;
        let rating = if number == 1 {
            *first as f64 + (last - first) as f64 * steps
        } else {
            let (low, high) = (WEAKEST * worth(number - 1), STRONGEST * worth(number));
            let place = n as f64 / rules.leagues.ratings.len() as f64;
            high * (low / high).powf(place.powf(0.8)) * luck.random_range(0.92..1.08) * (0.85 + 0.15 * steps)
        };
        let rating = (rating / 10.0).round() * 10.0;
        Newcomer { name: name.clone(), rating: rating as i64, level: 1 + (1.0 + rating / 3000.0).log2() as i64 }
    }).collect();
    rows.sort_by_key(|row| -row.rating);
    rows
}
