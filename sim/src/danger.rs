//! How much each trap hinders a real thief.

use crate::Dungeon;
use crate::crowd::{ARRIVES, Crowd, Routes, Way, last, pass};
use crate::replay::{Stage, pauses, presses};

/// A trap with a worth below this only takes up space. Checked on dungeons where a player saw which traps were extra.
pub const USEFUL: f64 = 0.25;

/// This many thieves search for ways with all traps and without each one.
pub(crate) const LEARNERS: u64 = 25;

/// By this many ways we estimate what a trap blocks.
const SEEN: usize = 40;

/// A trap and its worth.
#[derive(Clone, Copy, Debug)]
pub struct Danger {
    /// Number in `Dungeon::objects`.
    pub object: usize,
    /// 0: the trap might as well not be there, 1: because of it half as many thieves with an imprecise hand get through the easiest route, 2: a
    /// quarter.
    pub worth: f64,
}

impl Danger {
    pub fn useful(&self) -> bool {
        self.worth >= USEFUL
    }
}

/// Rating of each trap. Empty if the dungeon cannot be completed.
pub fn danger(dungeon: &Dungeon) -> Vec<Danger> {
    Crowd::new(dungeon).map_or(Vec::new(), |crowd| crowd.danger(dungeon))
}

impl Crowd {
    /// Precise rating: thieves go through the dungeon both with all traps and without each of them.
    pub fn danger(&self, dungeon: &Dungeon) -> Vec<Danger> {
        let mut all: Vec<Danger> = self.weigh(dungeon, &pass(dungeon, LEARNERS)).collect();
        all.sort_by_key(|danger| danger.object);
        all
    }

    /// The same one trap at a time, starting with the most suspicious: one can stop at the first extra one. `ways` are ways past all traps.
    pub fn weigh(&self, dungeon: &Dungeon, ways: &[Way]) -> impl Iterator<Item = Danger> {
        self.blocks(dungeon).into_iter().filter_map(move |(_, object)| {
            let hints = [ways, &pass(&without(dungeon, object), LEARNERS)].concat();
            let hardship = self.routes(dungeon, &hints)?.hardship;
            Some(Danger { object, worth: f64::max(hardship - self.eased(dungeon, object, &hints), 0.0) })
        })
    }

    /// The easiest routes that thieves who see all traps will find too.
    pub fn found(&self, dungeon: &Dungeon) -> Option<Routes> {
        self.routes(dungeon, &[vec![presses(&dungeon.way)], pass(dungeon, LEARNERS)].concat())
    }

    /// How many known ways through the empty dungeon each trap blocks, starting with the most harmless. Computed instantly, so it is fit for
    /// choosing among many layouts.
    pub fn blocks(&self, dungeon: &Dungeon) -> Vec<(usize, usize)> {
        let ways: Vec<&Way> = self.sample(SEEN).collect();
        let stops = |object: usize| {
            let mut alone = dungeon.clone();
            alone.objects = dungeon.objects.iter().enumerate().filter(|(n, _)| *n == object || !dungeon.traps().any(|trap| trap == *n)).map(|(_, thing)| thing.clone()).collect();
            let stage = Stage::new(&alone);
            (ways.iter().filter(|way| !stage.wins(way, last(way) + ARRIVES)).count(), object)
        };
        let mut all: Vec<(usize, usize)> = dungeon.traps().map(stops).collect();
        all.sort_unstable();
        all
    }

    /// A quick estimate by known ways: an obviously extra trap, if there is one, and the easiest way. We start with the most suspicious.
    pub fn idle(&self, dungeon: &Dungeon) -> Option<(Option<usize>, Vec<i32>)> {
        let routes = self.routes(dungeon, &[presses(&dungeon.way)])?;
        let idle = self.blocks(dungeon).into_iter().map(|(_, object)| object).find(|object| routes.hardship - self.eased(dungeon, *object, &routes.ways) < USEFUL);
        Some((idle, pauses(&routes.ways[0])))
    }

    /// Rating by the easiest routes with all traps and without each one.
    pub(crate) fn compare(&self, dungeon: &Dungeon, routes: &Routes, hints: &[Way]) -> Vec<Danger> {
        let hints: Vec<Way> = routes.ways.iter().chain(hints).cloned().collect();
        dungeon.traps().map(|object| Danger { object, worth: f64::max(routes.hardship - self.eased(dungeon, object, &hints), 0.0) }).collect()
    }

    /// How hard the easiest route is without this trap.
    fn eased(&self, dungeon: &Dungeon, object: usize, hints: &[Way]) -> f64 {
        self.routes(&without(dungeon, object), hints).map_or(f64::INFINITY, |routes| routes.hardship)
    }
}

fn without(dungeon: &Dungeon, object: usize) -> Dungeon {
    let mut dungeon = dungeon.clone();
    dungeon.objects.remove(object);
    dungeon
}
