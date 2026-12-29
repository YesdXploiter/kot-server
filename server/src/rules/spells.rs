//! Ancient Totem spells: they are learned for emeralds and unique gems.
//!
//! Levels, prices and gems are from the wiki. What is missing there is marked "made up".

use super::totem;

pub const LEVELS: i64 = 25;
pub const DAY: f64 = 86400.0; // how long temporary ones last, and for us the boost too
pub const RENEW: f64 = 3600.0; // this long before the end a temporary one can be bought again (made up)

/// Boost of a fully learned spell: the game itself has it, but its price and strength are shown nowhere and are made up. Emeralds as for the
/// cheapest temporary one, unique gems one of each kind.
pub const BOOST_EMERALDS: i64 = 500;
const BOOST: f64 = 1.2;

/// Effects, as the protocol numbers them. Each has its own picture in the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effect {
    Saved = 1,
    Retrieve = 2,
    Help = 3,
    Maze = 4,
    Attack = 6,
    Defence = 7,
    Upgrades = 9,
    Traps = 10,
    Skip = 11,
    Items = 12,
    Revive = 13,
    Rescue = 14,
    Stolen = 15,
    Find = 16,
    Once = 17,
    Purse = 18,
    Mines = 19,
    Potions = 20,
    Red = 21,
    Yellow = 22,
    Blue = 23,
    Green = 24,
    Purple = 25,
    Every = 26,
}

/// Unique gems that spells ask for, by the game's kinds.
mod gem {
    pub const SNOW_GLOBE: i64 = 3;
    pub const DOLL: i64 = 4;
    pub const LEPRECHAUN: i64 = 6;
    pub const AMULET: i64 = 9;
    pub const ACORN: i64 = 10;
    pub const TOMBSTONE: i64 = 13;
    pub const BAT: i64 = 14;
    pub const REAPER: i64 = 16;
    pub const STAR: i64 = 17;
    pub const CANDY_CANE: i64 = 18;
    pub const HOLLY: i64 = 19;
    pub const SNOWMAN: i64 = 21;
    pub const HEART: i64 = 25;
    pub const BLUE_EGG: i64 = 26;
    pub const PINK_EGG: i64 = 27;
    pub const PURPLE_EGG: i64 = 28;
    pub const BOOK: i64 = 29;
    pub const POTION: i64 = 30;
    pub const RED_PIN: i64 = 32;
    pub const TOP: i64 = 33;
    pub const CANDY: i64 = 34;
    pub const CANDLE: i64 = 37;
    pub const WOODEN_CUP: i64 = 39;
    pub const SILVER_CUP: i64 = 40;
    pub const WOODEN_CHALICE: i64 = 44;
    pub const SILVER_CHALICE: i64 = 45;
    pub const WHITE_GLOVE: i64 = 54;
    pub const GOLD_POUCH: i64 = 55;
    pub const PICKAXE: i64 = 56;
    pub const CAULDRON: i64 = 59;
    pub const BLACK_WAND: i64 = 60;
    pub const RED_WAND: i64 = 61; // the broom of the same colour is the next one
    pub const BLUE_WAND: i64 = 63;
    pub const YELLOW_WAND: i64 = 65;
    pub const GREEN_WAND: i64 = 67;
    pub const PURPLE_WAND: i64 = 69;
    pub const SILVER_WAND: i64 = 71;
    pub const SILVER_BROOM: i64 = 72;
    pub const TOP_HAT: i64 = 73;
}

/// How much it gives (share, minutes or pieces) and with what chance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Power {
    pub bonus: f64,
    pub chance: f64,
}

pub struct Spell {
    pub id: &'static str,
    /// Title and text are taken from the game itself, only %1 and %2 in them are the other way round.
    pub title: &'static str,
    /// The game will put the chance in place of %1 and the bonus in place of %2.
    pub text: &'static str,
    pub effect: Effect,
    /// Permanent, it can be upgraded; otherwise it lasts a day.
    pub lasting: bool,
    gems: fn(i64) -> Vec<(i64, i64)>,
    price: fn(i64) -> i64,
    power: fn(i64) -> Power,
}

impl Spell {
    pub fn power(&self, level: i64) -> Power {
        (self.power)(level)
    }
    /// The last level with a boost: triggers more often, and if it always triggers anyway, gives more.
    pub fn boosted(&self) -> Power {
        let power = self.power(LEVELS);
        if power.chance < 1.0 { Power { chance: power.chance * BOOST, ..power } } else { Power { bonus: power.bonus * BOOST, ..power } }
    }
    pub fn boost_gems(&self) -> Vec<(i64, i64)> {
        self.gems(1).into_iter().map(|(kind, _)| (kind, 1)).collect()
    }
    /// Emeralds for this level.
    pub fn emeralds(&self, level: i64) -> i64 {
        (self.price)(level)
    }
    /// Unique gems for this level: kind and how many.
    pub fn gems(&self, level: i64) -> Vec<(i64, i64)> {
        (self.gems)(level)
    }
}

fn usual(level: i64) -> i64 {
    match level {
        1 => 50,
        2 => 75,
        3 => 120,
        _ => 50 * (level - 1),
    }
}
fn dear(level: i64) -> i64 {
    if level < 10 { usual(level) } else { 100 * (level - 5) }
}
fn dearest(level: i64) -> i64 {
    match level {
        1 => 75,
        2 => 100,
        3..9 => 50 * level,
        _ => 100 * (level - 4),
    }
}
/// How many identical gems: one more every five levels, and expensive spells need a second one from the third.
fn few(level: i64) -> i64 {
    1 + (level - 1) / 5
}
fn many(level: i64) -> i64 {
    if level < 3 { 1 } else { 1 + few(level) }
}
/// How many thresholds are already passed.
fn passed(level: i64, steps: &[i64]) -> i64 {
    steps.iter().filter(|step| level >= **step).count() as i64
}
/// Chance for permanent ones: 5, 8, 11, 13, 15 %, then one at a time.
fn chance(level: i64) -> f64 {
    percent((2 + 3 * level).min(5 + 2 * level).min(10 + level))
}
fn percent(count: i64) -> f64 {
    count as f64 / 100.0
}
fn sure(bonus: f64) -> Power {
    Power { bonus, chance: 1.0 }
}
/// Minutes off trap upgrades by level.
const TRAP_MINUTES: [i64; LEVELS as usize] = [25, 50, 115, 160, 210, 230, 280, 320, 355, 400, 435, 470, 530, 580, 620, 690, 720, 790, 830, 900, 950, 1000, 1100, 1200, 1300];
/// The share by which the stolen is more valuable: 14, 15, 17, 18 % and then by one and a half.
fn richer(level: i64) -> f64 {
    percent((25 + 3 * level) / 2)
}
fn wizard(_: i64) -> Power {
    sure(0.2)
}

macro_rules! wizard {
    ($id:literal, $title:literal, $colour:literal, $effect:ident, $wand:ident) => {
        Spell { id: $id, title: $title, text: concat!("@SPELL_EFFECT_BOOSTS_RATING_", $colour, "(%2;%1;24)"), effect: Effect::$effect, lasting: false,
            gems: |_| vec![(gem::BLACK_WAND, 8), (gem::$wand, 5), (gem::$wand + 1, 5)], price: |_| 500, power: wizard }
    };
}

pub const SPELLS: [Spell; 24] = [
    Spell { id: "PERMANENT_SELF_RETRIEVE", title: "@SPELL_NAME_RETRIEVE_YOUR", text: "@SPELL_TEXT_RETRIEVE_YOUR(%2)", effect: Effect::Retrieve, lasting: true,
        gems: |level| vec![(gem::SILVER_CHALICE, few(level)), (gem::SNOWMAN, few(level))], price: dear, power: |level| sure(percent(5 + level)) },
    Spell { id: "PERMANENT_GUILD_RETRIEVE", title: "@SPELL_NAME_RETRIEVE_BROS", text: "@SPELL_TEXT_RETRIEVE_BROS(%2)", effect: Effect::Help, lasting: true,
        gems: |level| vec![(gem::DOLL, few(level)), (gem::SILVER_CUP, few(level))], price: dear, power: |level| sure(percent(5 + level)) },
    Spell { id: "PERMANENT_UPGRADE_MINUTES", title: "@SPELL_NAME_UPGRADE_LESS", text: "@SPELL_TEXT_UPGRADE_LESS(%2)", effect: Effect::Upgrades, lasting: true,
        gems: |level| vec![(gem::WOODEN_CUP, few(level))], price: usual, power: |level| sure((45 * level - 20).min(30 * level + 250) as f64) },
    Spell { id: "PERMANENT_TRAP_MINUTES", title: "@SPELL_NAME_TRAP_LESS", text: "@SPELL_TEXT_TRAP_LESS(%2)", effect: Effect::Traps, lasting: true,
        gems: |level| vec![(gem::PINK_EGG, few(level))], price: usual, power: |level| sure(TRAP_MINUTES[level.clamp(1, LEVELS) as usize - 1] as f64) },
    Spell { id: "PERMANENT_BONUS_ITEMS", title: "@SPELL_NAME_TEETH_BONUS", text: "@SPELL_TEXT_TEETH_BONUS(%2;%1)", effect: Effect::Items, lasting: true,
        gems: |level| vec![(gem::BLUE_EGG, few(level))], price: |level| (usual(level) + 1) / 2, power: |level| Power { bonus: 1.0, chance: chance(level) } },
    Spell { id: "PERMANENT_FREE_RESTORE", title: "@SPELL_NAME_RESTORE_FREE", text: "@SPELL_TEXT_RESTORE_FREE(%2;%1)", effect: Effect::Revive, lasting: true,
        gems: |level| vec![(gem::STAR, few(level))], price: usual, power: |level| Power { bonus: 1.0, chance: chance(level) } },
    Spell { id: "PERMANENT_SAVED_BONUS", title: "@SPELL_NAME_SAVED_BONUS", text: "@SPELL_TEXT_SAVED_BONUS(%2;%1)", effect: Effect::Saved, lasting: true,
        gems: |level| vec![(gem::WOODEN_CHALICE, few(level)), (gem::HEART, few(level))], price: dear, power: |level| Power { bonus: percent(25 + 3 * level), chance: chance(level) } },
    Spell { id: "PERMANENT_STEAL_BONUS", title: "@SPELL_TEXT_STEAL_ITEM_PERCENT_BONUS", text: "@SPELL_NAME_STEAL_ITEM_PERCENT_BONUS(%2;%1)", effect: Effect::Stolen, lasting: true,
        gems: |level| vec![(gem::CANDY, few(level)), (gem::TOP, few(level))], price: dear, power: |level| Power { bonus: richer(level), chance: chance(level) } },
    Spell { id: "PERMANENT_SAVED_AT_ONCE", title: "@SPELL_NAME_CONFIRM_DUNGEON_ON_FIRST_TRY", text: "@SPELL_TEXT_CONFIRM_DUNGEON_ON_FIRST_TRY(%2;%1)", effect: Effect::Once, lasting: true,
        gems: |level| vec![(gem::LEPRECHAUN, many(level)), (gem::ACORN, many(level))], price: dearest, power: |level| Power { bonus: 1.0, chance: chance(level) } },
    Spell { id: "PERMANENT_RANDOM_REWARD", title: "@SPELL_NAME_MULTIPLAYER_RANDOM_REWARD", text: "@SPELL_TEXT_MULTIPLAYER_RANDOM_REWARD(%2;%1)", effect: Effect::Find, lasting: true,
        gems: |level| vec![(gem::CANDLE, many(level)), (gem::BOOK, many(level))], price: dearest, power: |level| Power { bonus: 1.0, chance: chance(level) } },
    Spell { id: "PERMANENT_MAZE_BONUS", title: "@SPELL_NAME_MAZE_BONUS", text: "@SPELL_TEXT_MAZE_BONUS(%2)", effect: Effect::Maze, lasting: true,
        gems: |level| vec![(gem::PURPLE_EGG, few(level))], price: usual, power: |level| sure(level as f64) },
    // Prices, gems and strength of the first and third of the following are made up: the wiki does not have them
    Spell { id: "PERMANENT_BOOST_RECOVERY", title: "@SPELL_NAME_BOOSTS_RECOVER", text: "@SPELL_EFFECT_BOOST_RECOVERY_CHANCE_BONUS(%2)", effect: Effect::Potions, lasting: true,
        gems: |level| vec![(gem::CAULDRON, few(level)), (gem::POTION, few(level))], price: usual, power: |level| sure(chance(level)) },
    Spell { id: "PERMANENT_GOLD_CAPACITY", title: "@SPELL_NAME_MAXGOLD_BOOST", text: "@SPELL_TEXT_MAXGOLD_BOOST(%2)", effect: Effect::Purse, lasting: true,
        gems: |level| vec![(gem::AMULET, 1 + passed(level, &[3, 7, 11, 15, 19])), (gem::GOLD_POUCH, 2 + passed(level, &[4, 8, 13, 17, 21, 25])),
            (gem::WHITE_GLOVE, 1 + passed(level, &[4, 8, 12, 17, 22]))],
        price: dearest, power: |level| sure(percent(if level < LEVELS { (2 * level).max(4 * level - 16) } else { 90 })) },
    Spell { id: "PERMANENT_MINE_GEMS", title: "@SPELL_NAME_BOOST_MINE", text: "@SPELL_EFFECT_MINE_GEM_RATING_BONUS(%2;%1)", effect: Effect::Mines, lasting: true,
        gems: |level| vec![(gem::PICKAXE, few(level))], price: usual, power: |level| Power { bonus: richer(level), chance: chance(level) } },

    // The game knows this name itself
    Spell { id: "TEMPORARY_FREE_MATCHMAKING_SKIP", title: "@SPELL_NAME_FREE_SKIP", text: "@SPELL_TEXT_FREE_SKIP", effect: Effect::Skip, lasting: false,
        gems: |_| vec![(gem::BAT, 2)], price: |_| 500, power: |_| sure(1.0) },
    Spell { id: "TEMPORARY_STEAL_CHANCE", title: "@SPELL_NAME_STEAL_CHANCE", text: "@SPELL_TEXT_STEAL_CHANCE(%2)", effect: Effect::Attack, lasting: false,
        gems: |_| vec![(gem::CANDY_CANE, 3), (gem::REAPER, 3), (gem::SNOW_GLOBE, 3)], price: |_| 1000, power: |_| sure(0.15) },
    Spell { id: "TEMPORARY_DEFENCE_CHANCE", title: "@SPELL_NAME_DEFENCE_CHANCE", text: "@SPELL_TEXT_DEFENCE_CHANCE(%2)", effect: Effect::Defence, lasting: false,
        gems: |_| vec![(gem::TOMBSTONE, 3), (gem::WOODEN_CHALICE, 3), (gem::HOLLY, 3)], price: |_| 1000, power: |_| sure(0.15) },
    Spell { id: "TEMPORARY_AUTO_RETRIEVE", title: "@SPELL_NAME_AUTO_RETRIEVE_ITEM", text: "@SPELL_TEXT_AUTO_RETRIEVE_ITEM(%2;%1)", effect: Effect::Rescue, lasting: false,
        gems: |_| vec![(gem::RED_PIN, 3)], price: |_| 1000, power: |_| Power { bonus: 1.0, chance: 0.2 } },
    wizard!("TEMPORARY_RATING_RED", "@SPELL_NAME_BOOSTS_RED_RATING", "RED", Red, RED_WAND),
    wizard!("TEMPORARY_RATING_YELLOW", "@SPELL_NAME_BOOSTS_YELLOW_RATING", "YELLOW", Yellow, YELLOW_WAND),
    wizard!("TEMPORARY_RATING_BLUE", "@SPELL_NAME_BOOSTS_BLUE_RATING", "BLUE", Blue, BLUE_WAND),
    wizard!("TEMPORARY_RATING_GREEN", "@SPELL_NAME_BOOSTS_GREEN_RATING", "GREEN", Green, GREEN_WAND),
    wizard!("TEMPORARY_RATING_PURPLE", "@SPELL_NAME_BOOSTS_PURPLE_RATING", "PURPLE", Purple, PURPLE_WAND),
    Spell { id: "TEMPORARY_RATING_UNIVERSAL", title: "@SPELL_NAME_BOOSTS_UNIVERSAL_RATING", text: "@SPELL_EFFECT_BOOSTS_RATING_UNIVERSAL(%2;%1;24)", effect: Effect::Every, lasting: false,
        gems: |_| vec![(gem::SILVER_WAND, 8), (gem::SILVER_BROOM, 5), (gem::TOP_HAT, 5)], price: |_| 500, power: wizard },
];

pub fn spell(id: &str) -> Option<&'static Spell> {
    SPELLS.iter().find(|one| one.id == id)
}
pub fn of(effect: Effect) -> &'static Spell {
    SPELLS.iter().find(|one| one.effect == effect).expect("every effect has a spell")
}

/// The wizard of this colour.
pub fn wizard_of(colour: i64) -> Effect {
    match colour {
        totem::RED => Effect::Red,
        totem::BLUE => Effect::Blue,
        totem::GREEN => Effect::Green,
        totem::YELLOW => Effect::Yellow,
        _ => Effect::Purple,
    }
}
