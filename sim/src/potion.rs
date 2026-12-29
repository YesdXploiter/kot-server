//! Potions: what a player can drink before a raid and how it changes the run. The rules are taken from the code of game 2.85, except the
//! ghost: the game only shows someone else's run, and how much it gives the player is an assumption.

/// A potion that changes the run itself. Double gold does not affect running, so it is not here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Potion {
    /// Switches off one trap for the whole raid: the one deaths came from most often, and before the first death - the one with the lowest index.
    Disarm,
    /// The game skips every second step: the thief and the traps are twice as slow, while the player's hand is the same.
    Slow,
    /// Five more run behind the thief, see `band`.
    Gang,
    /// The ghost shows the way to the chest even before the first attempt.
    Ghost,
}

/// Time runs this many times slower.
pub const SLOWER: f64 = 2.0;
/// Watching the ghost is like dying this many times yourself: the way is already familiar.
pub const GHOST_LESSONS: i32 = 3;
