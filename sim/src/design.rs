//! Finds a trap layout for a dungeon: every trap hinders something, there is no short way round, and a good thief gets through.

use std::ops::{Range, RangeInclusive};
use std::time::{Duration, Instant};

use rand::Rng;
use rand::rngs::ThreadRng;
use rand::seq::{IndexedRandom, IteratorRandom};

use crate::crowd::{Crowd, pass};
use crate::crystals::{CRYSTALS, scatter};
use crate::danger::{LEARNERS, danger};
use crate::ideas::easiest_way;
use crate::maker::{Graded, TRAPS_IN_HOUSE, furnish_near, retrace, tricky};
use crate::player::{Game, Run, Thief};
use crate::potion::Potion;
use crate::rating::rate;
use crate::{AIMING_GUN, BIRD, BLUE_GUARD, Dungeon, FLAME, GUN, HOPBLOB, READY, RED_GUARD, RICOCHET, SAW, SPIDER};

/// How many traps of each kind are needed per hundred.
pub const SHARES: [(i32, f64); READY] =
    [(SAW, 34.0), (RED_GUARD, 15.0), (GUN, 11.0), (BIRD, 10.0), (BLUE_GUARD, 8.0), (AIMING_GUN, 6.0), (RICOCHET, 5.0), (FLAME, 4.0), (SPIDER, 4.0), (HOPBLOB, 3.0)];
/// A dungeon easier than the first will stop nobody, one harder than the second the owner himself cannot complete.
pub const POSSIBLE: RangeInclusive<f64> = 2.0..=8.0;
/// The easiest way as rated by `rate` is no easier than this: neither a short way round nor getting through by frequent presses.
const LEAST: f64 = 3.0;
/// This many times and no longer than this many seconds we fix a layout before giving it up.
const PATCHES: usize = 12;
const LONG: Duration = Duration::from_secs(8);
/// How much each trap is needed (`danger`): the more we ask, the harder the dungeon.
const WORTH: Range<f64> = 0.3..1.0;
/// Out of how many quick layouts we take the one where every trap was of use.
const MANY: usize = 10;
const RAIDS: u64 = 20;
/// This many more thieves out of this many may get stuck than in the same dungeon without traps: pits one cannot get out of exist in the
/// game's own dungeons too.
const STUCK: usize = 1;
/// Skill of a newcomer, an ordinary thief and a master.
pub const SKILLS: [f64; 3] = [0.2, 0.5, 1.0];
/// This many times per raid a master may die.
const MASTER: f64 = 0.8;
/// A dungeon of difficulty 4 costs a thief of average skill about this many deaths per raid, and beyond that their number grows as the cube
/// of the difficulty.
const USUAL: f64 = 0.7;

/// A difficulty no further than this from the ordered one is good enough.
const CLOSE: f64 = 0.5;
/// How often, instead of replacing one trap, we try everything anew: that finds quite different layouts, but takes longer.
const AFRESH: f64 = 0.1;
/// Out of this many of the most suitable layouts we take the one we change next.
const NEAREST: usize = 3;

/// What layout is needed.
#[derive(Clone, Debug, PartialEq)]
pub struct Brief {
    pub difficulty: f64,
    /// Traps that cannot be done without. The rest are any.
    pub kinds: Vec<i32>,
}

/// A dungeon without traps and everything already learned about it.
pub struct Designer {
    /// The dungeon with the owner's way. None if no short way was found.
    own: Option<Dungeon>,
    crowd: Crowd,
    /// How many thieves of each skill get stuck even in the empty dungeon.
    pits: [usize; SKILLS.len()],
}

impl Designer {
    /// Traps already in the dungeon do not count. None if even the empty dungeon cannot be completed.
    pub fn new(home: &Dungeon) -> Option<Designer> {
        let crowd = Crowd::new(home)?;
        let own = retrace(&crowd.bare);
        let pits = own.as_ref().map_or([0; SKILLS.len()], |own| {
            let mut game = Game::new(own);
            SKILLS.map(|skill| (0..RAIDS).filter(|seed| is_stuck(&game.play_with(&Thief { skill, health: 1000, seed: *seed }, &[], |_| 1))).count())
        });
        Some(Designer { own, crowd, pits })
    }

    /// Searches while `more` allows, changing one trap at a time in layouts of this dungeon that have already been checked. None of their own
    /// traps remain, while ones from `start` may. If time ran out, returns the closest of what was found.
    pub fn search(&mut self, known: &[Graded], start: &[Graded], brief: &Brief, more: impl Fn() -> bool, luck: &mut ThreadRng) -> Option<Graded> {
        let stale = |trap: &Vec<i32>| known.iter().any(|plan| plan.dungeon.objects.contains(trap));
        let traps = |plan: &Graded| plan.dungeon.traps().map(|n| plan.dungeon.objects[n].clone()).collect::<Vec<_>>();
        let lacks = |plan: &Graded| lacking(&brief.kinds, traps(plan).iter().map(|trap| trap[0])).len();
        let far = |plan: &Graded| ((plan.difficulty - brief.difficulty).abs() - CLOSE).max(0.0);
        let miss = |plan: &Graded| far(plan) + lacks(plan) as f64 + traps(plan).iter().filter(|trap| stale(trap)).count() as f64;
        let ready = known.len() + start.len();
        let mut pool = [known, start].concat();
        while more() {
            pool.sort_by(|a, b| miss(a).total_cmp(&miss(b)));
            if pool.len() > ready && miss(&pool[0]) == 0.0 {
                break;
            }
            let near = pool[..pool.len().min(NEAREST)].choose(luck).filter(|_| !luck.random_bool(AFRESH)).cloned();
            let made = match near {
                Some(plan) => {
                    let (dungeon, wanted) = (&plan.dungeon, lacking(&brief.kinds, traps(&plan).iter().map(|trap| trap[0])));
                    // The previous trap goes, or one that can be done without
                    let spare = |n: &usize| lacking(&brief.kinds, dungeon.traps().filter(|other| other != n).map(|n| dungeon.objects[n][0])).len() <= wanted.len();
                    let old = dungeon.traps().filter(|n| stale(&dungeon.objects[*n])).choose(luck);
                    let moved = old.or_else(|| dungeon.traps().filter(spare).choose(luck)).or_else(|| dungeon.traps().choose(luck))?;
                    let rest: Vec<i32> = dungeon.traps().filter(|n| *n != moved).map(|n| dungeon.objects[n][0]).collect();
                    let kind = lacking(&brief.kinds, rest.iter().copied()).choose(luck).copied().or_else(|| mix(&self.crowd.bare, rest, luck).pop())?;
                    self.harden(dungeon, moved, kind, luck)
                }
                None => {
                    let kinds = mix(&self.crowd.bare, brief.kinds.clone(), luck);
                    self.arrange(&kinds, luck)
                }
            };
            pool.extend(made);
        }
        let same = |plan: &Graded| known.iter().chain(start).any(|old| old.dungeon.objects == plan.dungeon.objects);
        pool.into_iter().filter(|plan| !same(plan)).min_by(|a, b| miss(a).total_cmp(&miss(b)))
    }

    /// One trial: these traps in this dungeon, whatever difficulty comes out.
    pub fn arrange(&mut self, kinds: &[i32], luck: &mut ThreadRng) -> Option<Graded> {
        // Thieves looking for a way around take up to half a minute per trap, while a layout around the owner's way is ready at once
        let dungeon = match &self.own {
            Some(own) => self.crowd.best((0..MANY).filter_map(|_| furnish_near(own, kinds, luck.random())))?,
            None => self.crowd.arrange(kinds, luck.random_range(WORTH), luck.random())?,
        };
        self.grade(dungeon, luck)
    }

    /// The same dungeon made harder: one trap gives way to another, and that one closes the easiest way.
    pub fn harden(&self, dungeon: &Dungeon, moved: usize, kind: i32, luck: &mut ThreadRng) -> Option<Graded> {
        self.grade(self.crowd.block(dungeon, &dungeon.way, (moved, kind), luck.random())?, luck)
    }

    /// A layout with the easiest way that could be found, and its difficulty. A superfluous trap is moved onto this way, and a way that is too easy
    /// is closed with any trap.
    fn grade(&self, mut dungeon: Dungeon, luck: &mut ThreadRng) -> Option<Graded> {
        let begin = Instant::now();
        for patch in (0..PATCHES).take_while(|_| begin.elapsed() < LONG) {
            let (mut idle, way) = self.crowd.idle(&dungeon)?;
            dungeon.way = way;
            if idle.is_none() {
                let ways = self.crowd.found(&dungeon)?.ways;
                dungeon.way = easiest_way(&dungeon, &ways)?;
                if rate(&dungeon)?.difficulty >= LEAST {
                    // An accurate estimate costs more, so we stop at the first superfluous trap
                    idle = self.crowd.weigh(&dungeon, &pass(&dungeon, LEARNERS)).find(|danger| !danger.useful()).map(|danger| danger.object);
                    if idle.is_none() {
                        let difficulty = self.judge(&dungeon, &ways).filter(|difficulty| difficulty <= POSSIBLE.end())?;
                        idle = useless(&dungeon).first().copied();
                        if idle.is_none() && difficulty >= *POSSIBLE.start() {
                            return allowed(&dungeon).then_some(Graded { dungeon, difficulty });
                        }
                    }
                }
            }
            let moved = idle.or_else(|| dungeon.traps().choose(luck))?;
            dungeon = self.crowd.block(&dungeon, &dungeon.way, (moved, dungeon.objects[moved][0]), patch as u64)?;
        }
        None
    }

    /// Difficulty from raids by thieves of different skill. None if the master dies too often or many get stuck: an attempt must end at the
    /// chest or in a trap, even if one is disabled.
    fn judge(&self, dungeon: &Dungeon, ways: &[Vec<i32>]) -> Option<f64> {
        let mut game = Game::knowing(dungeon, ways);
        let mut raids = |n: usize, potions: &[Potion], most: f64| -> Option<f64> {
            let (mut stuck, mut deaths) = (0, 0.0);
            for seed in 0..RAIDS {
                let run = game.play_with(&Thief { skill: SKILLS[n], health: 1000, seed }, potions, |_| 1);
                stuck += usize::from(is_stuck(&run));
                deaths += run.deaths.len() as f64 / RAIDS as f64;
                if stuck > self.pits[n] + STUCK || deaths > most {
                    return None; // no need to wait for the rest
                }
            }
            Some(deaths)
        };
        raids(2, &[], MASTER)?;
        let deaths = (raids(0, &[], f64::MAX)? + raids(1, &[], f64::MAX)?) / 2.0;
        raids(1, &[Potion::Disarm], f64::MAX)?;
        Some((hardness(deaths) * 100.0).round() / 100.0)
    }
}

/// It can be placed like this in the game too, and there is room for the crystals.
pub fn allowed(dungeon: &Dungeon) -> bool {
    dungeon.impossible().is_none() && scatter(dungeon, CRYSTALS).is_some()
}

/// Traps that thieves seem not to notice: the easiest way is no easier without them, they rarely die on them, and without them they die
/// almost as often.
/// Taken separately, both the ways and the deaths are sometimes misleading.
pub fn useless(dungeon: &Dungeon) -> Vec<usize> {
    let suspects: Vec<usize> = danger(dungeon).iter().filter(|trap| !trap.useful()).map(|trap| trap.object).collect();
    if suspects.is_empty() {
        return suspects;
    }
    let deaths = |dungeon: &Dungeon| -> Vec<[i32; 3]> {
        let mut game = Game::new(dungeon);
        let thieves = SKILLS[..2].iter().flat_map(|skill| (0..WATCHED).map(|seed| Thief { skill: *skill, health: 1000, seed }));
        thieves.flat_map(|thief| game.play(&thief, |_| 1).deaths).collect()
    };
    let all = deaths(dungeon);
    let killer = |[x, y, kind]: &[i32; 3]| {
        let same = dungeon.traps().filter(|n| dungeon.objects[*n][0] == *kind);
        same.min_by_key(|n| (dungeon.objects[*n][1] - x).pow(2) + (dungeon.objects[*n][2] - y).pow(2))
    };
    let part = |some: usize| some as f64 / all.len().max(1) as f64;
    let worth = |trap: usize| {
        let seen = NOTICED * part(all.iter().filter(|death| killer(death) == Some(trap)).count());
        let mut without = dungeon.clone();
        without.objects.remove(trap);
        if seen < NEEDED { seen + (1.0 - part(deaths(&without).len())).max(0.0) } else { seen }
    };
    suspects.into_iter().filter(|n| worth(*n) < NEEDED).collect()
}
/// We watch this many thieves of each skill.
const WATCHED: u64 = 40;
/// The use of a trap: the fraction by which they would die less often without it, plus its own share of the deaths.
/// With less it is superfluous.
const NOTICED: f64 = 0.4;
const NEEDED: f64 = 0.15;

/// Neither got there nor died.
fn is_stuck(run: &Run) -> bool {
    !run.won && run.ways.last().is_some_and(|way| way.last() != Some(&-1))
}

fn hardness(deaths: f64) -> f64 {
    4.0 * ((deaths - 0.05).max(0.0) / USUAL).cbrt()
}

/// How many deaths per raid a dungeon of this difficulty costs a thief of average skill.
fn deaths(difficulty: f64) -> f64 {
    (difficulty / 4.0).powi(3) * USUAL + 0.05
}

/// What fraction of ordinary thieves beat a dungeon of this difficulty on the first attempt. An estimate, `odds` is more accurate.
pub fn chance(difficulty: f64) -> f64 {
    1.0 / (1.0 + deaths(difficulty))
}

/// What fraction of newcomers, ordinary thieves and masters beat this dungeon without dying once.
pub fn odds(dungeon: &Dungeon) -> [f64; SKILLS.len()] {
    let mut game = Game::scouted(dungeon);
    SKILLS.map(|skill| (0..TRIED).filter(|seed| game.play_with(&Thief { skill, health: 1, seed: *seed }, &[], |_| 1).won).count() as f64 / TRIED as f64)
}
const TRIED: u64 = 40;

/// Which of these traps are still missing.
fn lacking(wanted: &[i32], have: impl Iterator<Item = i32>) -> Vec<i32> {
    let mut wanted = wanted.to_vec();
    for kind in have {
        if let Some(n) = wanted.iter().position(|one| *one == kind) {
            wanted.remove(n);
        }
    }
    wanted
}

/// Whether this one can be added to these traps: we place no more than one tricky trap, and the game itself does not allow three of a kind.
pub fn goes_with(bare: &Dungeon, chosen: &[i32], kind: i32) -> bool {
    let twins = chosen.iter().filter(|other| **other == kind).count();
    (kind != HOPBLOB || bare.suits_hopblob()) && !(tricky(kind) && chosen.iter().any(|kind| tricky(*kind))) && twins + 1 < TRAPS_IN_HOUSE
}

/// Adds other traps to these to make three.
fn mix(bare: &Dungeon, mut chosen: Vec<i32>, luck: &mut ThreadRng) -> Vec<i32> {
    while chosen.len() < TRAPS_IN_HOUSE {
        let free: Vec<(i32, f64)> = SHARES.into_iter().filter(|(kind, _)| goes_with(bare, &chosen, *kind)).collect();
        chosen.push(free.choose_weighted(luck, |(_, part)| *part).expect("there is always a saw").0);
    }
    chosen
}
