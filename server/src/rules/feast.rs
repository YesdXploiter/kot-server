//! Postcard festival, four holidays a year. Souvenirs buy postcards, which are left in robbed dungeons to get other souvenirs, and those are
//! exchanged for gifts in the shop. Rules, postcards, souvenirs and gift names are from the game's texts and pictures. Prices, rewards and
//! holiday dates were not found and are made up; all that is known is that this year's winter one was extended to January 3.

use super::bazaar::Ware;
use crate::clock::{DAY, date};

/// A souvenir: name and picture from `content/feast`.
pub struct Coin {
    pub title: &'static str,
    pub picture: &'static str,
}
const fn coin(title: &'static str, picture: &'static str) -> Coin {
    Coin { title, picture }
}
/// Kinds of souvenirs. Kind zero buys postcards, the others are given for sent ones.
pub const COINS: usize = 4;

pub struct Feast {
    pub id: &'static str,
    pub title: &'static str,
    /// Start month and day and how many days it runs.
    pub starts: (i64, i64),
    pub days: i64,
    pub coins: [Coin; COINS],
    /// The holiday's own postcards; `COMMON` are added to them.
    pub cards: &'static [i64],
    /// A costume sold only here.
    pub costume: &'static str,
}

pub const FEASTS: [Feast; 4] = [
    Feast { id: "winter", title: "@STRING_CC_2023_SHOPTAB", starts: (12, 19), days: 16, cards: &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 30, 31, 32], costume: "santa_xmas_2021",
        coins: [coin("@STRING_CC_CURRENCY_SNOWBALLS", "snowball"), coin("@STRING_CC_CURRENCY_XMAS_HATS", "hat"), coin("@STRING_CC_CURRENCY_STOCKINGS", "sock"), coin("@STRING_CC_CURRENCY_BELLS", "bell")] },
    Feast { id: "love", title: "Festival of Love", starts: (2, 7), days: 10, cards: &[22, 23, 24, 25, 26, 27, 28, 29], costume: "8years_kt",
        coins: [coin("@STRING_CC_CURRENCY_ROSES_VDAY_2023", "rose"), coin("@STRING_CC_CURRENCY_TEDDYBEAR_VDAY_2023", "bear"), coin("@STRING_CC_CURRENCY_RINGS_VDAY_2023", "ring"), coin("@STRING_CC_CURRENCY_ARROWS_VDAY_2023", "arrow")] },
    Feast { id: "birthday", title: "Birthday", starts: (2, 19), days: 10, cards: &[33, 34, 35], costume: "10years_kt",
        coins: [coin("@STRING_CC_CURRENCY_4_BDAY_2025", "candy"), coin("@STRING_CC_CURRENCY_2_BDAY_2025", "doughnut"), coin("@STRING_CC_CURRENCY_1_BDAY_2025", "icecream"), coin("@STRING_CC_CURRENCY_3_BDAY_2025", "cake")] },
    Feast { id: "summer", title: "Midsummer", starts: (6, 19), days: 16, cards: &[36, 37, 38], costume: "druid",
        coins: [coin("@STRING_CC_CURRENCY_1_MIDSUM_2025", "watermelon"), coin("@STRING_CC_CURRENCY_3_MIDSUM_2025", "shell"), coin("@STRING_CC_CURRENCY_2_MIDSUM_2025", "starfish"), coin("@STRING_CC_CURRENCY_4_MIDSUM_2025", "banana")] },
];

pub fn named(id: &str) -> Option<&'static Feast> {
    FEASTS.iter().find(|feast| feast.id == id)
}

/// What is on by the calendar at this moment, when it started and when it will end.
pub fn current(moment: f64) -> Option<(&'static Feast, f64, f64)> {
    FEASTS.iter().find_map(|feast| {
        let past = (0..feast.days).find(|past| date(moment - *past as f64 * DAY) == feast.starts)?;
        let starts = (moment / DAY).floor() * DAY - past as f64 * DAY;
        Some((feast, starts, starts + feast.days as f64 * DAY))
    })
}

// --- postcards--------------------------------------------------------------------------------------------------------
/// Postcards for any holiday.
const COMMON: [i64; 9] = [13, 14, 15, 16, 17, 18, 19, 20, 21];

/// Titles by numbers from one.
const TITLES: [&str; 38] = [
    "@STRING_CC_1_NAME", "@STRING_CC_2_NAME", "@STRING_CC_3_NAME", "@STRING_CC_4_NAME", "@STRING_CC_5_NAME", "@STRING_CC_6_NAME", "@STRING_CC_7_NAME", "@STRING_CC_8_NAME", "@STRING_CC_9_NAME",
    "@STRING_CC_10_NAME", "@STRING_CC_11_NAME", "@STRING_CC_12_NAME", "@STRING_CC_13_NAME", "@STRING_CC_14_NAME", "@STRING_CC_15_NAME",
    "@STRING_CC_16_NAME", "@STRING_CC_17_NAME", "@STRING_CC_18_NAME", "@STRING_CC_19_NAME", "@STRING_CC_20_NAME", "@STRING_CC_21_NAME",
    "@STRING_CC_22_NAME_VDAY_2023", "@STRING_CC_23_NAME_VDAY_2023", "@STRING_CC_24_NAME_VDAY_2023", "@STRING_CC_25_NAME_VDAY_2023", "@STRING_CC_26_NAME_VDAY_2023", "@STRING_CC_27_NAME_VDAY_2023", "@STRING_CC_28_NAME_VDAY_2023", "@STRING_CC_29_NAME_VDAY_2023",
    "@STRING_CC_30_NAME_XMAS_2024", "@STRING_CC_31_NAME_XMAS_2024", "@STRING_CC_32_NAME_XMAS_2024", "@STRING_CC_32_NAME_XMAS_2024", "@STRING_CC_34_NAME_BDAY_2024", "@STRING_CC_35_NAME_BDAY_2024", "@STRING_CC_36_NAME_BDAY_2024", "@STRING_CC_37_NAME_BDAY_2024", "@STRING_CC_38_NAME_BDAY_2024",
];
/// Epic and rare ones, the rest are common.
const EPIC: [i64; 10] = [2, 10, 11, 21, 24, 27, 31, 35, 36, 20];
const RARE: [i64; 14] = [3, 4, 7, 9, 12, 15, 17, 22, 28, 30, 32, 33, 37, 16];

/// Protocol numbers.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Rarity {
    Common = 1,
    Rare = 2,
    Epic = 3,
}

pub fn title(card: i64) -> &'static str {
    usize::try_from(card - 1).ok().and_then(|n| TITLES.get(n)).unwrap_or(&"")
}
pub fn rarity(card: i64) -> Rarity {
    if EPIC.contains(&card) { Rarity::Epic } else if RARE.contains(&card) { Rarity::Rare } else { Rarity::Common }
}

impl Feast {
    /// The holiday's postcards, from common to epic.
    pub fn deck(&self) -> Vec<i64> {
        let mut deck: Vec<i64> = self.cards.iter().chain(&COMMON).copied().collect();
        deck.sort_by_key(|card| rarity(*card) as i64); // the order within a rarity is kept
        deck
    }
}

/// How many kind zero souvenirs a postcard costs. One common one in the deck is free, so there is something to start with.
pub fn price(deck: &[i64], card: i64) -> i64 {
    if deck.first() == Some(&card) {
        return 0;
    }
    match rarity(card) {
        Rarity::Common => 25,
        Rarity::Rare => 60,
        Rarity::Epic => 120,
    }
}

/// What whoever left it gets: souvenir kind and amount. Different postcards give different ones.
pub fn prize(card: i64) -> Vec<(usize, i64)> {
    let (one, two) = (1 + card as usize % 3, 1 + (card as usize + 1) % 3);
    match rarity(card) {
        Rarity::Common => vec![(one, 1)],
        Rarity::Rare => vec![(one, 2), (two, 1)],
        Rarity::Epic => vec![(one, 3), (two, 2)],
    }
}
/// And the dungeon owner gets kind zero ones when they tap it.
pub const FOR_HOST: i64 = 5;

/// How many postcards can be chosen, how many hours a postcard lies in another player's dungeon and how many fit there.
pub const CHOSEN: usize = 3;
pub const LIES: f64 = DAY;
pub const HELD: usize = 10;

// --- where to get and where to spend ---------------------------------------------------------------------------------
/// Kind zero souvenirs: free once a day, for a checkpoint on the event track and for orbs (amount and price).
pub const DAILY: i64 = 40;
pub const FOR_MARK: i64 = 15;
pub const PACK: (i64, i64) = (200, 60);
/// The holiday costume: souvenir kind and price.
pub const COSTUME: (usize, i64) = (3, 100);

/// Gifts: name, souvenir kind and price, what is inside. The gem grows with thief level.
pub fn gifts(level: i64) -> [(&'static str, (usize, i64), Vec<Ware>); 5] {
    let potions = |count| super::totem::REWARD_POTIONS[..3].iter().map(|name| Ware::Potion((*name).into(), count)).collect();
    let gem = |part: i64, colour| Ware::Gem { value: part * level.clamp(5, 45), colour };
    [
        ("@STRING_CC_2023_GIFT_1", (1, 15), vec![Ware::Picks(60)]),
        ("@STRING_CC_2023_GIFT_2", (1, 40), potions(2)),
        ("@STRING_CC_2023_GIFT_3", (2, 15), vec![gem(600, 1)]),
        ("@STRING_CC_2023_GIFT_4", (2, 40), vec![gem(1000, 2), gem(1000, 5)]),
        ("@STRING_CC_2023_GIFT_5", (3, 30), vec![Ware::Orbs(30), Ware::Emeralds(30)]),
    ]
}
