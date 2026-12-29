//! Thief Pass. Mission progress is seen from the account counters, and milestone rewards come as parcels.

use super::{answer, bazaar, hall, quests, user};
use crate::account::{Account, Pass, Task, What};
use crate::clock::{self, now};
use crate::msg;
use crate::proto::Msg;
use crate::rules::bazaar::Ware;
use crate::rules::goals::Goal;
use crate::rules::pass::{self as spec, BOOSTS, BOOST_MOST, BOOST_POINTS, BOOST_PRICE, BOOST_TOP, LESSON, MARKS, MOST, PREMIUM, PREMIUM_STARS, STARS};
use crate::rules::quests::{day, morning};
use crate::world::World;

// What to do: 1 is show
const BOOST: i64 = 2;
const BUY: i64 = 3;
const CLAIM: i64 = 4;
const FINISH: i64 = 5;
// A mission in the window
const RUNS: i64 = 1;
const DONE: i64 = 2;
const TAKEN: i64 = 3;
const FOR_ORBS: i64 = 2; // price kind, and 1 is for money
const PARCEL: i64 = 105;
const PREMIUM_PARCEL: i64 = 106;
const COSTUME: i64 = 9; // reward kind
const REFRESH_MS: i64 = 60_000; // how often an open window asks for fresh data

/// Between seasons there is no Pass button in the game.
pub fn opened(me: &Account) -> bool {
    me.learned(LESSON) && runs()
}
fn runs() -> bool {
    spec::season(now()).1 > now()
}

/// Whether the thief can manage such a task: one has no guild, another no Treasure Hall.
fn fits(world: &World, me: &Account, goal: Goal) -> bool {
    let in_guild = world.guild_of(&me.id).is_some();
    match goal {
        Goal::Mazes => quests::opened(me),
        Goal::GuildXp => in_guild,
        Goal::GlorySpent => in_guild && me.glory >= goal.need(STARS.len() - 1, me.level, 0),
        Goal::Returned => in_guild || !me.friends.is_empty(),
        Goal::Kept => hall::opened(me),
        _ => true,
    }
}

/// A new season starts from zero, a new day with new missions. Stars for completed ones are not lost.
pub fn settle(world: &World, me: &mut Account) {
    let (today, (season, _)) = (day(now()), spec::season(now()));
    if me.pass.day != today || me.pass.season != season || !opened(me) {
        claim_all(me);
    }
    if !opened(me) {
        me.pass.tasks.clear();
        return;
    }
    if me.pass.boost >= BOOST_MOST && me.pass.boost_until <= now() {
        me.pass.boost = BOOSTS[BOOSTS.len() - 2].0;
    }
    if me.pass.season != season {
        me.pass = Pass { season, ..Pass::default() };
    }
    if me.pass.day != today {
        me.pass.day = today;
        let (level, rating) = (me.level, me.rating());
        me.pass.tasks = spec::draw(|goal| fits(world, me, goal)).into_iter().enumerate()
            .map(|(tier, kind)| Task { kind, need: kind.need(tier, level, rating), from: me.total(kind), taken: false, missed: false }).collect();
    }
    award(me);
}

/// Rewards for the milestones the stars were enough for.
fn award(me: &mut Account) {
    let reached = spec::reached(me.pass.stars);
    let (level, season) = (me.level, me.pass.season);
    for premium in [false, true] {
        let given = if premium { me.pass.premium_given } else { me.pass.given };
        if given >= reached || premium && !me.pass.premium {
            continue;
        }
        let prizes: Vec<Ware> = (given + 1..=reached).flat_map(|mark| spec::prize(mark, premium, level, season)).collect();
        *(if premium { &mut me.pass.premium_given } else { &mut me.pass.given }) = reached;
        me.parcel(format!("pass-{season}-{reached}-{premium}"), What::Pass { pass: prizes, premium });
    }
}

/// Star bonus, percent.
pub fn bonus(me: &Account) -> i64 {
    spec::boost(me.pass.boost) + if me.pass.premium { PREMIUM_STARS } else { 0 }
}

/// Stars for a completed mission.
pub fn claim(me: &mut Account, tier: usize) -> bool {
    let ready = me.pass.tasks.get(tier).is_some_and(|task| !task.taken && me.done(task) >= task.need);
    if ready {
        me.pass.tasks[tier].taken = true;
        me.pass.stars = (me.pass.stars + STARS[tier] * (100 + bonus(me)) / 100).min(MOST);
        award(me);
    }
    ready
}

pub fn claim_all(me: &mut Account) {
    for tier in 0..me.pass.tasks.len() {
        claim(me, tier);
    }
}

/// How much it costs to finish a mission at once, if it is still in progress.
fn price(me: &Account, tier: usize, task: &Task) -> Option<i64> {
    let left = task.need - me.done(task);
    (!task.taken && left > 0).then(|| spec::hurry(tier, left, task.need))
}

/// Finish a mission for orbs.
pub fn finish(me: &mut Account, tier: usize) -> bool {
    let price = me.pass.tasks.get(tier).and_then(|task| price(me, tier, task));
    let paid = price.is_some_and(|price| me.pay_orbs(price));
    if paid {
        let task = &me.pass.tasks[tier];
        me.pass.tasks[tier].from = me.total(task.kind) - task.need;
    }
    paid
}

/// Premium until the end of the season. Rewards for passed milestones come at once.
pub fn buy(me: &mut Account) -> bool {
    let bought = opened(me) && !me.pass.premium && me.pay_orbs(PREMIUM);
    if bought {
        me.pass.premium = true;
        award(me);
    }
    bought
}

pub fn boost(me: &mut Account) -> bool {
    let bought = opened(me) && me.pass.boost < BOOST_MOST && me.pay_orbs(BOOST_PRICE);
    if bought {
        set_boost(me, me.pass.boost + BOOST_POINTS);
    }
    bought
}

pub fn set_boost(me: &mut Account, points: i64) {
    me.pass.boost = points.min(BOOST_MOST);
    me.pass.boost_until = if points >= BOOST_MOST { now() + BOOST_TOP } else { 0.0 };
}

// --- requests --------------------------------------------------------------------------------------------------------
fn ms(until: f64) -> i64 {
    ((until - now()).max(0.0) * 1000.0) as i64
}
fn orbs(price: i64) -> Msg {
    msg! { 1 => 1, 2 => price, 3 => 2 }
}

/// Pass settings (other events: `events::config`). It has: 1 is it running {1, 2 {1 in how many ms it starts, 2 in how many it ends}},
/// 2 premium price {1 kind, 4 how much}, 3 how often to refresh the window, 4 star bonus from premium, 5 the main premium reward.
pub fn config() -> Msg {
    let (season, ends) = spec::season(now());
    let runs = msg! { 1 => runs(), 2 => msg! { 1 => 0, 2 => ms(ends) }, 3 => LESSON };
    let pass = msg! {
        1 => runs, 2 => msg! { 1 => FOR_ORBS, 2 => "", 3 => "", 4 => PREMIUM }, 3 => REFRESH_MS, 4 => PREMIUM_STARS as f64 / 100.0,
        5 => msg! { 1 => COSTUME, 2 => 1, 9 => spec::costume(season) },
    };
    msg! { 11 => pass }
}

/// Reward bar: 1 stars, 2 total, 3 passed, 4 milestones {1 at how many stars, 2 rewards, 3 received}.
fn bar(me: &Account, premium: bool) -> Msg {
    let given = if premium { me.pass.premium_given } else { me.pass.given };
    let marks = (1..=MARKS).map(|mark| {
        msg! { 1 => spec::mark(mark), 2 => spec::prize(mark, premium, me.level, me.pass.season).iter().map(bazaar::reward).collect::<Vec<_>>(), 3 => mark <= given }
    });
    msg! { 1 => me.pass.stars, 2 => MOST, 3 => given == MARKS, 4 => marks.collect::<Vec<_>>() }
}

/// 1 missions {1 number, 2 kind, 3 difficulty, 4 how much is needed, 5 how much is left, 6 stars, 9 state, 10 price to finish}, 2 when new ones
/// come, ms, 4 rewards for everyone, 5 is premium bought, 6 premium rewards, 8 boost {1 points bought, 2 how many ms the last one lasts,
/// 3 how much a purchase gives, 4 price, 5 is it available for an ad, 6 how much an ad gives, 7 steps {1 from, 2 to, 3 bonus, 4 present}},
/// 10 current bonus, 11 parcels: the client picks them up itself.
fn message(me: &Account) -> Msg {
    let pass = &me.pass;
    let tasks = pass.tasks.iter().enumerate().map(|(tier, task)| {
        let left = task.need - me.done(task);
        let state = if task.taken { TAKEN } else if left == 0 { DONE } else { RUNS };
        msg! { 1 => tier.to_string(), 2 => spec::number(task.kind), 3 => tier + 1, 4 => task.need, 5 => left, 6 => STARS[tier] * (100 + bonus(me)) / 100, 9 => state, 10 => orbs(price(me, tier, task).unwrap_or(0)) }
    });
    let steps = BOOSTS.iter().enumerate().map(|(n, (points, percent))| {
        let from = n.checked_sub(1).map_or(0, |last| BOOSTS[last].0);
        msg! { 1 => from, 2 => *points, 3 => *percent as f64 / 100.0, 4 => pass.boost >= *points }
    });
    let boost = msg! { 1 => pass.boost, 2 => ms(pass.boost_until), 3 => BOOST_POINTS, 4 => orbs(BOOST_PRICE), 5 => false, 6 => 0, 7 => steps.collect::<Vec<_>>() };
    let parcels = me.parcels.iter().filter(|note| matches!(note.what, What::Pass { .. })).map(user::parcel);
    msg! {
        1 => tasks.collect::<Vec<_>>(), 2 => ((clock::real() + morning(now()) - now()) * 1000.0) as i64, 4 => bar(me, false), 5 => pass.premium, 6 => bar(me, true), 8 => boost,
        10 => bonus(me) as f64 / 100.0, 11 => parcels.collect::<Vec<_>>(),
    }
}

pub fn ask(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(152);
    let tier = order.text(2).parse().unwrap_or(usize::MAX);
    match order.int(1) {
        Some(BOOST) => boost(me),
        Some(BUY) => buy(me),
        Some(CLAIM) => claim(me, tier),
        Some(FINISH) => finish(me, tier),
        _ => false,
    };
    msg! { answer::PASS => message(me) }
}

/// Parcel with milestone rewards.
pub fn parcel(prizes: &[Ware], premium: bool) -> Msg {
    msg! { 2 => if premium { PREMIUM_PARCEL } else { PARCEL }, 31 => msg! { 1 => true, 2 => prizes.iter().map(bazaar::reward).collect::<Vec<_>>() } }
}
