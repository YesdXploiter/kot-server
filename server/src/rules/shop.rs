//! The shop: what it holds today. Daily deals and the Thief Pass are from the original (`docs/numbers.md`), the other offers and prices are
//! made up; there is nothing to sell orbs for, as the server takes no money.

use super::bazaar::Ware;
use super::costumes::{Costume, Way};
use super::events::Event;
use super::skins::{Door, Skin};
use super::throne::GOLD_PER_ORB;
use super::{costumes, pass, rules, totem};
use crate::clock::DAY;

/// Gifts appear together with the Thief Pass (`docs/original.md`).
pub const GIFT_LESSON: i64 = costumes::LESSON;
pub const PASS: &str = "pass"; // number of the offer with the Thief Pass premium
pub const GIFT_ORBS: i64 = 5;
const GOLD: [i64; 2] = [10_000, 50_000];
const POTIONS: (i64, i64) = (5, 30); // potions of one kind and the price; one by one it is 35 orbs
const DEAL_POTIONS: usize = 4; // potion kinds in the deal; which ones varied in the original
const SUNS: [(&str, i64, i64, i64); 2] = [("@OFFER_SUNS_GOOD", 300, 0, 60), ("@OFFER_SUNS_EXCELLENT", 1000, 1, 200)]; // Suns, Supersuns and price: the original sold them for money
const COSTUME: (f64, i64) = (3.0, 2999); // how many days one special costume is on sale, and the price

pub enum Goods {
    /// Daily gift: orbs.
    Gift(i64),
    Wares(Vec<Ware>),
    /// One of these, with equal chances. What was already won does not drop again.
    Chance { wares: Vec<Ware>, got: Vec<usize>, next: usize },
    Costume(&'static Costume),
    /// Upgraded door for a dungeon skin.
    Door(&'static Skin),
    /// The next step of an event booster together with tickets.
    Booster(Event, usize, i64),
    /// Gold Rush sticks.
    Sticks(i64),
    /// Thief Pass premium: without this offer the button in its window does not work.
    Pass,
}

pub enum Price {
    Free,
    Orbs(i64),
    /// Festival souvenirs: kind and how many.
    Coins(usize, i64),
}

/// Shop tab.
#[derive(Clone, Copy, PartialEq)]
pub enum Shelf {
    Main,
    Event,
    Feast,
}

pub struct Offer {
    pub id: String,
    pub title: &'static str,
    pub goods: Goods,
    pub price: Price,
    /// How many orbs it costs without the discount.
    pub before: Option<i64>,
    pub from: f64,
    pub until: f64,
    pub shelf: Shelf,
}

impl Offer {
    pub fn new(id: impl Into<String>, title: &'static str, goods: Goods, price: Price, (from, until): (f64, f64)) -> Offer {
        Offer { id: id.into(), title, goods, price, before: None, from, until, shelf: Shelf::Main }
    }
    pub fn on(self, shelf: Shelf) -> Offer {
        Offer { shelf, ..self }
    }
    /// With the old price.
    pub fn cheaper(self, before: impl Into<Option<i64>>) -> Offer {
        Offer { before: before.into(), ..self }
    }

    /// Price in orbs, if orbs are what it takes.
    pub fn orbs(&self) -> Option<i64> {
        if let Price::Orbs(orbs) = self.price { Some(orbs) } else { None }
    }
    /// Discount in percent, rounded up: the game computes the old price from it by itself and drops the fraction.
    pub fn cut(&self) -> Option<i64> {
        self.before.map(|before| (100.0 * (1.0 - self.orbs().unwrap_or(0) as f64 / before as f64)).ceil() as i64)
    }
}

/// Start of a daily deal's number: it is sold once, and the "Chanced Bundle" as long as something is left in it.
pub const DEAL: &str = "deal";

/// Daily deals rotate in a circle. Contents and prices are from the original, but there they appeared whenever the game decided.
fn deal(number: usize, level: i64) -> (&'static str, Goods, i64, Option<i64>) {
    let potions = |count| Goods::Wares(totem::REWARD_POTIONS[..DEAL_POTIONS].iter().map(|name| Ware::Potion((*name).into(), count)).collect());
    let chance = |wares| Goods::Chance { wares, got: vec![], next: 0 };
    let gem = |value: i64| Ware::Gem { value, colour: (number as i64 + value) % totem::COLOURS.len() as i64 + 1 };
    // At level 45 there are 5.5 times more picks, and the price is 2.4 times higher. Growth between levels 11 and 45 is made up as linear
    let grown = |value: i64, most: f64| ((value as f64 * (1.0 + (most - 1.0) * (level - 11).clamp(0, 34) as f64 / 34.0)) / 10.0).round() as i64 * 10;
    match number % 5 {
        0 => ("@OFFER_DISCOUNT_1", potions(5), 100, Some(140)),
        1 => ("@CHANCED_OFFER_TITLE", chance([150, 250, 300, 400, 500].map(|picks| Ware::Picks(grown(picks, 5.5))).into()), grown(50, 2.4), None),
        2 => ("@OFFER_POPUP_HEADER", Goods::Wares(vec![Ware::Picks(50), gem(50_000), gem(35_000), gem(35_000)]), 150, Some(1000)),
        3 => ("@OFFER_DISCOUNT_2", potions(10), 140, Some(280)),
        _ => ("@CHANCED_OFFER_TITLE", chance(vec![gem(38_888), gem(77_777), gem(155_555), Ware::Picks(1000)]), 150, None),
    }
}

/// Start of the day or other period this moment falls into.
fn start(moment: f64, length: f64) -> f64 {
    (moment / length).floor() * length
}

/// The day this moment falls into.
fn today(moment: f64) -> (f64, f64) {
    (start(moment, DAY), start(moment, DAY) + DAY)
}

/// A door for a skin the player already has.
pub fn door(skin: &'static Skin, door: &Door, moment: f64) -> Offer {
    Offer::new(format!("door-{}", skin.id), skin.title, Goods::Door(skin), Price::Orbs(door.orbs), today(moment))
}

/// The gift's number changes every day: it shows whether today's has been taken.
pub fn offers(moment: f64, level: i64) -> Vec<Offer> {
    let day = |id: String, title, goods, orbs| Offer::new(id, title, goods, Price::Orbs(orbs), today(moment));
    let number = (moment / DAY).floor() as usize;
    let mut list = vec![Offer::new(format!("gift{number}"), "@OFFER_DAILYGIFT_FREE", Goods::Gift(GIFT_ORBS), Price::Free, today(moment))];
    let (title, goods, orbs, before) = deal(number, level);
    list.push(day(format!("{DEAL}{number}"), title, goods, orbs).cheaper(before));
    let special: Vec<&Costume> = rules().costumes.iter().filter(|one| one.way == Way::Offer).collect();
    let length = COSTUME.0 * DAY;
    let from = start(moment, length);
    if let Some(one) = special.get((from / length) as usize % special.len().max(1)) {
        list.push(Offer::new(&*one.id, "Special costume", Goods::Costume(one), Price::Orbs(COSTUME.1), (from, from + length)));
    }
    let ends = pass::season(moment).1;
    list.push(Offer::new(PASS, "@THIEF_PASS_PREMIUM_TITLE", Goods::Pass, Price::Orbs(pass::PREMIUM), (moment.min(ends - pass::SEASON), ends)).cheaper(pass::PREMIUM_BEFORE));
    list.push(day("potions".into(), "Potion of the day", Goods::Wares(vec![Ware::Potion(totem::REWARD_POTIONS[number % totem::REWARD_POTIONS.len()].into(), POTIONS.0)]), POTIONS.1));
    list.extend(GOLD.map(|gold| day(format!("gold{gold}"), "@GOLD_NAME", Goods::Wares(vec![Ware::Gold(gold)]), gold / GOLD_PER_ORB)));
    list.extend(SUNS.map(|(title, suns, strong, orbs)| {
        let wares = [(suns, Ware::Suns as fn(i64) -> Ware), (strong, Ware::Strong)].into_iter().filter(|(count, _)| *count > 0).map(|(count, ware)| ware(count)).collect();
        day(format!("suns{suns}"), title, Goods::Wares(wares), orbs)
    }));
    list
}
