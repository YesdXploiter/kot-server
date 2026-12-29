//! Weekend events: for a day or two something gets cheaper or more generous.
//!
//! The titles, texts, durations of 24 and 48 hours, the 40 % wheel and 10 % ritual discounts, the Bazaar's special wares and the mine's
//! "twice as fast" come from the game itself. The order by weekends, the other discounts and bonuses, and the durations with no number in
//! the text are made up.

use super::events::BOOSTER_TICKETS;
use super::throne::{ARTIFACTS, artifact_price};
use super::{cards, hall::ORBS_PER_EMERALD, maze, stars, totem};
use crate::clock::{DAY, HOUR};
use crate::msg;
use crate::proto::{Maybe, Msg};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rush {
    /// Everything that can be discounted is cheaper.
    Sale,
    Respins,
    Rituals,
    Stars,
    Bazaar,
    Cards,
    Mine,
    Tickets,
    Maze,
    Costumes,
}

pub struct Spec {
    pub rush: Rush,
    /// Event name in saves and commands.
    pub id: &'static str,
    pub hours: i64,
    /// The news item that hangs while the event runs.
    pub title: &'static str,
    pub text: &'static str,
}

pub const RUSHES: [Spec; 10] = [
    Spec { rush: Rush::Sale, id: "sale", hours: 48, title: "@DISCOUNT_EVENTS_HEADER", text: "@DISCOUNT_EVENTS_DESCRIPTION" },
    Spec { rush: Rush::Stars, id: "stars", hours: 48, title: "@NEWS_STAR_MASTER_WEEKEND_TITLE", text: "@NEWS_STAR_MASTER_WEEKEND_TEXT" },
    Spec { rush: Rush::Mine, id: "mine", hours: 48, title: "The mines are overcharged!", text: "@GOLD_MINE_RUSH" },
    Spec { rush: Rush::Respins, id: "respins", hours: 24, title: "@NEWS_2_57_RESPINS_TITLE", text: "@NEWS_2_57_RESPINS_TEXT" },
    Spec { rush: Rush::Bazaar, id: "bazaar", hours: 48, title: "@NEWS_BAZAAR_WEEKEND_TITLE", text: "@NEWS_BAZAAR_WEEKEND_TEXT" },
    Spec { rush: Rush::Tickets, id: "tickets", hours: 48, title: "More tickets!", text: "@TICKETS_RUSH" },
    Spec { rush: Rush::Rituals, id: "rituals", hours: 48, title: "@NEWS_2_57_SPEEDUP_TITLE", text: "@NEWS_2_57_SPEEDUP_TEXT" },
    Spec { rush: Rush::Costumes, id: "costumes", hours: 48, title: "Costume Master!", text: "@COSTUME_RUSH" },
    Spec { rush: Rush::Cards, id: "cards", hours: 48, title: "@NEWS_KEYCARDS_WEEKEND_TITLE", text: "@NEWS_KEYCARDS_WEEKEND_TEXT_IV" },
    Spec { rush: Rush::Maze, id: "maze", hours: 48, title: "The Maze is shining!", text: "@GOLD_LABIRYNTH_RUSH" },
];

/// How many times more the mine, the maze, ticket chests and the booster give.
pub const MORE: i64 = 2;
/// How many stars the wheel asks for during its event.
pub const FEWER_STARS: i64 = 3;

/// What a discount can apply to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    Ritual,
    /// Speeding up traps and upgrades.
    Work,
    /// Spinning the wheel again after a raid.
    Spin,
    Item,
    Card,
}

pub fn named(id: &str) -> Option<&'static Spec> {
    RUSHES.iter().find(|spec| spec.id == id)
}

/// What is running at this moment, when it began and when it will end. At midnight going into Saturday the next one in order begins: the big
/// event, which needs tickets, also runs on weekends.
pub fn current(moment: f64) -> Option<(&'static Spec, f64, f64)> {
    let day = (moment / DAY).floor() as i64 + 5; // 1 January 1970 is a Thursday, and we count the week from Saturday
    let starts = ((moment / DAY).floor() - (day % 7) as f64) * DAY;
    let spec = &RUSHES[(day / 7) as usize % RUSHES.len()];
    let ends = starts + spec.hours as f64 * HOUR;
    (moment < ends).then_some((spec, starts, ends))
}

impl Rush {
    /// Discount in percent.
    fn off(self, cut: Cut) -> i64 {
        match (self, cut) {
            (Rush::Cards, Cut::Card) => 50,
            (_, Cut::Card) => 0,
            (Rush::Sale | Rush::Respins, Cut::Spin) => 40,
            (Rush::Sale, _) | (Rush::Rituals, Cut::Ritual) => 10,
            _ => 0,
        }
    }
    pub fn price(self, cut: Cut, orbs: i64) -> i64 {
        (orbs * (100 - self.off(cut)) + 50) / 100
    }

    /// What changes in the game's settings. `left` is how many seconds of the event remain.
    pub fn config(self, left: f64) -> Msg {
        match self {
            Rush::Sale | Rush::Respins | Rush::Rituals => msg! { 159 => msg! { 1 => prices(Some(self)), 3 => (left * 1000.0) as i64 } },
            Rush::Maze => msg! { 130 => maze::spinners(MORE), 132 => maze::tears(MORE) },
            Rush::Cards => msg! { 188 => cards::config(|orbs| self.price(Cut::Card, orbs)) },
            _ => Msg::default(),
        }
    }
}

/// Orb prices: 1 one hour of ritual speed-up, 2 of trap or upgrade speed-up, 3 wheel respins, 4 magic items, 5 emerald. Each has its own
/// discount in percent.
pub fn prices(rush: Option<Rush>) -> Msg {
    let off = |cut| rush.map_or(0, |rush| rush.off(cut));
    let price = |cut, orbs| rush.map_or(orbs, |rush| rush.price(cut, orbs));
    let hour = |cut| msg! { 1 => price(cut, totem::ORBS_PER_HOUR), 2 => off(cut) };
    let items = ARTIFACTS.iter().map(|kind| msg! { 1 => *kind, 2 => Maybe(artifact_price(*kind).map(|orbs| price(Cut::Item, orbs))) }).collect::<Vec<_>>();
    msg! { 1 => hour(Cut::Ritual), 2 => hour(Cut::Work), 3 => msg! { 1 => totem::SPIN_PRICES.map(|orbs| price(Cut::Spin, orbs)).to_vec(), 2 => off(Cut::Spin) },
        4 => msg! { 1 => items, 2 => off(Cut::Item) }, 5 => msg! { 1 => ORBS_PER_EMERALD, 2 => 0 } }
}

/// Tickets for a booster step.
pub fn booster_tickets(rush: bool) -> i64 {
    BOOSTER_TICKETS * if rush { MORE } else { 1 }
}

const _: () = assert!(FEWER_STARS < stars::NEEDED);
