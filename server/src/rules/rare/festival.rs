//! Color Festival: a ritual of three gems of one colour gives more rating. Numbers are from `docs/events.md`.

/// The bonus to the gems' sum, how many are needed and how many totem slots it works in.
pub const SHARE: f64 = 0.25;
pub const GEMS: usize = 3;

/// Whether gems of these colours fit.
pub fn fits(wanted: i64, colours: &[i64]) -> bool {
    colours.len() == GEMS && colours.iter().all(|colour| *colour == colours[0]) && (wanted == 0 || colours[0] == wanted)
}

/// The festival setting counts colours differently from gems: green and purple are swapped in it.
pub fn number(colour: i64) -> i64 {
    match colour {
        3 => 5,
        5 => 3,
        colour => colour,
    }
}
