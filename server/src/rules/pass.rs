//! Thief Pass: a season with daily missions. Missions give stars, stars give milestone rewards, and premium buyers get twice as many.
//!
//! The window and mission kinds are from the game itself. Stars for missions, the price to finish, boost, premium price, distance between
//! milestones and the rewards of the first ten are from videos (`docs/numbers.md`). In the original premium cost money, but was also sold for
//! orbs. The number of milestones, the rewards of the next thirty and the growth with level are made up from these samples.

use super::bazaar::Ware;
use super::costumes::{self, Way};
use super::goals::Goal;
use super::{rules, totem};
use crate::clock::DAY;
use crate::luck;

/// Opens right after the lesson about the costume machine (`docs/original.md`).
pub const LESSON: i64 = costumes::LESSON;
/// The original's calendar: seasons of 28 days with a three-day break between them, the next one starts
/// on January 3, 2027 (`docs/calendar.md`).
const FIRST: f64 = 1_798_934_400.0;
pub const SEASON: f64 = 28.0 * DAY;
pub const REST: f64 = 3.0 * DAY;
/// Premium for one season, orbs.
pub const PREMIUM: i64 = 1000;
/// The old premium price: in the original it is always discounted.
pub const PREMIUM_BEFORE: i64 = 5000;
/// By how many percent more stars missions give with premium, on top of the boost.
pub const PREMIUM_STARS: i64 = 100;

/// How many milestones in total. Premium in the original has eighty rewards: two per milestone.
pub const MARKS: i64 = 40;
/// All stars of a season.
pub const MOST: i64 = mark(MARKS);
/// At how many stars the milestone with this number is: four hundred apart up to the first three, then six hundred.
pub const fn mark(number: i64) -> i64 {
    let far = if number > 3 { number - 3 } else { 0 };
    400 * (number - far) + 600 * far
}
/// How many milestones are passed with this many stars.
pub fn reached(stars: i64) -> i64 {
    (1..=MARKS).take_while(|number| mark(*number) <= stars).count() as i64
}

/// Missions of the day, from easy to hard: how many stars they give and for how many orbs they finish at once while nothing is done.
pub const STARS: [i64; 3] = [100, 200, 500];
const HURRY: [i64; 3] = [25, 50, 75];
/// The more is done, the cheaper it is to finish.
pub fn hurry(tier: usize, left: i64, need: i64) -> i64 {
    (HURRY[tier] as f64 * left as f64 / need.max(1) as f64).ceil().max(1.0) as i64
}

/// Boost until the end of the season: each purchase gives this many points.
pub const BOOST_POINTS: i64 = 50;
pub const BOOST_PRICE: i64 = 20;
/// Steps: how many points are needed and by how many percent more stars. The last one is temporary, so the game writes; how long it holds
/// is made up.
pub const BOOSTS: [(i64, i64); 4] = [(50, 10), (100, 20), (250, 30), (500, 50)];
pub const BOOST_MOST: i64 = BOOSTS[BOOSTS.len() - 1].0;
pub const BOOST_TOP: f64 = DAY;
pub fn boost(points: i64) -> i64 {
    BOOSTS.iter().rfind(|(least, _)| points >= *least).map_or(0, |(_, percent)| *percent)
}

/// What deeds can be missions and their protocol numbers.
const GOALS: [(Goal, i64); 15] = [
    (Goal::Stones, 1), (Goal::Rituals, 2), (Goal::Gold, 3), (Goal::Crystals, 4), (Goal::GuildXp, 5), (Goal::Merged, 6), (Goal::Kept, 7), (Goal::Flawless, 8),
    (Goal::Stars, 9), (Goal::Mazes, 10), (Goal::Skulls, 11), (Goal::Sober, 12), (Goal::Returned, 13), (Goal::GlorySpent, 14), (Goal::GoldSpent, 15),
];

pub fn number(goal: Goal) -> i64 {
    GOALS.iter().find(|(one, _)| *one == goal).map_or(0, |(_, number)| *number)
}

/// Missions of a new day, all different, from those this thief can manage. The maze is only ever a hard one.
pub fn draw(fits: impl Fn(Goal) -> bool) -> [Goal; 3] {
    let mut goals: Vec<Goal> = GOALS.iter().map(|(goal, _)| *goal).filter(|goal| fits(*goal)).collect();
    luck::shuffle(&mut goals);
    if let Some(place) = goals[..2].iter().position(|goal| *goal == Goal::Mazes) {
        goals.swap(place, 2);
    }
    [goals[0], goals[1], goals[2]]
}

/// Season number from one and when it ends, and during a break, when it ended. The first one on the server started before the calendar.
pub fn season(moment: f64) -> (i64, f64) {
    let number = ((moment - FIRST) / (SEASON + REST)).floor().max(0.0);
    (number as i64 + 1, FIRST + number * (SEASON + REST) + SEASON)
}

/// The season costume is the premium reward. These are costumes of past events, there is no other way to get them.
pub fn costume(season: i64) -> &'static str {
    let gone: Vec<_> = rules().costumes.iter().filter(|one| one.way == Way::Gift && !super::blessings::GODS.iter().any(|god| super::blessings::costume(*god) == one.id)).collect();
    gone.get((season - 1).rem_euclid(gone.len().max(1) as i64) as usize).map_or(costumes::START, |one| &one.id)
}
/// The milestone it sits on.
const COSTUME: i64 = 5;

/// Rewards at a milestone, counting from one. They repeat by tens, with more Suns every ten.
pub fn prize(mark: i64, premium: bool, level: i64, season: i64) -> Vec<Ware> {
    let ten = (mark - 1) / 10;
    // By level forty-five gems are twice as expensive and there are a quarter more emeralds
    let grown = |full: i64, part: i64| full + full * (level.clamp(9, 45) - 9) / 36 / part;
    let one = |free: Ware, paid: Ware| if premium { paid } else { free };
    let potion = |shift: i64, count| Ware::Potion(totem::REWARD_POTIONS[((mark + shift) % 5) as usize].into(), count);
    let colour = 1 + (mark + season) % 5;
    let gem = |value| Ware::Gem { value, colour };
    let ware = match (mark - 1) % 10 + 1 {
        _ if mark == MARKS => one(Ware::Orbs(50), Ware::Orbs(200)),
        _ if mark == COSTUME && premium => return vec![Ware::Costume(costume(season).into()), potion(0, 2)],
        1 => one(Ware::Picks(50), Ware::Picks(200)),
        2 => one(gem(grown(25_000, 1)), gem(grown(50_000, 1))),
        3 | 7 => one(potion(0, 1), potion(0, 4)),
        4 => one(Ware::Emeralds(grown(100, 4)), Ware::Orbs(50)),
        5 => one(Ware::Suns(50 + 50 * ten), Ware::Suns(150 + 100 * ten)),
        6 => one(Ware::Artifact(1 + ten.min(2), 1), Ware::Artifact(2 + ten.min(2), 1)),
        8 => one(Ware::Suns(100 + 50 * ten), Ware::Suns(250 + 175 * ten)),
        9 => one(Ware::Tears(100 + 50 * ten.min(1)), Ware::Orbs(50)),
        _ => one(Ware::Gold(grown(25_000, 1)), Ware::Gold(grown(50_000, 1))),
    };
    vec![ware]
}
