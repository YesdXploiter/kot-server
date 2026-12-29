//! Game settings (the `GameConfigData` message). The APK doesn't have them, so they were put together anew.
//!
//! Only the fields whose meaning is known are here; for the rest the game takes default values.

use super::*;
use crate::msg;
use crate::proto::Maybe;
use castle::Upgrade;
use sim::{BLUE_RADIUS, RED_WALK};

const BEAT: i64 = 1; // how often the game asks the server, seconds. It listens to nothing on its own and learns of a disconnect only this way; 30 in the original
const IDLE_MS: i64 = 120_000; // without touches before "You have been disconnected due to inactivity."; the game waits the same without the field

/// `money`: what is paid with, 1 gold, 4 tears.
fn upgrades(list: &[Upgrade], money: u32) -> Vec<Msg> {
    list.iter().map(|one| {
        msg! { 1 => &one.id, 2 => &one.parent, 3 => &one.title, 4 => &one.text, 5 => true,
               6 => one.values.iter().map(|value| value.to_string()).collect::<Vec<_>>(),
               7 => one.price.iter().map(|price| msg! { money => *price }).collect::<Vec<_>>(), 8 => one.seconds.clone(), 9 => &one.unit }
    }).collect()
}

fn totems() -> Vec<Msg> {
    (1..=totem::TOTEMS).map(|level| {
        let spec = totem::totem(level);
        let odds = totem::artifact_odds(level).iter().enumerate().map(|(n, weight)| msg! { 1 => n + 1, 2 => *weight });
        msg! { 1 => level, 2 => spec.minutes as f64 / 60.0, 3 => spec.largest, 4 => totem::set_prices(level),
               5 => spec.teeth, 6 => spec.sockets, 7 => odds.collect::<Vec<_>>(), 8 => spec.bonus }
    }).collect()
}

const EFFECTS: [(&str, &str); 4] = [
    ("@EFFECT_TITLE_THIEF_HP", "@EFFECT_DESCRIPTION_THIEF_HP"),
    ("@EFFECT_TITLE_GOLD_BONUS", "@EFFECT_DESCRIPTION_GOLD_BONUS"),
    ("@UPGRADE_STEAL_CHANCE_TITLE", "@UPGRADE_STEAL_CHANCE"),
    ("@UPGRADE_BEST_ITEM_STEAL_CHANCE_TITLE", "@UPGRADE_BEST_ITEM_STEAL_CHANCE"),
];

/// 1 id, 2 levels `{1 bonuses {1 kind, 2 amount, 3 in percent}, 2 price}`, 3 name, 4 which throne of which level is required, 8 place.
fn thrones(rules: &Rules) -> Vec<Msg> {
    rules.thrones.iter().enumerate().map(|(n, throne)| {
        let steps = throne.levels.iter().map(|step| {
            let gains = [step.health, step.gold, step.gem, step.best].into_iter().enumerate().filter(|(_, much)| *much > 0)
                .map(|(kind, much)| msg! { 1 => kind + 1, 2 => much as f64, 3 => kind > 0 });
            let artifacts = step.artifacts.iter().map(|(kind, count)| msg! { 1 => *kind, 2 => *count });
            msg! { 1 => gains.collect::<Vec<_>>(), 2 => msg! { 1 => step.price, 3 => artifacts.collect::<Vec<_>>() } }
        });
        let before = n.checked_sub(1).map(|before| &rules.thrones[before]).filter(|_| !throne::HONOURS.contains(&throne.id.as_str()));
        msg! { 1 => &throne.id, 2 => steps.collect::<Vec<_>>(), 3 => &throne.title, 5 => false, 8 => n,
               4 => Maybe(before.map(|before| vec![msg! { 1 => &before.id, 2 => before.levels.len() - 1 }])) }
    }).collect()
}

/// 1 id, 2 name, 3 rank, 4 wardrobe place, 5 description, 6 is in the machine, 7 price, 8 more lines on how to get it.
fn costume_list(rules: &Rules) -> Vec<Msg> {
    rules.costumes.iter().enumerate().map(|(n, one)| {
        let price = one.price().map_or_else(Msg::default, |orbs| msg! { 2 => orbs });
        msg! { 1 => &one.id, 2 => &one.title, 3 => one.rank, 4 => msg! { 1 => n % 4, 2 => n / 4 }, 5 => &one.text,
               6 => one.in_machine(), 7 => price, 9 => false,
               8 => Maybe(one.note.as_ref().map(|note| vec![note])) }
    }).collect()
}

/// 1 id, 2 name, 3 kind (0 keys, 1 glove, 2 mask, 3 crown), 4 step (the crown has none), 6 and 7 shares of guilds that move up and down,
/// 8 rewards by place {1 place, 2 reward, 3 chest}.
fn arenas() -> Vec<Msg> {
    let share = |places: i64, moves: bool| if moves { places as f64 / guild::SIZE as f64 } else { 0.0 };
    (1..).zip(guild::ARENAS).map(|(n, title)| {
        // The reward from this place up to the next entry, 3 is which chest. The game starts every entry with a header, so there are no more
        // entries than rewards
        let prize = |place| msg! { 1 => place, 2 => msg! { 2 => guild::prize(n, place).money() }, 3 => n };
        msg! { 1 => guild::arena_id(n), 2 => title, 3 => (n - 1) / guild::STEPS, 4 => if n == guild::CROWN { 0 } else { (n - 1) % guild::STEPS + 1 },
               6 => share(guild::UP, n < guild::CROWN), 7 => share(guild::SIZE - guild::STAY, n > 1), 8 => vec![prize(1), prize(guild::UP + 1)], 10 => prize(guild::STAY + 1) }
    }).collect()
}

/// 1 the last level that is not lost, 2 levels {1 number, 2 XP, 3 places}, 3 gem bonuses by level, 5 last level.
fn guild_levels() -> Msg {
    let bonuses = |level| guild::BONUSES.map(|kind| msg! { 1 => kind as i64, 2 => guild::bonus(kind, level) }).to_vec();
    msg! {
        1 => guild::LEVEL_LASTING,
        2 => (1..=guild::LEVEL_MOST).map(|level| msg! { 1 => level, 2 => guild::xp_needed(level), 3 => guild::seats(level) }).collect::<Vec<_>>(),
        3 => (1..=guild::LEVEL_MOST).map(|level| msg! { 1 => level, 4 => bonuses(level) }).collect::<Vec<_>>(),
        5 => guild::LEVEL_MOST,
    }
}

/// 1 emeralds for a ritual and 2 price of saving: from which gem rating; 3 smallest gem (any), 5 artifacts in the shop
/// {1 id, 2 price, 3 {1 rarity, 2 how many gems}}, 6 from which Treasure Hall rating what step to an artifact.
fn treasure_hall() -> Msg {
    let table = |count: fn(i64) -> i64| hall::EMERALDS.iter().map(|(least, _)| msg! { 1 => *least, 2 => count(*least) }).collect::<Vec<_>>();
    msg! { 1 => table(hall::emeralds), 2 => table(hall::price), 3 => 0, 5 => hall::CASES.iter().map(|one| msg! { 1 => one.id, 2 => msg! { 2 => one.orbs },
        3 => one.inside.iter().map(|(rarity, count)| msg! { 1 => *rarity, 2 => *count }).collect::<Vec<_>>() }).collect::<Vec<_>>(), 6 => hall::STEPS.iter().map(|(start, step)| msg! { 1 => *start, 2 => *step }).collect::<Vec<_>>() }
}

/// The set of levels of one map. A level: 1 name, 4 number of the dungeon with a totem next to it, 5 number of the mine next to it, 6 look.
fn solo_maps() -> Vec<Msg> {
    solo::MAPS.iter().enumerate().map(|(map, look)| {
        let levels = (0..solo::ON_MAP).map(|n| {
            let mut level = msg! { 1 => (1 + map * solo::ON_MAP + n).to_string(), 2 => "", 3 => "", 6 => *look, 7 => 0 };
            if n == 0 {
                level.set(5, map + 1); // mine entrance: there is exactly one spot for it on the map
                level.set(4, Maybe((map == 0).then_some(0)));
            }
            level
        });
        msg! { 1 => levels.collect::<Vec<_>>(), 2 => map, 3 => *look }
    }).collect()
}

pub fn build(rules: &Rules) -> Msg {
    let shares = || raid::STAR_SHARE.iter().enumerate().map(|(n, share)| msg! { 1 => n + 1, 2 => *share }).collect::<Vec<_>>();
    let kinds = |value: fn(i64) -> f64| throne::ARTIFACTS.iter().map(|kind| msg! { 1 => *kind, 2 => value(*kind) }).collect::<Vec<_>>();
    msg! {
        2 => (1..=LEVEL_MOST).filter_map(xp_needed).collect::<Vec<_>>(),
        4 => throne::GOLD_PER_ORB,
        6 => LEVEL_ORBS,
        9 => castle::REFILL_PRICE,
        10 => raid::STAR_LIMITS.iter().enumerate().map(|(n, limit)| msg! { 1 => *limit, 2 => n + 1 }).collect::<Vec<_>>(),
        11 => vec![msg! { 1 => raid::DEATHS_TO_DISARM, 2 => raid::DISARMED }],
        12 => shares(), // share of gold by stars
        13 => shares(), // share of the chance to steal a gem
        14 => raid::SKIP_PRICE,
        15 => totems(),
        16 => solo_maps(),
        17 => totem::POTION_TEXTS.iter().map(|(id, name, text)| msg! { 1 => *id, 3 => *name, 4 => *text }).collect::<Vec<_>>(),
        18 => totem::POTION_PRICE,
        19 => totem::STORAGE,
        20 => upgrades(&rules.castle.tower, 1),
        22 => CRYSTAL_XP,
        23 => castle::HOLES_MOST,
        24 => castle::HOLES_LEAST,
        25 => castle::PICKS_PER_HOLE.to_vec(),
        26 => (1..=totem::SHAPES.len()).map(|kind| msg! { 1 => kind, 2 => totem::SELL_RATE }).collect::<Vec<_>>(),
        27 => solo::MINES.iter().map(|mine| msg! { 1 => mine.number, 2 => mine.level }).collect::<Vec<_>>(),
        // Gold mine: what share it gives per collection and after how many seconds gold appears again
        28 => 1.0,
        29 => 60.0,
        33 => rules.missions.first.iter().chain(&rules.missions.later)
            .map(|one| msg! { 1 => &one.id, 2 => &one.text, 3 => one.goals.clone() }).collect::<Vec<_>>(),
        37 => guild::PRICE,
        41 => rules.leagues.leagues.iter().enumerate().map(|(n, one)| msg! { 1 => &one.id, 2 => n + 1, 3 => &one.title }).collect::<Vec<_>>(),
        44 => totem::ORBS_PER_HOUR,
        46 => totem::CELL_PRICES.to_vec(),
        47 => rules.traps.iter().map(|trap| msg! { 1 => trap.kind, 2 => &trap.title, 4 => trap.damage.clone(),
            5 => (0..).map_while(|level| trap.price(level)).map(crate::guild::Cost::resources).collect::<Vec<_>>(), 6 => trap.seconds.clone() }).collect::<Vec<_>>(),
        49 => totem::SPIN_PRICES.to_vec(), // without prices the game crashes when it opens the artifact wheel
        50 => thrones(rules), // the roulette looks up the thief's throne in them, without it the game crashes
        51 => (1..).zip(EFFECTS).chain(guild::BONUSES.map(|bonus| (bonus as i64, bonus.words())))
            .map(|(kind, (title, text))| msg! { 1 => kind, 2 => text, 3 => title }).collect::<Vec<_>>(), // without the words the guild bonus window is empty
        // The trap changes its look at levels 7, 15 and 36 (counted from zero)
        53 => castle::GATE - 1, // from zero; without it the game writes "upgrade to level 1"
        54 => 6,
        55 => 14,
        135 => 35,
        56 => BEAT,
        59 => totem::POTIONS.iter().map(|(colour, id)| msg! { 1 => *colour, 2 => *id }).collect::<Vec<_>>(),
        60 => totem::SHAPES.to_vec(),
        68 => raid::CHANCE_LEAST,
        71 => shares(), // the same when retrieving your own gem
        73 => raid::CHANCE_MOST,
        // Guild chat. Without a length limit nothing can be typed in it, without a line count it is always empty
        84 => guild::TEXT_MOST, 85 => guild::ASK_SECONDS.0, 86 => guild::ASK_SECONDS.1, 87 => guild::LINES_MOST, 88 => true,
        90 => raid::SKIP_PRICE_MOST,
        110 => costume_list(rules),
        111 => costumes::REFUNDS.iter().enumerate().map(|(rank, orbs)| msg! { 1 => rank, 2 => *orbs }).collect::<Vec<_>>(),
        112 => costumes::least_fill(),
        113 => kinds(costumes::weight),
        114 => costumes::CHANCES.iter().map(|(least, row)| msg! { 1 => *least, 2 => row.to_vec() }).collect::<Vec<_>>(),
        115 => true, // without it the machine lesson counts as completed right away
        116 => throne::ARTIFACTS.iter().map(|kind| msg! { 1 => *kind, 2 => costumes::MACHINE_MOST }).collect::<Vec<_>>(),
        125 => quests::SLOTS,
        126 => quests::PARTS,
        127 => quests::QUESTS.iter().map(|one| msg! { 1 => one.id, 2 => one.icon, 3 => one.title, 5 => one.text, 6 => 1 }).collect::<Vec<_>>(),
        94 => super::tournament::config(),
        128 => quests::PRICE,
        129 => upgrades(&rules.castle.tree, 4),
        130 => maze::spinners(1),
        131 => maze::SIZES.iter().map(|size| msg! { 1 => size.level, 2 => msg! { 1 => size.side, 2 => size.side, 3 => size.traps.0, 4 => size.traps.1,
            5 => size.gap, 6 => size.gap_blades, 7 => 1 } }).collect::<Vec<_>>(),
        132 => maze::tears(1),
        139 => guild::STATUSES.iter().enumerate().map(|(n, (least, most, chests))| msg! { 1 => n + 1, 2 => *least, 3 => Maybe((*most < i64::MAX).then_some(*most)),
            4 => 1.0, 5 => *chests }).collect::<Vec<_>>(),
        77 => (1..=guild::CROWN).map(|n| msg! { 1 => guild::arena_id(n), 2 => msg! { 2 => msg! { 6 => guild::GLORY_BASE } } }).collect::<Vec<_>>(),
        78 => guild::ACTIVE,
        148 => true, // a thief enters for their own gem without lock picking, as in the original
        151 => (0..).zip(totem::RESTORE_PRICES).map(|(done, price)| msg! { 1 => done, 2 => price }).collect::<Vec<_>>(), // without prices the game crashes when "Restore the Totem" is pressed
        152 => vec![totem::SKIP], // how much it costs to skip the offered dungeon: first, second and on
        153 => guild::GLORY.iter().map(|(stones, glory)| msg! { 1 => *stones, 2 => *glory }).collect::<Vec<_>>(), // without it the battle tab crashes
        155 => (0..).zip(totem::MISS_SHARES).map(|(respins, share)| msg! { 1 => respins, 2 => share }).collect::<Vec<_>>(),
        156 => true, // a roulette miss during your own ritual strengthens it; without 155 it crashes
        158 => super::rush::prices(None),
        163 => treasure_hall(),
        178 => bazaar::config(),
        179 => true, // the "Promo" button in the settings
        181 => crate::game::stickers::config(&rules.stickers),
        182 => msg! { 1 => true, 2 => msg! { 1 => 1, 2 => super::secret::OPENING, 3 => 2 } }, // the secret slot and how many orbs it costs to open it
        184 => super::architect::config(rules.costumes.iter().find(|one| one.way == costumes::Way::Architect).map_or("", |one| &one.id)),
        187 => msg! { 1 => true }, // Star Master
        188 => super::cards::config(std::convert::identity),
        165 => crate::game::spells::config(),
        166 => daily::config(),
        164 => (1..=hall::UNIQUES).map(|kind| msg! { 1 => kind, 2 => hall::rarity(kind) }).collect::<Vec<_>>(), // without rarity the gem picture is picked at random
        160 => msg! { 1 => arenas(), 2 => guild::ROUNDS, 3 => msg! { 1 => 1, 2 => 2, 3 => guild::MEDALS } },
        167 => msg! { 1 => rules.traps.iter().flat_map(|trap| std::iter::repeat_n(trap.kind, random_traps::most(trap.kind))).collect::<Vec<_>>(),
            2 => random_traps::PRICES.map(|orbs| msg! { 2 => orbs }).to_vec(), 3 => random_traps::SET },
        169 => totem::TRAP_SETS.to_vec(),
        171 => guild_levels(),
        104 => totem::WORTH_BY_LEVEL.iter().map(|(level, worth)| msg! { 1 => *level, 2 => *worth }).collect::<Vec<_>>(),
        // Limits of the guards' handles in the editor: the red one's path and the radius of the blue one's circle. Without them a guard doesn't move,
        // and with exact ones you can't drag to the extreme value
        105 => RED_WALK.start() - 1, 106 => RED_WALK.end() + 1, 107 => BLUE_RADIUS.start() - 1, 108 => BLUE_RADIUS.end() + 1,
        189 => IDLE_MS,
        192 => true, // full shop; without it an empty window of money purchases opens next to orbs
    }
}
