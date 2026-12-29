//! Maze: a key for one pass, tears by stars and a wheel at the end. The game builds the maze itself from these sizes.
//!
//! Tears, wheel shares and replay price are from the wiki, sizes from videos.

use crate::luck;
use crate::msg;
use crate::proto::Msg;

pub const TEARS: [i64; 3] = [5, 10, 15]; // for one, two and three stars
const SPIN: i64 = 5; // orbs for a replay, each next one twice as expensive
pub const WHEEL: i64 = 1; // wheel kind: the game has others too

pub fn spin_price(spins: i64) -> i64 {
    SPIN << spins.min(20)
}

/// From which thief level what maze.
pub struct Size {
    pub level: i64,
    /// Cells per side including walls: passages go every other cell, so there are half as many rooms per side.
    pub side: i64,
    /// Trap levels, from and to.
    pub traps: (i64, i64),
    /// Traps are never closer to each other than this many cells; saws have their own distance.
    pub gap: i64,
    pub gap_blades: i64,
}

const fn size(level: i64, side: i64, traps: (i64, i64), gap: i64, gap_blades: i64) -> Size {
    Size { level, side, traps, gap, gap_blades }
}

/// Sizes and trap counts were taken from videos (`docs/numbers.md`): up to level 17, 15 by 15 and about ten traps, at 22 it is 21 by 21
/// and about 25, at 39 about 45. At which level the size changes and what level the traps are is not visible: that is made up.
pub const SIZES: [Size; 5] = [
    size(1, 15, (0, 4), 3, 3), size(12, 15, (3, 9), 3, 3), size(20, 21, (6, 15), 2, 2), size(35, 21, (12, 25), 2, 1), size(60, 21, (20, 35), 2, 1),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prize {
    Gold(i64),
    Picks(i64),
    Tears(i64),
    Orbs(i64),
}

impl Prize {
    fn times(self, times: i64) -> Prize {
        match self {
            Prize::Gold(count) => Prize::Gold(count * times),
            Prize::Picks(count) => Prize::Picks(count * times),
            Prize::Tears(count) => Prize::Tears(count * times),
            Prize::Orbs(count) => Prize::Orbs(count * times),
        }
    }
    pub fn reward(self) -> Msg {
        match self {
            Prize::Gold(count) => msg! { 2 => msg! { 1 => count } },
            Prize::Orbs(count) => msg! { 2 => msg! { 2 => count } },
            Prize::Tears(count) => msg! { 2 => msg! { 4 => count } },
            Prize::Picks(count) => msg! { 12 => count },
        }
    }
}

pub struct Sector {
    pub id: &'static str,
    pub percent: f64,
    pub prize: Prize,
}

/// From which level how many orbs are on the wheel; the rest is the same for everyone.
const ORBS: [(i64, i64); 4] = [(1, 20), (20, 30), (35, 40), (50, 50)];

fn sectors(orbs: i64) -> [Sector; 4] {
    let sector = |id, percent, prize| Sector { id, percent, prize };
    [sector("gold", 45.0, Prize::Gold(5000)), sector("tears", 10.0, Prize::Tears(30)), sector("picks", 35.0, Prize::Picks(15)), sector("orbs", 10.0, Prize::Orbs(orbs))]
}

/// Wheels by thief level. `times`: how many times bigger than usual the prizes are.
fn rows(times: i64) -> impl Iterator<Item = (i64, [Sector; 4])> {
    ORBS.iter().map(move |(level, orbs)| (*level, sectors(*orbs).map(|sector| Sector { prize: sector.prize.times(times), ..sector })))
}

pub fn wheel(level: i64, times: i64) -> [Sector; 4] {
    rows(times).filter(|(least, _)| level >= *least).last().expect("there is a wheel from the first level on").1
}

/// Setting 130: the wheels spun after the maze.
pub fn spinners(times: i64) -> Vec<Msg> {
    let sectors = |sectors: [Sector; 4]| sectors.iter().map(|sector| msg! { 1 => sector.id, 2 => sector.percent, 3 => sector.prize.reward() }).collect::<Vec<_>>();
    vec![msg! { 1 => WHEEL, 2 => rows(times).map(|(level, wheel)| msg! { 1 => level, 2 => sectors(wheel) }).collect::<Vec<_>>() }]
}
/// Setting 132: tears for stars.
pub fn tears(times: i64) -> Vec<Msg> {
    (1..).zip(TEARS).map(|(stars, tears)| msg! { 1 => stars, 2 => tears * times }).collect()
}

/// What came up.
pub fn spin(level: i64) -> &'static str {
    let wheel = wheel(level, 1);
    wheel[luck::weighted(&wheel.each_ref().map(|sector| sector.percent))].id
}
