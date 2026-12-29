//! The player's record as the phone sees it (the `UserInfo` message), and parcels.

use std::collections::BTreeMap;

use super::{answer, architect, bazaar, blessings, cards, castle, contracts, daily, events, feast, gems, guild, hall, league, mines, missions, pass, quests, race, rare, ritual, rush, shop, solo, spells, spinner, stars, stickers, throne, tournament, trap_costumes, traps};
use crate::account::{Account, Gem, Parcel, What};
use crate::clock::now;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::{self, LEVEL_ORBS, bazaar::Ware, costumes, dungeon, events::Event, guild::{self as guilds, Bonus}, league as leagues, spells::spell, throne::KING, totem};
use crate::world::World;

// UserInfo fields needed outside this file too
const RITUAL: u32 = 3;
pub const MONEY: u32 = 4;
const SHIELD: u32 = 5;
const LEVEL: u32 = 6;
const XP: u32 = 7;
const PICKS: u32 = 8;
pub const PARCELS: u32 = 26;
const SPARE_PICKS: u32 = 60;
const STORAGE: u32 = 15;
const MISSIONS: u32 = 34;
const MISSIONS_DONE: u32 = 35;
const PLACE: u32 = 40;
const QUESTS: u32 = 81;
const KEY: u32 = 82;
const GOLD_MINES: u32 = 16;
pub const GUILD_PLACE: u32 = 54;

// Parcel kinds, as the protocol numbers them (inside the game the numbers differ)
const RITUAL_DONE: i64 = 1;
const MINE: i64 = 5;
const CASTLE: i64 = 8;
const TRAP: i64 = 11;
const THRONE: i64 = 12;
const NEW_LEVEL: i64 = 13;
const SEASON: i64 = 10;
const RETURNED: i64 = 19;
pub const LETTER: i64 = 20;
const COSTUME: i64 = 24;
const SPHERE: i64 = 48;
const PERFECT_SPHERE: i64 = 44;
const CASE: i64 = 47;
const FOUND: i64 = 95;
const GUILD_BATTLE: i64 = 2;
const EXPELLED: i64 = 16;
const ARENA: i64 = 40;
const ALL_MINES: i64 = 26;
const LEAGUE_GOAL: i64 = 49;
const GIFT: i64 = 110;
const SECRET: i64 = 84;
const CRAZE: i64 = 83;
const PROMO: i64 = 72;
const LUCKY: i64 = 94;

/// Everything that finished on its own while the player was away.
pub fn settle(world: &mut World, me: &mut Account) {
    traps::settle(me);
    castle::settle(me);
    cards::settle(me);
    league::settle(world, me);
    mines::start_new(me);
    missions::settle(me);
    quests::settle(me);
    bazaar::settle(me);
    stars::settle(me);
    race::settle(world, me);
    tournament::settle(world, me);
    events::settle(world, me);
    rare::settle(world, me);
    feast::settle(world, me);
    rush::settle(world, me);
    pass::settle(world, me);
    contracts::settle(world, me);
}

/// A timer: how much has passed, the total and the speed, seconds per hour (0 is shown by the game as a pause).
pub fn timer(passed: f64, length: f64, speed: f64) -> Msg {
    msg! { 1 => passed.min(length), 2 => length as i64, 3 => speed }
}

pub fn gem(gem: &Gem, burning: bool) -> Msg {
    dungeon::gem(gem.slot, gem.value, gem.colour, burning)
}

/// A player in lists: `ShortUserInfo`, and the same with throne and costume.
pub fn short(one: &Account) -> Msg {
    msg! { 1 => &one.id, 2 => &one.name, 3 => one.rating(), 4 => one.level }
}
pub fn ranked(one: &Account) -> Msg {
    msg! { 1 => short(one), 2 => throne::last(one).0, 3 => &one.costume }
}

/// Gems in the totem, sockets counted from zero: they are visible at home.
pub fn in_totem(me: &Account) -> Vec<Msg> {
    let cells = me.cell_count();
    me.socket_gems().map(|one| dungeon::gem(one.slot - cells, one.value, one.colour, ritual::holds(me, one.slot))).collect()
}

/// Reply to an action after which the game needs the whole record again.
pub fn fresh(world: &World, me: &Account) -> Msg {
    msg! { answer::USER => info(world, me) }
}

pub fn info(world: &World, me: &Account) -> Msg {
    let cells = me.cell_count();
    let kinds = |list: &std::collections::BTreeMap<i64, i64>| list.iter().map(|(kind, count)| msg! { 1 => *kind, 2 => *count }).collect::<Vec<_>>();
    let (throne_name, throne_level) = throne::last(me);
    let storage = msg! {
        1 => in_totem(me), // if not all of them are here, there is a "!" mark above the totem
        2 => me.gems.iter().map(|one| gem(one, ritual::holds(me, one.slot))).collect::<Vec<_>>(),
        3 => cells,
        12 => me.potions.iter().map(|(name, count)| msg! { 1 => name, 2 => *count }).collect::<Vec<_>>(),
        13 => castle::list(me),
        15 => me.totem.broken.clone(), // totem teeth on the storage screen; at home they come from field 38
        // Only the latest throne: the game figures out the completed ones itself, and crashes on two at once after a new one is created
        16 => vec![msg! { 1 => throne_name, 2 => throne_level }],
        18 => me.totem.restored, // the game takes the restore price from it
        17 => Maybe(me.socket_gems().last().map(|one| one.colour)), // the game draws the reward from it even before the launch
    };
    let (open, done) = missions::list(me);
    let (timers, mined) = mines::list(me);
    let mut parcels: Vec<Msg> = me.parcels.iter().filter(|note| events::is_shown(note)).map(parcel).collect();
    parcels.extend(ritual_parcel(world, me));
    let season = me.league.as_ref().map(|one| timer(now() - one.started, one.ends - one.started, 3600.0));
    let last = me.league.as_ref().and_then(|one| one.last).unwrap_or(me.league_number());
    let level = me.totem.level;
    let offers = shop::offers(me);
    let mut out = msg! {
        1 => &me.id, 2 => &me.name,
        RITUAL => ritual::progress(me),
        MONEY => msg! { 1 => me.gold, 2 => me.orbs, 3 => kinds(&me.artifacts), 4 => me.tears, 5 => me.emeralds, 6 => me.glory, 7 => me.suns.common, 8 => me.suns.strong },
        SHIELD => (me.shield - now()).max(0.0) as i64, // seconds; the game adds up the rating from the gems itself
        LEVEL => me.level, XP => me.xp,
        PICKS => msg! { 1 => me.grown_picks(), 2 => me.picks_most(), 3 => me.picks_speed() },
        9 => me.castle_level(rules::castle::LOCK),
        11 => me.castle_value(rules::castle::MERCHANT) as f64 / 100.0,
        12 => vec![msg! { 1 => level - 1, 2 => me.trap_sets.clone() }],
        13 => solo::list(me), 14 => solo::map(me),
        STORAGE => storage,
        GOLD_MINES => vec![mines::gold(me)],
        17 => throne_name,
        PARCELS => parcels,
        28 => timers,
        29 => level - 1,
        30 => castle::running(me),
        32 => traps::list(me),
        33 => mined,
        MISSIONS => open,
        MISSIONS_DONE => done,
        36 => me.tutorial.clone(),
        38 => vec![ritual::totem(me)],
        39 => &leagues::league(me.league_number()).id,
        PLACE => league::place(world, me),
        41 => Maybe(season),
        42 => &leagues::league(last).id,
        44 => throne::health(me),
        93 => me.ritual.as_ref().map_or(0, |ritual| ritual.extra), // earned by roulette misses
        // Past the last described dungeon the game must take the settings of the last one
        45 => Maybe((level >= totem::TOTEMS).then_some(level)), // with it the "Skip" button also appears when inspecting the next one
        85 => me.counts.get("returned").copied().unwrap_or(0), // how many gems were returned: this is for the own profile, in someone else's it comes from the card
        90 => me.skips,
        47 => me.trap_set,
        48 => Maybe(me.artifact.as_ref().map(|spun| spun.kind)),
        52 => &me.code, // "Player ID" in the settings
        53 => me.preferences.iter().map(|(key, value)| msg! { 1 => key, 2 => value }).collect::<Vec<_>>(),
        SPARE_PICKS => me.spare_picks,
        61 => offers.iter().map(|offer| shop::message(me, offer)).collect::<Vec<_>>(), // without this list the shop doesn't trust the tabs
        75 => &me.costume,
        76 => me.costumes.clone(),
        77 => msg! { 3 => kinds(&me.machine) },
        78 => costumes::fill(&me.machine),
        QUESTS => quests::list(me),
        KEY => me.quests.parts,
        96 => Maybe(hall::message(me)),
        97 => spells::message(me),
        102 => daily::message(me),
        111 => bazaar::message(me),
        114 => architect::message(me), 115 => !me.stock, // the "Subscriptions" tab: without our fixes it sells for real money or crashes the client
        120 => cards::message(me),
        112 => stickers::message(me),
        73 => Maybe(me.honours.contains_key(KING).then_some(true)), // King of Kings: they don't need the other thrones
        116 => trap_costumes::list(me),
        118 => me.gold_most(),
        119 => stars::message(me),
        125 => Maybe(race::brief(world, me)), 128 => blessings::message(me), 129 => Maybe(spinner::message(me)),
        121 => feast::purse(world, me), 123 => Maybe(feast::message(me)),
        126 => shop::tabs(world, me, &offers), 130 => contracts::message(me),
    };
    out.0.extend(guild::about(world, me).0);
    out.0.extend(tournament::about(world, me).0);
    let (mut happens, rare) = (events::profile(me), rare::profile(world, me));
    happens.0.extend(rare.0);
    out.with(106, happens)
}

/// Fields of the short record and the same fields of the full one. The game zeroes whatever the short one lacks: without the guild place the
/// thief "drops out" of the guild.
const SHORT: [(u32, u32); 20] = [
    (1, RITUAL), (2, MONEY), (3, SHIELD), (4, LEVEL), (5, XP), (6, PICKS), (7, SPARE_PICKS), (8, STORAGE), (9, GOLD_MINES), (10, PARCELS),
    (11, MISSIONS), (12, MISSIONS_DONE), (13, PLACE), (14, GUILD_PLACE), (15, 56), (16, 59), (17, QUESTS), (18, KEY), (19, 84), (20, 67),
];

/// After a raid the game gets a short record with different field numbers.
pub fn after_raid(world: &World, me: &Account) -> Msg {
    let (info, mut out) = (info(world, me), Msg::default());
    for (field, source) in SHORT {
        out.set(field, Maybe(info.get(source).cloned()));
    }
    out
}

/// The part of the player's record that others change: parcels, guild, league and place in it. Also what a request's reply said nothing about:
/// finished contracts after a raid, the Architect and Lock Breaker Cards term after a purchase.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outside {
    parcels: Vec<String>,
    guild: Option<Msg>,
    league: (i64, i64),
    contracts: usize,
    architect: f64,
    cards: BTreeMap<String, f64>,
    /// Event booster, tickets and sticks: the shop sells them.
    stock: (usize, i64, i64),
}

pub fn outside(world: &World, me: &Account) -> Outside {
    Outside { parcels: me.parcels.iter().map(|note| note.id.clone()).collect(), guild: guild::banner_of(world, &me.id), league: (me.league_number(), league::place(world, me) as i64), contracts: contracts::ready(me), architect: me.architect, cards: me.cards.clone(), stock: (me.fair.boost, me.fair.tickets, me.guest.fever.sticks) }
}

pub fn parcel(note: &Parcel) -> Msg {
    let mut out = msg! { 1 => &note.id };
    let money = |gold: i64, orbs: i64| vec![msg! { 2 => msg! { 1 => gold, 2 => orbs } }];
    match &note.what {
        What::League { place, gold, orbs, early, .. } => {
            out.set(2, if *early { LEAGUE_GOAL } else { SEASON });
            out.set(3, money(*gold, *orbs));
            out.set(20, *place);
        }
        What::Mined { mined, all } => {
            out.set(2, if *all { ALL_MINES } else { MINE });
            out.set(3, vec![msg! { 4 => mined.iter().map(|one| gem(one, false)).collect::<Vec<_>>() }]);
        }
        What::Throne { throne } => out = out.with(2, THRONE).with(10, throne),
        What::Castle { castle } => out = out.with(2, CASTLE).with(10, castle),
        What::Costume { costume } => out = out.with(2, COSTUME).with(10, costume),
        // The game draws the artifact by its kind; a perfect one always holds more than one gem
        What::Sphere { uniques } => out = out.with(2, if uniques.len() > 1 { PERFECT_SPHERE } else { SPHERE }).with(3, vec![msg! { 15 => hall::uniques(uniques.iter().map(|kind| (*kind, 1))) }]),
        What::Case { case, inside } => {
            let reward = msg! { 15 => hall::uniques(inside.iter().map(|kind| (*kind, 1))) };
            out = out.with(2, CASE).with(3, vec![reward]).with(28, case.as_str());
        }
        What::Found { found, orbs, emeralds, potion } => {
            let reward = msg! { 2 => msg! { 1 => *found, 2 => *orbs, 5 => *emeralds }, 5 => Maybe(potion.as_ref().map(|name| vec![msg! { 1 => name, 2 => 1 }])) };
            out = out.with(2, FOUND).with(3, vec![reward]);
        }
        What::Level { .. } => out.set(2, NEW_LEVEL), // the window takes the reward from setting 6 and the pick limit
        What::Trap { trap } => out = out.with(2, TRAP).with(13, *trap),
        What::Gift { gift, orbs } => out = out.with(2, GIFT).with(3, money(*gift, *orbs)),
        What::Lucky { lucky, place } => out = out.with(2, LUCKY).with(31, bazaar::rewards(std::slice::from_ref(lucky))).with(38, *place),
        What::Present { present } => {
            let (reward, rest) = letter(present);
            out = out.with(2, LETTER).with(18, "Gift").with(19, format!("This is for you from the server owner{rest}")).with(3, vec![reward]);
        }
        What::Promo { promo } => out = out.with(2, PROMO).with(31, bazaar::rewards(promo)),
        What::Letter { title, letter, gold, orbs } => {
            out = out.with(2, LETTER).with(18, title).with(19, letter);
            out.set(3, Maybe((gold + orbs > 0).then(|| money(*gold, *orbs))));
        }
        What::Battle { battle, won, glory, orbs, rating, xp } => {
            let ((ours, theirs), (one, two)) = ((guild::banner(&battle.ours), guild::banner(&battle.theirs)), battle.score);
            out = out.with(2, GUILD_BATTLE).with(3, vec![msg! { 2 => msg! { 2 => Maybe((*orbs > 0).then_some(*orbs)), 6 => *glory } }])
                .with(21, msg! { 1 => *xp, 2 => *rating, 3 => *won, 4 => one, 5 => two, 6 => ours, 7 => theirs });
        }
        What::Arena { season, arena, next, rank, wins, .. } => {
            out = out.with(2, ARENA).with(3, vec![msg! { 2 => guilds::prize(*arena, *rank).money() }])
                .with(27, msg! { 1 => *season, 2 => guilds::arena_id(*arena), 3 => guilds::arena_id(*next), 5 => *rank, 6 => *wins });
        }
        What::Expelled { expelled } => out = out.with(2, EXPELLED).with(15, guild::banner(expelled)),
        What::Secret { secret } => out = out.with(2, SECRET).with(3, vec![msg! { 4 => vec![gem(secret, false)] }]),
        What::Race { race, prize } => race::parcel(*race, prize.as_ref()).0.into_iter().for_each(|(field, value)| out.set(field, value)),
        What::Tickets { tickets, event } => out = out.with(2, events::gift_kind(*event)).with(30, events::ticket_reward(*event, *tickets)),
        What::Loot { loot, event, points } => out = out.with(2, events::loot_kind(*event)).with(31, events::loot(*event, *points, loot)),
        What::Skulls { skulls, bones, prize } => {
            let inside = prize.as_ref().map_or_else(|| events::points_reward(Event::Maze, *bones), bazaar::reward);
            out = out.with(2, events::loot_kind(Event::Maze)).with(31, msg! { 1 => true, 2 => vec![inside] }).with(32, *skulls);
        }
        What::Craze { craze } => out = out.with(2, CRAZE).with(31, bazaar::rewards(craze)),
        What::Flask { flask, prizes } => out = out.with(2, events::loot_kind(Event::Realm)).with(31, bazaar::rewards(prizes)).with(32, *flask),
        What::Mark { mark, prizes, full, event } => out = out.with(2, events::mark_kind(*event, *full)).with(31, bazaar::rewards(prizes)).with(37, *mark),
        What::Champion { champion, event, prizes } => events::champion(*champion, *event, prizes).0.into_iter().for_each(|(field, value)| out.set(field, value)),
        What::Cup { cup, place, score, prize } => tournament::parcel(cup, *place, *score, prize).0.into_iter().for_each(|(field, value)| out.set(field, value)),
        What::Pass { pass, premium } => pass::parcel(pass, *premium).0.into_iter().for_each(|(field, value)| out.set(field, value)),
        // Instead of a face the game draws the guild badge: it takes the face itself only from the social network
        What::Returned { returned, by, of } => out = out.with(2, RETURNED).with(3, vec![msg! { 4 => vec![gem(returned, false)] }]).with(15, Maybe(of.as_ref().map(guild::banner))).with(17, by),
    }
    out
}

/// Items in a letter: what is drawn as pictures, and lines about what has no picture in a letter.
pub fn letter(wares: &[Ware]) -> (Msg, String) {
    let (mut money, mut artifacts, mut uniques, mut gems, mut potions, mut rest) = (Msg::default(), vec![], vec![], vec![], vec![], String::new());
    let mut picks = 0;
    for ware in wares {
        match ware {
            Ware::Gold(gold) => money.set(1, *gold),
            Ware::Orbs(orbs) => money.set(2, *orbs),
            Ware::Tears(tears) => money.set(4, *tears),
            Ware::Emeralds(emeralds) => money.set(5, *emeralds),
            Ware::Glory(glory) => money.set(6, *glory),
            Ware::Suns(suns) => {
                money.set(7, *suns);
                rest += &format!("\nSuns: {suns}");
            }
            Ware::Strong(suns) => {
                money.set(8, *suns);
                rest += &format!("\nSupersuns: {suns}");
            }
            Ware::Artifact(kind, count) => artifacts.push(msg! { 1 => *kind, 2 => *count }),
            Ware::Unique(kind, count) => uniques.push((*kind, *count)),
            Ware::Gem { value, colour } => gems.push(gem(&Gem { slot: 0, value: *value, colour: *colour }, false)),
            Ware::Potion(name, count) => potions.push(msg! { 1 => name, 2 => *count }),
            Ware::Picks(count) => picks = *count,
            Ware::Spell(id, minutes) => rest += &format!("\nSpell \"{}\" for {} h", spell(id).map_or("", |spell| spell.title), (minutes + 59) / 60),
            Ware::Costume(_) | Ware::Coin(..) => {} // such things are not put into letters
        }
    }
    money.set(3, artifacts);
    (msg! { 2 => money, 4 => gems, 5 => potions, 12 => Maybe((picks > 0).then_some(picks)), 15 => hall::uniques(uniques) }, rest)
}

fn ritual_parcel(world: &World, me: &Account) -> Option<Msg> {
    let ready = ritual::ready(me)?;
    let (gem_won, potion) = ritual::reward(me, guild::percent(world, &me.id, Bonus::Ritual))?;
    let emeralds = hall::emeralds(me, gem_won.value);
    let reward = msg! { 2 => Maybe((emeralds > 0).then(|| msg! { 5 => emeralds })), 4 => vec![gem(&gem_won, false)], 5 => Maybe(potion.map(|name| vec![msg! { 1 => name, 2 => 1 }])) };
    Some(msg! { 1 => ready.id, 2 => RITUAL_DONE, 3 => vec![reward], 12 => ready.spared, 14 => ready.tooth }) // when the reward is collected, the game shows how this tooth broke or survived
}

/// XP is counted within a level. A new level brings a parcel.
pub fn add_experience(me: &mut Account, xp: i64, picks: i64) {
    me.xp += xp;
    while let Some(needed) = rules::xp_needed(me.level).filter(|needed| me.xp >= *needed) {
        me.xp -= needed;
        me.level += 1;
        me.parcel(format!("level-{}", me.level), What::Level { level: me.level, orbs: LEVEL_ORBS });
    }
    mines::start_new(me);
    me.add_picks(picks);
}

/// Opens all arena chests.
pub fn open_chests(me: &mut Account) -> Vec<guilds::Goods> {
    let chests: Vec<guilds::Goods> = std::mem::take(&mut me.chests).into_iter().map(guilds::chest).collect();
    chests.iter().for_each(|goods| guild::receive(me, *goods));
    chests
}

/// Hands out the items. Returns the new gems.
fn unpack(me: &mut Account, wares: &[Ware]) -> Vec<Gem> {
    let before = me.gems.clone();
    wares.iter().for_each(|ware| bazaar::give(me, ware));
    me.gems.iter().filter(|one| !before.contains(one)).cloned().collect()
}

/// Opens a parcel. Returns the new gems if they are to be shown with an animation.
pub fn open_parcel(me: &mut Account, id: &str) -> Option<Vec<Gem>> {
    let place = me.parcels.iter().position(|note| note.id == id)?;
    match me.parcels.remove(place).what {
        What::League { gold, orbs, .. } | What::Gift { gift: gold, orbs } => {
            me.orbs += orbs;
            me.add_gold(gold);
        }
        What::Present { present } | What::Promo { promo: present } => return Some(unpack(me, &present)),
        What::Lucky { lucky, .. } => return Some(unpack(me, &[lucky])),
        What::Letter { gold, orbs, .. } => {
            me.orbs += orbs;
            me.add_gold(gold);
        }
        What::Level { orbs, .. } => {
            me.orbs += orbs;
            me.fill_picks();
        }
        What::Battle { glory, orbs, .. } => {
            me.glory += glory;
            me.orbs += orbs;
        }
        What::Arena { arena, rank, chests, .. } => {
            let prize = guilds::prize(arena, rank);
            (me.orbs, me.tears, me.glory) = (me.orbs + prize.orbs, me.tears + prize.tears, me.glory + prize.glory);
            me.chests.extend((0..chests).map(|_| arena));
        }
        What::Race { prize, .. } => prize.iter().for_each(|prize| bazaar::give(me, prize)),
        What::Tickets { tickets, .. } => events::give(me, tickets),
        What::Skulls { bones, prize, .. } => {
            events::score(me, Event::Maze, bones);
            prize.iter().for_each(|ware| bazaar::give(me, ware));
        }
        What::Loot { loot, event, points } => {
            events::score(me, event, points);
            loot.iter().for_each(|ware| bazaar::give(me, ware));
        }
        What::Craze { craze: wares } | What::Mark { prizes: wares, .. } | What::Flask { prizes: wares, .. } | What::Champion { prizes: wares, .. } => wares.iter().for_each(|ware| bazaar::give(me, ware)),
        What::Cup { prize, .. } => return Some(unpack(me, &[prize])),
        What::Costume { costume } => super::costumes::gain(me, &costume),
        What::Pass { pass, .. } => pass.iter().for_each(|prize| bazaar::give(me, prize)),
        What::Sphere { uniques } => hall::keep(me, &uniques),
        What::Case { inside, .. } => hall::keep(me, &inside),
        What::Found { found, orbs, emeralds, potion } => {
            me.add_gold(found);
            (me.orbs, me.emeralds) = (me.orbs + orbs, me.emeralds + emeralds);
            potion.into_iter().for_each(|name| *me.potions.entry(name).or_default() += 1);
        }
        What::Mined { mined, all: true } => return Some(mined.into_iter().filter(|one| me.gems.contains(one)).collect()),
        What::Secret { secret } => {
            let kept = gems::store(me, secret.value, secret.colour);
            return Some(me.gems.iter().filter(|one| **one == kept).cloned().collect());
        }
        What::Returned { returned, .. } => return Some(me.gems.iter().filter(|one| **one == returned).cloned().collect()),
        _ => {}
    }
    Some(vec![])
}

// --- requests --------------------------------------------------------------------------------------------------------
pub fn refresh(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    fresh(world, me)
}

/// In the reply 2 is the burnt gems, 4 the new ones: the game shows the end of the ritual from them.
pub fn claim(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let wanted = ask.sub(41).text(1);
    let list = |gems: &[Gem], burning| gems.iter().map(|one| gem(one, burning)).collect::<Vec<_>>();
    let mut out = Msg::default();
    if let Some(fresh) = open_parcel(me, wanted) {
        out.set(4, Maybe((!fresh.is_empty()).then(|| list(&fresh, false))));
    } else if ritual::ready(me).is_some_and(|ready| ready.id == wanted) {
        if let Some((burnt, won)) = ritual::collect(me, guild::percent(world, &me.id, Bonus::Ritual)) {
            out = msg! { 2 => list(&burnt, true), 4 => list(&[won], false) };
        }
    }
    out.set(1, info(world, me));
    msg! { answer::CLAIM => out }
}
