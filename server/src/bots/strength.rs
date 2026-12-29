//! Bot strength: skill grows while the bot plays, but not above its ceiling; the longer it is in the game, the more tired it gets; and it
//! plays each level now a bit better, now a bit worse.

use super::Script;
use crate::account::{Account, Stock};
use crate::clock::{HOUR, now};
use crate::luck;
use crate::rules::bots as spec;

/// How much stamina there is now, from 0 to 1. It comes back while the bot is out of the game.
pub fn energy(script: &Script) -> f64 {
    let rested = if script.online { 0.0 } else { (now() - script.energy.at).max(0.0) / HOUR / spec::REST };
    (script.energy.left + rested).min(1.0)
}

/// How well the bot plays on average: without stamina only part of the skill remains.
pub fn form(script: &Script) -> f64 {
    script.skill * (spec::TIRED + (1.0 - spec::TIRED) * energy(script))
}

/// The strength with which it will play the next level.
pub fn strength(bot: &Account) -> f64 {
    let Some(script) = &bot.script else { return 0.5 };
    (form(script) + script.swing * luck::gauss(0.0, 0.5).clamp(-1.0, 1.0)).clamp(0.0, 1.0)
}

/// The bot has spent this many more seconds in the game: got a bit tired and learned a bit.
pub fn play(script: &mut Script, seconds: f64) {
    let hours = seconds / HOUR;
    script.energy = Stock { left: (script.energy.left - hours / spec::ENDURANCE).max(0.0), at: now() + seconds };
    script.skill += (script.peak - script.skill).max(0.0) * (1.0 - (-hours / spec::LEARNING).exp());
}

/// Came into the game: plays with whatever stamina has come back.
pub fn wake(script: &mut Script) {
    script.energy = Stock { left: energy(script), at: now() };
}
