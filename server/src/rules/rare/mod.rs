//! Rare events, a few times a year: Guild Craziness, Gold Fever and Color Festival.
//!
//! What is in them and what it costs is from `docs/events.md`. In the original the dates are announced anew each time (`docs/calendar.md`), so
//! the calendar is put together from the known 2025 and 2026 runs, with the festivals placed between them by eye.

pub mod craze;
pub mod festival;
pub mod fever;

use serde::{Deserialize, Serialize};

use crate::clock::{DAY, date};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rare {
    Craze,
    Fever,
    /// Gem colour; zero means any, as long as it is the same for all.
    Festival(i64),
}
pub const RARES: [Rare; 8] =
    [Rare::Craze, Rare::Fever, Rare::Festival(0), Rare::Festival(1), Rare::Festival(2), Rare::Festival(3), Rare::Festival(4), Rare::Festival(5)];

/// Month and day of the start.
const CALENDAR: [(i64, i64, Rare); 14] = [
    (1, 12, Rare::Festival(2)), (1, 21, Rare::Craze), (2, 14, Rare::Fever), (3, 16, Rare::Festival(1)), (4, 10, Rare::Fever), (4, 21, Rare::Craze), (5, 18, Rare::Festival(4)),
    (6, 12, Rare::Fever), (7, 6, Rare::Festival(3)), (8, 3, Rare::Festival(2)), (8, 17, Rare::Festival(5)), (10, 5, Rare::Festival(0)), (11, 13, Rare::Fever), (12, 17, Rare::Craze),
];

impl Rare {
    /// Event name in saves and commands.
    pub fn id(self) -> &'static str {
        match self {
            Rare::Craze => "craze",
            Rare::Fever => "fever",
            Rare::Festival(colour) => ["festival", "red", "blue", "green", "yellow", "purple"][colour as usize],
        }
    }
    pub fn named(id: &str) -> Option<Rare> {
        RARES.into_iter().find(|rare| rare.id() == id)
    }
    pub fn title(self) -> &'static str {
        match self {
            Rare::Craze => "@GUILD_CRAZINESS_TITLE",
            Rare::Fever => "@FEVER_TITLE",
            Rare::Festival(colour) => ["@COLOR_FESTIVAL_TITLE", "Festival of red", "Festival of blue", "Festival of green", "Festival of yellow", "Festival of purple"][colour as usize],
        }
    }
    /// How many days it lasts.
    pub fn days(self) -> i64 {
        if self == Rare::Craze { 10 } else { 3 }
    }
}

/// What is on by the calendar at this moment, when it started and when it will end.
pub fn current(moment: f64) -> Option<(Rare, f64, f64)> {
    CALENDAR.iter().find_map(|(month, day, rare)| {
        let past = (0..rare.days()).find(|past| date(moment - *past as f64 * DAY) == (*month, *day))?;
        let starts = (moment / DAY).floor() * DAY - past as f64 * DAY;
        Some((*rare, starts, starts + rare.days() as f64 * DAY))
    })
}
