//! Guilds: battles, arenas, levels and Armory. Terms and ranks are from the publisher's help, levels, contributions, Honor and Armory from the
//! wiki (`docs/wiki.md`), the rest is made up, and marked so.

use super::totem;
use crate::clock::DAY;
use crate::guild::Cost::{self, Artifact, Emeralds, Gold, Orbs, Tears};
use crate::luck;
use crate::msg;
use crate::proto::Msg;

pub const PRICE: i64 = 200_000; // gold for a new guild (publisher's help)
pub const NAME: (usize, usize) = (3, 16); // letters in the name
pub const LANGUAGE: &str = "ru";
/// Badges in the order of the pictures in the game. Number 1 means "no badge", and past 17 the same sheet holds thrones and particles.
pub const BADGES: [i64; 17] = [0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17];
/// Guilds open once the Wooden League is passed.
pub const LEAGUE: i64 = 2;

// Chat
pub const TEXT_MOST: usize = 200;
pub const LINES_MOST: usize = 100;
pub const BEST: usize = 3; // how many best thieves are shown in the battle result
pub const ASK_SECONDS: (i64, i64) = (10, 3); // how often the game asks for new lines when the chat is closed and open

// Levels
/// The last level that stays forever. Above it the guild loses XP every second, and the level with it.
pub const LEVEL_LASTING: i64 = 40;
/// Levels above: XP to the next one and the percent added to all gems (wiki).
const HARD: [(i64, i64); 5] = [(768_000, 22), (960_000, 25), (1_152_000, 28), (1_344_000, 31), (1_536_000, 35)];
pub const LEVEL_MOST: i64 = LEVEL_LASTING + HARD.len() as i64;

fn hard(level: i64) -> Option<(i64, i64)> {
    HARD.get(usize::try_from(level - LEVEL_LASTING - 1).ok()?).copied()
}

/// How much XP is lost per second at this level.
pub fn drain(level: i64) -> i64 {
    (level - LEVEL_LASTING).max(0)
}

/// XP to the next level: the wiki table fits this formula. From level 36 it grows more slowly.
pub fn xp_needed(level: i64) -> i64 {
    if let Some((xp, _)) = hard(level) {
        return xp;
    }
    let late = (level - 35).max(0);
    256_000 + 2_560 * (level * (level - 1) - late * (late + 1) / 2)
}
pub fn seats(level: i64) -> i64 {
    match level {
        ..30 => 25,
        30..33 => 26,
        33..36 => 27,
        36..38 => 28,
        38..40 => 29,
        _ => 30,
    }
}

/// Which gems the guild adds rating to; the numbers are as in the game settings.
#[derive(Clone, Copy, PartialEq)]
pub enum Bonus {
    Ritual = 5,
    Stolen = 6,
    Returned = 7,
    Mined = 8,
}
pub const BONUSES: [Bonus; 4] = [Bonus::Ritual, Bonus::Stolen, Bonus::Returned, Bonus::Mined];

impl Bonus {
    /// What it is called and what it gives, in the game's words.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Bonus::Ritual => ("@EFFECT_TITLE_STONE_BONUS_TOTEM", "@EFFECT_DESCRIPTION_STONE_BONUS_TOTEM"),
            Bonus::Stolen => ("@EFFECT_TITLE_STONE_BONUS_STEAL", "@EFFECT_DESCRIPTION_STONE_BONUS_STEAL"),
            Bonus::Returned => ("@EFFECT_TITLE_STONE_BONUS_RETRIEVE", "@EFFECT_DESCRIPTION_STONE_BONUS_RETRIEVE"),
            Bonus::Mined => ("@EFFECT_TITLE_STONE_BONUS_MINE", "@EFFECT_DESCRIPTION_STONE_BONUS_MINE"),
        }
    }
}

/// Percent at this level.
pub fn bonus(kind: Bonus, level: i64) -> i64 {
    match hard(level) {
        Some((_, percent)) => percent,
        None if matches!(kind, Bonus::Ritual | Bonus::Stolen) => (level + 1) / 2,
        None => level / 2,
    }
}

/// What the guild asks for in "Level Up": common, rare and very rare (wiki).
const WANTED: [&[Cost]; RARITIES] = [
    &[Gold(2_500), Gold(10_000), Gold(20_000)], // 25, 100 and 200 XP
    &[Tears(4), Tears(6), Tears(8), Tears(20), Tears(30), Artifact(1, 1), Artifact(1, 2), Artifact(1, 3), Orbs(4), Orbs(6), Orbs(8), Orbs(12), Orbs(20)],
    &[Artifact(2, 2), Artifact(2, 3), Artifact(2, 4), Artifact(3, 1), Emeralds(8), Emeralds(12), Emeralds(16)],
];
pub const RARITIES: usize = 3;
/// Chance that after a contribution the guild asks for the rare and the very rare one. The rarer the thing given, the higher it is (wiki), the
/// numbers are made up.
const RARE: [[f64; 2]; RARITIES] = [[0.30, 0.08], [0.45, 0.15], [0.60, 0.30]];

pub fn card(rarity: usize) -> Cost {
    *luck::pick(WANTED[rarity - 1]).expect("there is something to ask for")
}

/// How much XP the guild gets for a contribution (wiki).
pub fn worth(cost: Cost) -> i64 {
    match cost {
        Gold(count) => count / 100,
        Tears(count) => count * 50,
        Orbs(count) => count * 150,
        Emeralds(count) => count * 250,
        Artifact(kind, count) => count * [150, 500, 1_500, 2_000][kind as usize - 1],
    }
}

/// Whether the guild will ask for a thing of this rarity when it was given a thing of rarity `given`.
pub fn wants(rarity: usize, given: usize) -> bool {
    luck::chance(RARE[given - 1][rarity - 2])
}

// Battles and arenas
pub const ROUND: f64 = 3.0 * DAY;
pub const ROUNDS: i64 = 10; // battles in an arena season
pub const ACTIVE: f64 = 0.4; // what share of the guild are "Top Contributors": among winners each of them also gets orbs (wiki)
pub const ACTIVE_ORBS: i64 = 30;
pub const LEADER_AWAY: f64 = 14.0 * DAY; // away this long, and the strongest one becomes the leader (wiki)
pub const FEW: usize = 5; // while there are fewer members, a new one fights right away, not from the next battle (wiki)
pub const SIZE: i64 = 25; // guilds in one arena
pub const UP: i64 = 6; // the last place that moves to the next arena
pub const STAY: i64 = 14; // the last place that stays
/// Honor for a win: how many gems must be stolen for it over an arena season and how many times bigger it is. The numbers are from the wiki,
/// and that there is also a twelvefold one is from a video (`docs/numbers.md`). How many gems are needed past thirty-seven is made up.
pub const GLORY: [(i64, i64); 10] = [(0, 1), (2, 2), (5, 4), (9, 5), (14, 6), (20, 7), (26, 9), (37, 10), (50, 11), (65, 12)];
/// Honor for a win while nothing has been stolen. The same in all arenas: both in the first and in Mask III.
pub const GLORY_BASE: i64 = 4;

pub fn glory(stones: i64) -> i64 {
    GLORY.iter().rev().find(|(least, _)| stones >= *least).map_or(0, |(_, times)| times * GLORY_BASE)
}

pub const ARENAS: [&str; 13] = ["@GUILD_LEAGUE_KEY_NAME1", "@GUILD_LEAGUE_KEY_NAME2", "@GUILD_LEAGUE_KEY_NAME3", "@GUILD_LEAGUE_KEY_NAME4", "@GUILD_LEAGUE_GLOVE_NAME1", "@GUILD_LEAGUE_GLOVE_NAME2",
    "@GUILD_LEAGUE_GLOVE_NAME3", "@GUILD_LEAGUE_GLOVE_NAME4", "@GUILD_LEAGUE_MASK_NAME1", "@GUILD_LEAGUE_MASK_NAME2", "@GUILD_LEAGUE_MASK_NAME3", "@GUILD_LEAGUE_MASK_NAME4", "@GUILD_LEAGUE_CROWN_NAME_DEFAULT"];

pub const STEPS: i64 = 4; // steps in each arena kind
pub const CROWN: i64 = ARENAS.len() as i64; // The Crown arena is the last
pub const MEDALS: i64 = 3; // gold, silver and bronze: one guild per medal, each has a champions' throne

pub fn arena_id(arena: i64) -> String {
    format!("KEY_{arena}")
}
/// Arena kind: 1 keys, 2 glove, 3 mask, 4 crown. Rewards are the same within a kind.
fn zone(arena: i64) -> i64 {
    (arena - 1) / STEPS + 1
}
/// Arena chest: any one thing. Items and numbers are from a screenshot on the wiki; that it is from the third arena kind and how the reward
/// grows is made up.
pub fn chest(arena: i64) -> Goods {
    let share = |full: i64| (full * zone(arena) + 1) / 3;
    match luck::below(5) {
        0 => Goods::Thing(Orbs(share(18))),
        1 => Goods::Thing(Tears(share(140))),
        2 => Goods::Thing(Artifact(2, share(4))),
        _ => Goods::Potion(luck::below(totem::REWARD_POTIONS.len()), share(4)),
    }
}

/// The reward to each member for the guild's place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prize {
    pub orbs: i64,
    pub tears: i64,
    pub glory: i64,
}

impl Prize {
    pub fn money(self) -> Msg {
        msg! { 2 => self.orbs, 4 => self.tears, 6 => self.glory }
    }
}

/// Two steps are known from screenshots (`docs/numbers.md`): in Mask III moving up gives 350 orbs, 1900 tears and 250 Honor, and in another
/// one, 300, 1500 and 165. We take it to be Mask I and put the other arenas on the same curve. Those who stay get 30 orbs less, half the
/// tears and less Honor, those who drop get nothing.
pub fn prize(arena: i64, place: i64) -> Prize {
    let steps = (arena - 9) as f64 / 2.0;
    let share = |low: f64, high: f64, step: i64| ((low * (high / low).powf(steps)) / step as f64).round() as i64 * step;
    let up = Prize { orbs: share(300.0, 350.0, 10), tears: share(1500.0, 1900.0, 50), glory: share(165.0, 250.0, 5) };
    match place {
        ..=UP => up,
        ..=STAY => Prize { orbs: up.orbs - 30, tears: up.tears / 2, glory: (up.glory - 130).max(up.glory * 3 / 11) },
        _ => Prize { orbs: 0, tears: 0, glory: 0 },
    }
}

/// Ranks: from which number of battles, up to which and how many arena chests can be received (publisher's help).
pub const STATUSES: [(i64, i64, i64); 6] = [(0, 0, 0), (1, 1, 2), (2, 3, 5), (4, 5, 7), (6, 7, 9), (8, i64::MAX, 10)];

/// Rank number from one.
pub fn status(battles: i64) -> usize {
    STATUSES.iter().rposition(|(least, ..)| battles >= *least).map_or(1, |n| n + 1)
}

// --- Armory ------------------------------------------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goods {
    Thing(Cost),
    /// Index in `totem::REWARD_POTIONS` and how many.
    Potion(usize, i64),
    /// A Treasure Hall artifact, id from `hall::CASES`.
    Sphere(&'static str),
}

pub struct Lot {
    pub id: String,
    pub title: String,
    pub text: &'static str,
    pub goods: Goods,
    /// Price in Honor and from which guild level it is sold.
    pub glory: i64,
    pub level: i64,
    /// After how long it can be bought again.
    pub rest: f64,
}

const SILVER: Goods = Goods::Sphere("SILVER_SPHERE");
const GOLD: Goods = Goods::Sphere("GOLD_SPHERE");
const PLATINUM: Goods = Goods::Sphere("PLATINUM_SPHERE");

/// All goods except potions: guild level, what and for how much Honor. Goods, prices and how many there are at each level are from the wiki.
/// Which one is at which is not said for all: at 1, 5 and from level 20 some are arranged from cheap to expensive.
const LOTS: [(i64, Goods, i64); 31] = {
    use Goods::Thing;
    [
        (1, Thing(Gold(10_000)), 15), (1, Thing(Tears(10)), 30), (1, Thing(Orbs(5)), 10),
        (5, Thing(Emeralds(5)), 125), (5, Thing(Gold(50_000)), 65), (5, Thing(Artifact(1, 1)), 12), (5, Thing(Artifact(1, 3)), 30),
        (5, Thing(Artifact(2, 1)), 42), (5, Thing(Artifact(3, 1)), 114),
        (10, Thing(Artifact(4, 1)), 355), (10, Thing(Tears(50)), 130), (10, Thing(Orbs(10)), 15), (10, Thing(Orbs(50)), 70),
        (15, Thing(Artifact(1, 5)), 40), (15, Thing(Artifact(2, 3)), 105), (15, Thing(Artifact(3, 2)), 190), (15, Thing(Emeralds(10)), 250),
        (20, Thing(Tears(100)), 200),
        (25, Thing(Artifact(2, 5)), 140), (25, Thing(Artifact(3, 3)), 227), (25, Thing(Artifact(4, 2)), 590), (25, SILVER, 600),
        (27, SILVER, 700),
        (30, Thing(Gold(100_000)), 100), (30, Thing(Emeralds(20)), 500), (30, GOLD, 800),
        (35, Thing(Artifact(4, 3)), 710), (35, PLATINUM, 1000),
        (40, SILVER, 450), (40, GOLD, 650), (40, PLATINUM, 850),
    ]
};
/// Each of the potions: guild level, how many and price.
const POTIONS: [(i64, i64, i64); 3] = [(1, 1, 7), (5, 2, 12), (20, 3, 17)];
/// How many days to wait for the next orbs: for 10 and 50 the number is from the wiki, for 5 it is made up.
const RESTS: [(Goods, f64); 3] = [(Goods::Thing(Orbs(5)), 2.0), (Goods::Thing(Orbs(10)), 4.0), (Goods::Thing(Orbs(50)), 9.0)];

impl Goods {
    /// Short name, title and description in the game's words.
    fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Goods::Thing(Gold(_)) => ("gold", "@GOLD_NAME", "Good for upgrades."),
            Goods::Thing(Orbs(_)) => ("orbs", "@ORBS_NAME", "@ORBS_ICO_DESC"),
            Goods::Thing(Tears(_)) => ("tears", "Crystal Tears", "Water the Tree with them."),
            Goods::Thing(Emeralds(_)) => ("emeralds", "Emeralds", "@EMERALDS_DESC"),
            Goods::Thing(Artifact(kind, _)) => {
                let (id, title) = [("clover", "@COMMON_RESOURCE_NAME"), ("dust", "@UNCOMMON_RESOURCE_NAME"), ("mushroom", "@RARE_RESOURCE_NAME"), ("eye", "@LEGENDARY_RESOURCE_NAME")][kind as usize - 1];
                (id, title, "@LEAVES_DESC")
            }
            Goods::Potion(n, _) => *totem::POTION_TEXTS.iter().find(|(id, ..)| *id == totem::REWARD_POTIONS[n]).expect("the potion has words"),
            Goods::Sphere(id) => (id, match id {
                "SILVER_SPHERE" => "@SPHERE_SILVER",
                "GOLD_SPHERE" => "@SPHERE_GOLD",
                _ => "@SPHERE_PLATINUM",
            }, "Unique gems inside."),
        }
    }
    fn count(self) -> i64 {
        match self {
            Goods::Thing(Gold(count) | Orbs(count) | Tears(count) | Emeralds(count) | Artifact(_, count)) | Goods::Potion(_, count) => count,
            Goods::Sphere(_) => 1,
        }
    }
}

pub fn arsenal() -> Vec<Lot> {
    let potions = POTIONS.iter().flat_map(|(level, count, glory)| (0..totem::REWARD_POTIONS.len()).map(move |n| (*level, Goods::Potion(n, *count), *glory)));
    let mut lots: Vec<Lot> = LOTS.into_iter().chain(potions).map(|(level, goods, glory)| {
        let ((id, title, text), count) = (goods.words(), goods.count());
        let count = if count % 1000 == 0 { format!("{} 000", count / 1000) } else { count.to_string() };
        let rest = RESTS.iter().find(|(one, _)| *one == goods).map_or(0.0, |(_, days)| days * DAY);
        Lot { id: format!("{id}-{glory}"), title: if count == "1" { title.into() } else { format!("{title} (x{count})") }, text, goods, glory, level, rest }
    }).collect();
    lots.sort_by_key(|lot| (lot.level, lot.glory));
    lots
}
