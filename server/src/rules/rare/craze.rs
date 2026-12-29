//! Guild Craziness: nine quests a day for the whole guild, stars for them and two reward tracks: for everyone and with the Personal Pass.
//!
//! Quests, boost, prices and the first fourteen milestones are from 2026 videos, the far milestones from 2022 screenshots (`docs/events.md`).
//! Made up: the Pass price (in the original it costs money), the point where the milestone step grows, and what replaces the magic balls:
//! they hold unique gems.

use crate::luck;
use crate::rules::bazaar::Ware;
use crate::rules::goals::Goal;
use crate::rules::hall::UNIQUES;
use crate::rules::totem::REWARD_POTIONS;

/// Personal Pass for one event and by how many percent more stars it gives for its quests.
pub const PASS: i64 = 500;
pub const PASS_STARS: i64 = 50;
/// A boost purchase: how many points and orbs. Its steps are the same as in the Thief Pass.
pub const BOOST_POINTS: i64 = 50;
pub const BOOST_PRICE: i64 = 100;

/// Stars for a quest of each size and the price to finish it at once while nothing is done.
pub const STARS: [i64; 3] = [100, 250, 600];
const HURRY: [i64; 3] = [25, 50, 75];
pub const EACH: usize = 3; // quests of each size per day
const JOBS: [&[(Goal, i64)]; 3] = [
    &[(Goal::Stones, 2), (Goal::Crystals, 5), (Goal::GuildXp, 1500), (Goal::Stars, 4), (Goal::Flawless, 1), (Goal::Returned, 1), (Goal::GlorySpent, 12), (Goal::Merged, 50_000)],
    &[(Goal::Stones, 4), (Goal::Crystals, 10), (Goal::GuildXp, 5000), (Goal::Skulls, 25), (Goal::Gold, 100_000), (Goal::GoldSpent, 200_000), (Goal::Rituals, 1), (Goal::Returned, 2), (Goal::Flawless, 3)],
    &[(Goal::Stones, 6), (Goal::Crystals, 15), (Goal::Kept, 350_000), (Goal::Stars, 12), (Goal::Sober, 6), (Goal::Merged, 300_000), (Goal::Skulls, 50)],
];

/// Quests of the day shuffled, all of different kinds: the deed, how much is needed and the size.
pub fn draw() -> Vec<(Goal, i64, usize)> {
    let mut jobs: Vec<(Goal, i64, usize)> = vec![];
    for size in 0..JOBS.len() {
        let free: Vec<_> = JOBS[size].iter().filter(|(goal, _)| !jobs.iter().any(|(known, ..)| known == goal)).collect();
        jobs.extend(luck::sample(&free, EACH).into_iter().map(|(goal, need)| (*goal, *need, size)));
    }
    luck::shuffle(&mut jobs);
    jobs
}

/// The more is done, the cheaper it is to finish.
pub fn hurry(size: usize, left: i64, need: i64) -> i64 {
    (HURRY[size] * left / need.max(1)).max(1)
}

// --- milestones ---
pub const MARKS: i64 = PRIZES.len() as i64;
const NEAR: i64 = 7; // up to this milestone the step is a thousand stars, then three thousand
pub fn mark(number: i64) -> i64 {
    1000 * number.min(NEAR) + 3000 * (number - NEAR).max(0)
}

/// A reward in the table: how many and of what.
#[derive(Clone, Copy)]
enum Thing {
    Picks(i64),
    Gem(i64),
    Glory(i64),
    Orbs(i64),
    Potion(i64),
    Unique(i64),
    Emeralds(i64),
    Tears(i64),
    Suns(i64),
    Clover(i64),
    Mushroom(i64),
}
use Thing::*;

/// For everyone and with the Pass.
const PRIZES: [(Thing, &[Thing]); 30] = [
    (Picks(50), &[Gem(50_000), Picks(150)]), (Gem(25_000), &[Glory(50)]), (Orbs(15), &[Potion(2), Potion(2)]), (Potion(1), &[Unique(2)]), (Unique(1), &[Picks(200)]),
    (Unique(5), &[Unique(5), Unique(3)]), (Gem(50_000), &[Gem(100_000)]), (Clover(1), &[Mushroom(1)]), (Emeralds(50), &[Emeralds(100)]), (Orbs(20), &[Glory(75)]),
    (Potion(2), &[Potion(2), Picks(200)]), (Unique(5), &[Unique(5), Unique(3)]), (Unique(1), &[Gem(150_000)]), (Suns(75), &[Suns(300)]), (Emeralds(50), &[Emeralds(150)]),
    (Orbs(15), &[Glory(75)]), (Potion(1), &[Potion(2)]), (Gem(75_000), &[Gem(300_000)]), (Unique(1), &[Unique(2)]), (Suns(100), &[Suns(250)]),
    (Tears(35), &[Tears(100)]), (Potion(1), &[Potion(2)]), (Unique(1), &[Unique(2)]), (Clover(2), &[Mushroom(2)]), (Emeralds(50), &[Emeralds(150)]),
    (Orbs(15), &[Glory(75)]), (Potion(1), &[Potion(2)]), (Gem(100_000), &[Suns(3000)]), (Unique(1), &[Unique(2)]), (Suns(100), &[Suns(250)]),
];

/// Rewards of a milestone, counting from one. Which potion, colour and unique gem depends on the milestone.
pub fn prizes(mark: i64, paid: bool) -> Vec<Ware> {
    let (free, with_pass) = PRIZES[(mark - 1) as usize];
    let things = if paid { with_pass } else { &[free][..] };
    things.iter().zip(mark + i64::from(paid)..).map(|(thing, turn)| match *thing {
        Picks(count) => Ware::Picks(count),
        Gem(value) => Ware::Gem { value, colour: 1 + turn % 5 },
        Glory(count) => Ware::Glory(count),
        Orbs(count) => Ware::Orbs(count),
        Potion(count) => Ware::Potion(REWARD_POTIONS[turn as usize % REWARD_POTIONS.len()].into(), count),
        Unique(count) => Ware::Unique(1 + turn * 17 % UNIQUES, count),
        Emeralds(count) => Ware::Emeralds(count),
        Tears(count) => Ware::Tears(count),
        Suns(count) => Ware::Suns(count),
        Clover(count) => Ware::Artifact(1, count),
        Mushroom(count) => Ware::Artifact(3, count),
    }).collect()
}
