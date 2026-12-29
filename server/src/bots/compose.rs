//! Raid to order: out of the thief's real attempts, one is assembled that matches what the server owner asks for. Each attempt starts
//! at the door anew, so the replay in the log stays correct.

use sim::Run;

use crate::account::Wish;

/// No more deaths can be ordered: after the seventh the game disables a trap on its own, and from there on it is a different home.
pub const DEATHS_MOST: usize = 6;

/// How many deaths the thief can survive if each time the weakest trap of the home does the damage. Even the last of them can end in failure.
pub fn endures(health: i64, harms: &[i64], won: bool) -> usize {
    let Some(least) = harms.iter().min().map(|least| (*least).max(1)) else { return 0 };
    let most = if won { (health - 1) / least } else { (health + least - 1) / least };
    (most.max(0) as usize).min(DEATHS_MOST)
}

/// `harm` - how much health a trap of this kind takes. `None` - not enough attempts yet.
pub fn compose(runs: &[Run], wish: &Wish, health: i64, harm: impl Fn(i32) -> i64) -> Option<Run> {
    let won = wish.won.or((wish.deaths == Some(0)).then_some(true)); // never died means made it through
    let asked = |run: &&Run| won.is_none_or(|won| run.won == won) && wish.deaths.is_none_or(|deaths| run.deaths.len() == deaths);
    if let Some(run) = runs.iter().find(asked) {
        return Some(run.clone());
    }
    let deaths = wish.deaths?;
    let win = runs.iter().find(|run| run.won && run.disarmed.is_empty());
    let mut falls: Vec<(i64, usize, &Run)> = runs.iter()
        .flat_map(|run| run.deaths.iter().take(DEATHS_MOST).enumerate().map(move |(n, death)| (death[2], n, run)))
        .map(|(kind, n, run)| (harm(kind), n, run)).collect();
    falls.sort_by_key(|(hurt, n, _)| (*hurt, *n)); // starting with weak traps: health must last through all of them
    falls.truncate(deaths);
    if falls.len() < deaths {
        return None;
    }
    let left = health - falls.iter().map(|(hurt, ..)| hurt).sum::<i64>();
    let last = falls.last().map_or(0, |(hurt, ..)| *hurt);
    let win = win.filter(|_| wish.won != Some(false) && left > 0);
    if win.is_none() && (wish.won == Some(true) || deaths == 0 || left + last <= 0) {
        return None;
    }
    falls.sort_by_key(|(_, n, _)| *n); // with each death the thief gets further
    let mut run = Run { won: win.is_some(), health: left.max(0) as i32, ..Run::default() };
    for (_, n, from) in falls {
        run.ways.push(from.ways[n].clone());
        run.ticks.push(from.ticks[n]);
        run.deaths.push(from.deaths[n]);
        run.dispelled = from.dispelled;
    }
    if let Some(win) = win {
        run.ways.extend(win.ways.last().cloned());
        run.ticks.extend(win.ticks.last());
        (run.crystals, run.dispelled) = (win.crystals, win.dispelled);
    }
    Some(run)
}
