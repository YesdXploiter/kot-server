//! Dungeon skins: walls and background, and upgraded doors for them. Levels, skin prices and door bonuses are from the wiki, holiday skins were
//! given out at events. Doors were sold only for money; here they cost as many orbs as that money bought in the original.

/// How to get a skin.
pub enum Way {
    /// Unlocks by itself at this thief level.
    Level(i64),
    Orbs(i64),
    /// Only as a gift.
    Event,
}

/// What a door gives. The numbers are from the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Perk {
    /// Stolen gold.
    Gold = 2,
    /// Chance to steal a gem.
    Steal = 3,
    /// Chance that the owner's gem will not be stolen.
    Defence = 5,
    /// Chance that the thief aims at the best gem.
    Best = 13,
    /// Chance to retrieve your gem.
    Return = 34,
    /// Protection of the best gem while a ritual is running.
    Ritual = 36,
}

impl Perk {
    pub fn title(self) -> &'static str {
        match self {
            Perk::Gold => "to stolen gold",
            Perk::Steal => "to the chance to steal a gem",
            Perk::Defence => "to gem defence",
            Perk::Best => "to the chance of the best gem",
            Perk::Return => "to the chance to retrieve your own gem",
            Perk::Ritual => "to the defence of the best gem in a ritual",
        }
    }
}

/// Upgraded door: price in orbs and bonuses in percent.
pub struct Door {
    pub orbs: i64,
    pub perks: &'static [(Perk, i64)],
}

pub struct Skin {
    pub id: &'static str,
    /// The same one in the `Dungeon` message.
    pub number: i64,
    pub title: &'static str,
    pub way: Way,
    pub door: Option<Door>,
}

impl Skin {
    /// The thief level at which it unlocks by itself.
    pub fn level(&self) -> Option<i64> {
        if let Way::Level(level) = self.way { Some(level) } else { None }
    }
    /// Where the skin comes from, short, for the control panel.
    pub fn short(&self) -> String {
        match self.way {
            Way::Level(1) => "everyone has it".into(),
            Way::Level(level) => format!("level {level}"),
            Way::Orbs(price) => format!("{price} orbs"),
            Way::Event => "gift".into(),
        }
    }
}

pub const START: &str = "CAVE";

/// The game knows no other names and crashes on them.
pub const SKINS: [Skin; 13] = [
    Skin { id: START, number: 1, title: "@DUNGEON_SKIN_CAVE_NAME", way: Way::Level(1), door: None },
    Skin { id: "JUNGLE", number: 2, title: "@DUNGEON_SKIN_JUNGLE_NAME", way: Way::Level(10), door: None },
    Skin { id: "METRO", number: 3, title: "@DUNGEON_SKIN_METRO_NAME", way: Way::Level(30), door: None },
    Skin { id: "FOREST", number: 4, title: "@DUNGEON_SKIN_FOREST_NAME", way: Way::Level(50), door: None },
    Skin { id: "FIRE", number: 5, title: "@DUNGEON_SKIN_FIRE_NAME", way: Way::Orbs(300), door: Some(Door { orbs: 700, perks: &[(Perk::Gold, 1)] }) },
    Skin { id: "ICE", number: 6, title: "@DUNGEON_SKIN_ICE_NAME", way: Way::Orbs(500), door: Some(Door { orbs: 1500, perks: &[(Perk::Ritual, 1)] }) },
    Skin { id: "CASTLE", number: 7, title: "@DUNGEON_SKIN_CASTLE_NAME", way: Way::Orbs(700), door: Some(Door { orbs: 1500, perks: &[(Perk::Return, 1)] }) },
    Skin { id: "NORDIC", number: 8, title: "@DUNGEON_SKIN_NORDIC_NAME", way: Way::Orbs(1500), door: Some(Door { orbs: 3000, perks: &[(Perk::Defence, 1), (Perk::Ritual, 2)] }) },
    Skin { id: "DAY_OF_THE_DEAD", number: 9, title: "@DUNGEON_SKIN_DOD_NAME", way: Way::Orbs(1500), door: Some(Door { orbs: 3000, perks: &[(Perk::Return, 1), (Perk::Steal, 2)] }) },
    Skin { id: "CRYPT", number: 10, title: "@DUNGEON_SKIN_CRYPT_NAME", way: Way::Orbs(2000), door: Some(Door { orbs: 7500, perks: &[(Perk::Steal, 1), (Perk::Best, 3), (Perk::Gold, 1)] }) },
    Skin { id: "BIRTHDAY", number: 11, title: "@DUNGEON_SKIN_BIRTHDAY_NAME", way: Way::Event, door: None },
    Skin { id: "ATLANTIS", number: 12, title: "@ATLANTIS_TRAP_COSTUMES", way: Way::Event, door: None }, // the name is ours
    Skin { id: "HALLOWEEN", number: 13, title: "@DUNGEON_SKIN_HALLOWEEN_NAME", way: Way::Event, door: None },
];

pub fn skin(id: &str) -> Option<&'static Skin> {
    SKINS.iter().find(|one| one.id == id)
}
