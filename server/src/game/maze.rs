//! The maze: entry with a key, tears for stars and the wheel.

use super::{answer, rush, spells, user};
use crate::account::{Account, MazeRun};
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::maze::{self as spec, Prize, TEARS, WHEEL};
use crate::rules::{quests::PARTS, rush::Rush, spells::Effect};
use crate::world::World;

/// A key is good for one pass, however it ends.
pub fn enter(me: &mut Account) -> bool {
    let ready = me.quests.parts >= PARTS;
    if ready {
        me.quests.parts = 0;
        me.maze = Some(MazeRun::default());
    }
    ready
}

/// The thief left the maze: the tears are theirs, and the wheel spins for the first time.
pub fn finish(me: &mut Account, stars: i64) {
    let Some(run) = &mut me.maze else { return };
    if run.prize.is_some() || stars < 1 {
        return;
    }
    run.prize = Some(spec::spin(me.level).into());
    let more = spells::strike(me, Effect::Maze).unwrap_or(0.0) as i64;
    me.tears += TEARS[stars.min(3) as usize - 1] * rush::times(me, Rush::Maze) + more;
    me.count("mazes", 1);
}

/// Spins the wheel again: the previous reward is lost.
pub fn spin_again(me: &mut Account) -> bool {
    let Some(price) = me.maze.as_ref().filter(|run| run.prize.is_some()).map(|run| spec::spin_price(run.spins)) else { return false };
    let paid = me.pay_orbs(price);
    if let Some(run) = me.maze.as_mut().filter(|_| paid) {
        *run = MazeRun { spins: run.spins + 1, prize: Some(spec::spin(me.level).into()) };
    }
    paid
}

/// Takes what came up and closes the maze.
pub fn close(me: &mut Account) {
    let prize = me.maze.take().and_then(|run| run.prize);
    let wheel = spec::wheel(me.level, rush::times(me, Rush::Maze));
    match wheel.iter().find(|sector| Some(sector.id) == prize.as_deref()).map(|sector| sector.prize) {
        Some(Prize::Gold(count)) => me.add_gold(count),
        Some(Prize::Orbs(count)) => me.orbs += count,
        Some(Prize::Tears(count)) => me.tears += count,
        Some(Prize::Picks(count)) => me.add_picks(count),
        None => {}
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 wheel kind, 2 the sector that came up, 3 respin price.
fn spinner(me: &Account) -> Vec<Msg> {
    let run = me.maze.as_ref().and_then(|run| Some((run, run.prize.as_ref()?)));
    run.map(|(run, prize)| msg! { 1 => WHEEL, 2 => prize, 3 => spec::spin_price(run.spins) }).into_iter().collect()
}

pub fn start(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    enter(me);
    user::fresh(world, me)
}

/// The client sends the stars and replaces its money with the values sent back.
pub fn result(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    finish(me, ask.sub(91).int(1).unwrap_or(0));
    msg! { answer::MAZE => msg! { 1 => Maybe(user::info(world, me).get(user::MONEY).cloned()), 2 => spinner(me) } }
}

pub fn respin(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    spin_again(me);
    msg! { answer::MAZE_SPIN => msg! { 1 => spinner(me) } }
}

pub fn collect(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    close(me);
    user::fresh(world, me)
}
