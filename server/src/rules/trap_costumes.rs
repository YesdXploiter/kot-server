//! Trap costumes. The list is from the game: it cannot draw others. The price is made up, none was found online.

/// The thief level from which the game shows the costumes tab.
pub const LEVEL: i64 = 10;
/// Orbs for any costume.
pub const PRICE: i64 = 500;

/// Traps that have a costume of every theme: kind and start of the id.
const TRAPS: [(i64, &str); 6] = [(4, "gun"), (6, "homing_cannon"), (9, "red_guard"), (10, "blue_guard"), (21, "ricochet"), (42, "elk")];
const THEMES: [(&str, &str); 9] = [
    ("halloween", "@TRAP_COSTUME_THEME_HALLOWEEN"), ("ice", "@TRAP_COSTUME_THEME_ICE"), ("magma", "@DUNGEON_SKIN_FIRE_NAME"), ("celestial", "@TRAP_COSTUME_THEME_CELESTIAL"), ("darkness", "@TRAP_COSTUME_THEME_DARKNESS"), ("xmas", "@TRAP_COSTUMES_THEME_XMAS"), ("lunar", "@TRAP_COSTUMES_THEME_LUNAR"),
    ("atlantis", "@ATLANTIS_TRAP_COSTUMES"), ("summer", "@SUMMER_FEST_TRAP_COSTUME"),
];
/// Traps that have a single costume.
const SINGLE: [(i64, &str, &str); 5] = [
    (14, "aiming_bird_summer", "@SUMMER_FEST_TRAP_COSTUME"), (39, "flame_gun_summer", "@SUMMER_FEST_TRAP_COSTUME"), (40, "boiler_summer", "@SUMMER_FEST_TRAP_COSTUME"), (46, "electro_cannon_summer", "@SUMMER_FEST_TRAP_COSTUME"), (48, "frog_king", "King"),
];

pub struct Suit {
    pub id: String,
    pub trap: i64,
    pub title: &'static str,
}

pub fn all() -> impl Iterator<Item = Suit> {
    let themed = TRAPS.iter().flat_map(|(trap, name)| THEMES.iter().map(move |(theme, title)| Suit { id: format!("{name}_{theme}"), trap: *trap, title }));
    themed.chain(SINGLE.map(|(trap, id, title)| Suit { id: id.into(), trap, title }))
}

pub fn suit(id: &str) -> Option<Suit> {
    all().find(|one| one.id == id)
}
