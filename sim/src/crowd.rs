//! A crowd of thieves that went through an empty dungeon. It quickly shows what traps change: it is enough to replay the ready recordings and
//! look for a way round near them.

use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};

use crate::player::{Game, Thief};
use crate::replay::{Stage, presses};
use crate::{CRYSTAL, Dungeon, TRAPS};

/// Thieves in the crowd and attempts for each.
const THIEVES: u64 = 240;
const TRIES: usize = 3;
/// This many steps later than one and a half of the fastest run one can still press: jumping on the spot for long, waiting for a good moment,
/// is boring.
const LATER: i32 = 300;
/// This many steps after the last press the thief is already at the chest.
pub(crate) const ARRIVES: i32 = 200;
/// Search for a way past the traps: this many known ways we take and this many times we change the best of them after the place of death.
const SAMPLE: usize = 100;
const GENERATIONS: usize = 6;
const CHILDREN: usize = 150;
const PARENTS: usize = 15;
/// This many generations in a row nobody got further: there is no way through.
const STALE: usize = 2;
/// Enough ways through. Then we look for the easiest: we compare roughly, running each this many times with small errors, keep this many of
/// the best and change them slightly once more.
const ENOUGH: usize = 60;
const ROUGH: usize = 8;
const ROUGH_SLIPS: [i32; 4] = [2, 4, 8, 16];
const BEST: usize = 8;
const POLISH: usize = 200;
/// By how many steps we shift presses during the search and afterwards.
const SEARCH_SLIP: i32 = 20;
const POLISH_SLIP: i32 = 6;
/// A pause a thief may add in the middle of the way to let a guard pass.
const PAUSE: i32 = 90;
/// Hand errors in steps, from precise to the sloppiest: by them we judge whether it is hard to hit the press window.
const SLIPS: [f64; 4] = [4.0, 8.0, 16.0, 30.0];
/// We try pressing this many steps earlier and later while the thief still gets through.
const SHIFTS: [i32; 6] = [1, 3, 6, 12, 24, 40];

/// On which steps the thief pressed.
pub type Way = Vec<i32>;

pub struct Crowd {
    pub bare: Dungeon,
    ways: Vec<Way>,
    /// The last press is no later than this step.
    longest: i32,
}

/// The best routes through the dungeon, starting with the easiest, and the difficulty of the first.
pub struct Routes {
    pub hardship: f64,
    pub ways: Vec<Way>,
}

impl Crowd {
    /// None if the empty dungeon cannot be completed.
    pub fn new(home: &Dungeon) -> Option<Crowd> {
        Crowd::of(home, THIEVES)
    }

    pub(crate) fn of(home: &Dungeon, thieves: u64) -> Option<Crowd> {
        let mut bare = Dungeon { way: Vec::new(), ..home.clone() };
        bare.objects.retain(|thing| !TRAPS.contains(&thing[0]) && thing[0] != CRYSTAL);
        let ways = pass(&bare, thieves);
        let longest = ways.iter().map(last).min()? * 3 / 2 + LATER;
        let mut crowd = Crowd { bare, ways: Vec::new(), longest };
        crowd.learn(ways);
        Some(crowd)
    }

    /// Remembers more ways, except too long ones.
    pub(crate) fn learn(&mut self, ways: Vec<Way>) {
        self.ways.extend(ways.into_iter().filter(|way| last(way) <= self.longest));
    }

    /// This many different known ways: in the crowd similar ones stand next to each other.
    pub(crate) fn sample(&self, most: usize) -> impl Iterator<Item = &Way> {
        (0..self.ways.len().min(most)).map(|n| &self.ways[n * PRIME % self.ways.len()])
    }

    /// The easiest routes past these traps. None if nobody got through. `hints` are ways near which a way round is worth looking for.
    pub fn routes(&self, dungeon: &Dungeon, hints: &[Way]) -> Option<Routes> {
        let (stage, mut luck) = (Stage::new(dungeon), StdRng::seed_from_u64(0));
        let known = self.passing(&stage, hints, &mut luck);
        self.easiest(&stage, known, &mut luck)
    }

    /// How hard the intended way is, if one presses at the most convenient time on it.
    pub fn intended(&self, dungeon: &Dungeon) -> Option<f64> {
        Some(self.easiest(&Stage::new(dungeon), vec![presses(&dungeon.way)], &mut StdRng::seed_from_u64(0))?.hardship)
    }

    /// The easiest of these ways and ones similar to them.
    fn easiest(&self, stage: &Stage, mut known: Vec<Way>, luck: &mut StdRng) -> Option<Routes> {
        let passes = |way: &Way| last(way) <= self.longest && stage.wins(way, last(way) + ARRIVES);
        for polish in [POLISH, 0] {
            let mut wins = |way: &Way| (0..ROUGH).filter(|n| passes(&slipped(way, ROUGH_SLIPS[n % ROUGH_SLIPS.len()], luck))).count();
            let mut rough: Vec<(usize, Way)> = known.drain(..).map(|way| (wins(&way), way)).collect();
            rough.sort_by_key(|(wins, way)| (ROUGH - wins, way.len()));
            known.extend(rough.into_iter().take(BEST).map(|(_, way)| way));
            let better: Vec<Way> = (0..polish).filter_map(|_| Some(changed(known.choose(luck)?, 0, POLISH_SLIP, luck)).filter(&passes)).collect();
            known.extend(better);
        }
        let mut ways: Vec<(f64, Way)> = known.into_iter().map(|way| (hardship(&way, &passes), way)).collect();
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        Some(Routes { hardship: ways.first()?.0, ways: ways.into_iter().map(|(_, way)| way).collect() })
    }

    /// Ways that get past the traps. We take known ones, and change those that almost made it before the place of death.
    fn passing(&self, stage: &Stage, hints: &[Way], luck: &mut StdRng) -> Vec<Way> {
        let run = |way: Way| self.left(stage, &way).map(|(tick, left)| (left, tick, way));
        let mut all: Vec<(i32, i32, Way)> = hints.iter().chain(self.sample(SAMPLE)).cloned().filter_map(run).collect();
        let (mut closest, mut stale) = (i32::MAX, 0);
        for _ in 0..GENERATIONS {
            all.sort_by_key(|(left, ..)| *left);
            all.dedup_by(|a, b| a.2 == b.2);
            let near = all.first().map_or(i32::MAX, |(left, ..)| *left);
            stale = if near < closest { 0 } else { stale + 1 };
            closest = near;
            if stale > STALE && near > 0 || all.iter().take_while(|(left, ..)| *left == 0).count() >= ENOUGH {
                break;
            }
            let children = (0..CHILDREN).filter_map(|_| {
                let (left, tick, way) = all[..all.len().min(PARENTS)].choose(luck)?;
                let before = way.partition_point(|press| press <= tick);
                run(changed(way, if *left == 0 { 0 } else { before.saturating_sub(luck.random_range(1..=3)) }, SEARCH_SLIP, luck))
            });
            let children: Vec<_> = children.collect();
            all.extend(children);
        }
        all.into_iter().filter(|(left, ..)| *left == 0).map(|(.., way)| way).collect()
    }

    /// When the thief died or arrived and how much was left. None if such a way does not lead to the chest even in an empty dungeon or is too long.
    fn left(&self, stage: &Stage, way: &Way) -> Option<(i32, i32)> {
        if last(way) <= self.longest { stage.left(way, last(way) + ARRIVES) } else { None }
    }
}
const PRIME: usize = 10_007;

/// Difficulty of a route: how many times the number of thieves with an imprecise hand is halved while they go through it. It is made up of
/// the difficulties of the presses, and that is seen from how much earlier and later one can press.
fn hardship(way: &Way, passes: impl Fn(&Way) -> bool) -> f64 {
    let shifted = |n: usize, shift: i32| {
        let mut way = way.clone();
        way[n] += shift;
        way[0] >= 0 && way.is_sorted_by(|a, b| a < b) && passes(&way)
    };
    let reach = |n: usize, side: i32| SHIFTS.into_iter().take_while(|shift| shifted(n, side * shift)).last().unwrap_or(0);
    let hits = |window: f64| SLIPS.map(|slip| (window / (2.0 * slip)).min(1.0)).iter().sum::<f64>() / SLIPS.len() as f64;
    (0..way.len()).map(|n| -hits(f64::from(reach(n, -1) + reach(n, 1) + 1)).log2()).sum()
}

/// How thieves of different skill go through this dungeon when they see the traps.
pub fn pass(dungeon: &Dungeon, thieves: u64) -> Vec<Way> {
    let mut game = Game::new(dungeon);
    (0..thieves).filter_map(|seed| game.pass(&Thief { skill: (seed % 5) as f64 / 4.0, health: 1, seed }, TRIES)).collect()
}

pub(crate) fn last(way: &Way) -> i32 {
    way.last().copied().unwrap_or(0)
}

/// A similar way: starting from press from all are shifted, and sometimes there is a pause somewhere, or one press is extra or missing.
fn changed(way: &Way, from: usize, most: i32, luck: &mut StdRng) -> Way {
    let middle = luck.random_range(from..=way.len());
    let mut out: Way = way[..from].iter().copied().chain(slipped(&way[from..], most, luck)).collect();
    if luck.random_bool(0.3) {
        let pause = luck.random_range(0..=PAUSE);
        out.iter_mut().skip(middle).for_each(|press| *press += pause);
    }
    match luck.random_range(0..6) {
        0 if middle < out.len() => drop(out.remove(middle)),
        1 => {
            let begin = from.checked_sub(1).map_or(0, |n| way[n]);
            out.push(luck.random_range(begin..=last(way).max(begin) + most));
        }
        _ => {}
    }
    tidy(out)
}

/// The same presses, but each no more than this many steps earlier or later.
fn slipped(way: &[i32], most: i32, luck: &mut StdRng) -> Way {
    tidy(way.iter().map(|press| (press + luck.random_range(-most..=most)).max(0)).collect())
}

fn tidy(mut way: Way) -> Way {
    way.sort_unstable();
    way.dedup();
    way
}
