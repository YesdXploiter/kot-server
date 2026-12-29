//! Randomness: short names for frequent rolls.

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

pub fn chance(share: f64) -> bool {
    rand::rng().random::<f64>() < share
}

pub fn uniform(least: f64, most: f64) -> f64 {
    least + (most - least) * rand::rng().random::<f64>()
}

/// An integer from `least` to `most` inclusive.
pub fn between(least: i64, most: i64) -> i64 {
    rand::rng().random_range(least..=most.max(least))
}

/// An integer from zero and less than `count`.
pub fn below(count: usize) -> usize {
    rand::rng().random_range(0..count.max(1))
}

pub fn pick<T>(items: &[T]) -> Option<&T> {
    (!items.is_empty()).then(|| &items[below(items.len())])
}

pub fn shuffle<T>(items: &mut [T]) {
    for n in (1..items.len()).rev() {
        items.swap(n, below(n + 1));
    }
}

/// Randomness that is always the same for this name and number.
pub fn fixed(name: &str, number: u64) -> StdRng {
    StdRng::seed_from_u64(name.bytes().fold(number, |seed, byte| seed.wrapping_mul(31).wrapping_add(byte.into())))
}

/// `count` different elements in random order.
pub fn sample<T: Clone>(items: &[T], count: usize) -> Vec<T> {
    let mut all = items.to_vec();
    shuffle(&mut all);
    all.truncate(count);
    all
}

/// An index by weights.
pub fn weighted(weights: &[f64]) -> usize {
    let mut left = uniform(0.0, weights.iter().sum());
    for (n, weight) in weights.iter().enumerate() {
        left -= weight;
        if left < 0.0 && *weight > 0.0 {
            return n;
        }
    }
    weights.iter().rposition(|weight| *weight > 0.0).unwrap_or(0)
}

pub fn gauss(middle: f64, spread: f64) -> f64 {
    let (a, b) = (1.0 - uniform(0.0, 1.0), uniform(0.0, 1.0));
    middle + spread * (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
}

/// How long to wait for an event that happens on average once per `mean`.
pub fn wait(mean: f64) -> f64 {
    -mean * (1.0 - uniform(0.0, 1.0)).ln()
}

/// "Player ID": a hash sign and random letters and digits, without lookalikes (0 and O, 1 and I).
pub fn code() -> String {
    let signs = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    std::iter::once('#').chain((0..8).map(|_| signs[below(signs.len())] as char)).collect()
}

/// A random key of `bytes` bytes in hexadecimal.
pub fn token(bytes: usize) -> String {
    (0..bytes).map(|_| format!("{:02x}", rand::rng().random::<u8>())).collect()
}
