//! Upgrades: the Tower for gold and the Tree for tears. In each branch there is one at the top, with exactly two limbs under it.

use serde::Deserialize;
use serde_json::Number;

use super::rules;

pub const GATE: i64 = 4; // the level the previous one must be raised to in order to open the next in a limb
pub const MERCHANT: &str = "upgrade_merchant";
pub const LOCK: &str = "upgrade_lock";
pub const PICKS_MOST: &str = "upgrade_max_lock_picks";
pub const PICKS_SPEED: &str = "upgrade_lock_pick_speed";
pub const MINE_SIZE: &str = "upgrade_gold_mine_capacity";
pub const MINE_SPEED: &str = "upgrade_gold_mine_speed";
pub const DEFENCE: &str = "upgrade_defence_chance";
pub const SKULLS: &str = "upgrade_skull_money";
/// Tree: chance not to break a tooth, not to waste a pick on a false keyhole, not to lose health, and ritual seconds per raid.
pub const TEETH: &str = "upgrade_strong_teeth";
pub const LOCKPICKER: &str = "upgrade_master_lockpicker";
pub const HEARTBEAT: &str = "upgrade_revitalizing_heartbeat";
pub const BERSERKER: &str = "upgrade_rituals_berserker";

pub const MINE_START: f64 = 1370.0; // gold in a new player's mine, as in the original

/// Each branch builds simultaneously and with its own money.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Branch {
    Tower,
    Tree,
}
pub const BRANCHES: [Branch; 2] = [Branch::Tower, Branch::Tree];

#[derive(Deserialize)]
pub struct Castle {
    pub tower: Vec<Upgrade>,
    pub tree: Vec<Upgrade>,
}

/// The lists go by level from zero; the first level is there from the start, so its price and time are zeros.
#[derive(Deserialize)]
pub struct Upgrade {
    pub id: String,
    pub parent: String,
    pub title: String,
    pub text: String,
    pub unit: String,
    pub values: Vec<Number>,
    /// Gold for the Tower, tears for the Tree.
    pub price: Vec<i64>,
    pub seconds: Vec<i64>,
}

impl Upgrade {
    /// How many levels in total, counting the first.
    pub fn levels(&self) -> i64 {
        self.price.len() as i64
    }
}

impl Castle {
    pub fn branch(&self, branch: Branch) -> &[Upgrade] {
        if branch == Branch::Tower { &self.tower } else { &self.tree }
    }

    /// A tree the game can draw: the first upgrade has exactly two children, the others no more than one, and ids are among those that have
    /// a picture. Otherwise the game crashes.
    pub fn check(&self) -> Result<(), String> {
        for tree in [&self.tower, &self.tree] {
            let root = tree.first().ok_or("castle.json: there are no upgrades")?;
            for (n, one) in tree.iter().enumerate() {
                let children = tree.iter().filter(|other| other.parent == one.id).count();
                let placed = if n == 0 { one.parent.is_empty() } else { tree[..n].iter().any(|other| other.id == one.parent) };
                let shaped = if one.id == root.id { children == 2 } else { children <= 1 };
                let even = one.price.len() == one.seconds.len() && one.price.len() == one.values.len();
                if !(placed && shaped && even && KNOWN.contains(&one.id.as_str())) {
                    return Err(format!("castle.json: the game won't understand the upgrade {}", one.id));
                }
            }
        }
        Ok(())
    }
}

const KNOWN: [&str; 12] = [
    MINE_SIZE, LOCK, PICKS_MOST, MINE_SPEED, PICKS_SPEED, SKULLS, DEFENCE, MERCHANT, TEETH, LOCKPICKER, HEARTBEAT, BERSERKER,
];

/// All upgrades, the Tower first.
pub fn all() -> impl Iterator<Item = &'static Upgrade> {
    rules().castle.tower.iter().chain(&rules().castle.tree)
}

pub fn upgrade(id: &str) -> Option<&'static Upgrade> {
    all().find(|upgrade| upgrade.id == id)
}

/// Which branch the upgrade grows in.
pub fn branch_of(id: &str) -> Branch {
    if rules().castle.tree.iter().any(|one| one.id == id) { Branch::Tree } else { Branch::Tower }
}

/// What the upgrade gives at this level.
pub fn value(id: &str, level: i64) -> f64 {
    upgrade(id).and_then(|one| one.values.get(level as usize).or(one.values.last())).and_then(Number::as_f64).unwrap_or(0.0)
}

const HOLES: i64 = 4;
pub const HOLES_LEAST: i64 = HOLES;
pub const HOLES_MOST: i64 = 12;
/// Lock: nine levels each of wooden, iron and gold (wiki). Picks per attempt.
pub const PICKS_PER_HOLE: [i64; 27] = [1, 1, 1, 1, 1, 1, 1, 1, 1, 3, 3, 3, 3, 3, 3, 3, 3, 3, 6, 6, 6, 6, 6, 6, 6, 6, 6];

pub fn lock_holes(door: i64) -> i64 {
    (HOLES + door % 9).min(HOLES_MOST)
}

/// A full stock of picks for orbs (wiki).
pub const REFILL_PRICE: i64 = 9;

pub fn pick_price(door: i64) -> i64 {
    PICKS_PER_HOLE[(door.max(0) as usize).min(PICKS_PER_HOLE.len() - 1)]
}
