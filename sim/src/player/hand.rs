//! Hand and eye: how far off the thief is when he looks and when he spam-taps.

use std::f64::consts::TAU;

use rand::Rng;
use rand::rngs::StdRng;

/// Spread of the hand in steps: for a newcomer (skill 0) and a master (skill 1).
const CLUMSY: f64 = 7.0;
const SHARP: f64 = 1.0;

/// Each death gets the hand used to the dungeon, but not endlessly.
const LEARN: f64 = 0.93;
const LEARN_MOST: f64 = 0.6;

/// How often a newcomer misses three times worse than usual.
const SLIP: f64 = 0.03;

/// How much coarser the eye is than the hand: guessing when a cannon will fire is harder than tapping in time.
const EYE: f64 = 1.5;
const RECALL: f64 = 0.6; // after each death the eye gets this many times more accurate: traps move the same way as last time

/// Tension is the probability of a miss: higher for a weak or tired player and where the window is narrow. With this share of it the player
/// spam-taps the jump, with one to this many extra taps.
const NERVES: f64 = 0.8;
const BURST: usize = 3;

/// How many steps between taps when spam-tapping.
const HURRY: [i32; 2] = [6, 10];

/// The player's hand.
pub(super) struct Hand {
    pub(super) skill: f64,
    pub(super) luck: StdRng,
    pub(super) deaths: i32,
    /// How many deaths the ghost's hint is worth.
    pub(super) lessons: i32,
    /// How many times slower the game runs.
    pub(super) slower: f64,
    /// Randomness for the eye and extra taps is separate: where they play no part, the run does not change because of them. A calm one has none.
    pub(super) nerves: Option<StdRng>,
}

impl Hand {
    fn spread(&self) -> f64 {
        CLUMSY * (SHARP / CLUMSY).powf(self.skill) * LEARN.powi(self.deaths + self.lessons).max(LEARN_MOST) / self.slower
    }

    /// By how many steps he missed.
    pub(super) fn error(&mut self) -> f64 {
        let slip = if self.luck.random::<f64>() < SLIP * (1.0 - self.skill) { 3.0 } else { 1.0 };
        self.spread() * slip * gauss(&mut self.luck)
    }

    /// How often a tap aimed at step on lands in the window.
    pub(super) fn chance(&self, on: i32, (low, high): (i32, i32)) -> f64 {
        let size = self.spread() * 2f64.sqrt();
        (erf(((high - on) as f64 + 0.5) / size) - erf(((low - on) as f64 - 0.5) / size)) / 2.0
    }

    /// By how many steps the eye misjudges trap timing.
    pub(super) fn blur(&self) -> f64 {
        EYE * self.spread() * RECALL.powi(self.deaths + self.lessons)
    }

    /// How often the eye guesses the time, if the traps could run this many steps earlier or later.
    pub(super) fn sees(&self, (early, late): (i32, i32)) -> f64 {
        let size = self.blur() * 2f64.sqrt();
        (erf((late as f64 + 0.5) / size) - erf((early as f64 - 0.5) / size)) / 2.0
    }

    /// Extra taps around the tap press: before and after it. The higher the tension, the more frequent and numerous they are.
    pub(super) fn fidget(&mut self, press: i32, tension: f64) -> [Vec<i32>; 2] {
        let mut taps = [Vec::new(), Vec::new()];
        let Some(luck) = self.nerves.as_mut() else { return taps };
        if luck.random::<f64>() >= NERVES * tension {
            return taps;
        }
        let count = 1 + (1..BURST).filter(|_| luck.random::<f64>() < tension).count();
        for _ in 0..count {
            let late = luck.random_range(0..=1);
            let gap = (luck.random_range(HURRY[0]..=HURRY[1]) as f64 / self.slower) as i32;
            let last = taps[late].last().copied().unwrap_or(press);
            taps[late].push(if late == 1 { last + gap } else { last - gap });
        }
        taps[0].reverse();
        taps
    }

    /// Patience: the more deaths at the same place and the weaker the player, the sooner he quits.
    pub(super) fn gives_up(&mut self, stuck: i32) -> bool {
        self.luck.random::<f64>() < (0.01 + 0.03 * stuck as f64) * (1.3 - self.skill)
    }
}

/// A random deviation: usually no more than one, rarely up to three.
pub fn gauss(luck: &mut StdRng) -> f64 {
    let (far, turn): (f64, f64) = (1.0 - luck.random::<f64>(), luck.random());
    (-2.0 * far.ln()).sqrt() * (TAU * turn).cos()
}

/// Error function, the Abramowitz and Stegun approximation: accuracy 0.0000002.
fn erf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let sum = [1.061405429, -1.453152027, 1.421413741, -0.284496736, 0.254829592].iter().fold(0.0, |sum, part| sum * t + part) * t;
    (1.0 - sum * (-x * x).exp()).copysign(x)
}

/// Where the player aims: a step and a window around it. Without a window - just run up to this step.
#[derive(Clone, Copy)]
pub(super) struct Aim {
    pub(super) on: i32,
    pub(super) window: Option<(i32, i32)>,
}

impl Aim {
    pub(super) fn risk(&self, hand: &Hand) -> f64 {
        self.window.map_or(0.0, |window| 1.0 - hand.chance(self.on, window))
    }
}
