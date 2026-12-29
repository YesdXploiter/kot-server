//! Level, contributions and Honor.

use crate::account::Account;
use crate::clock::now;
use crate::game::{answer, error, hall, user};
use crate::guild::{Cost, Guild, Said};
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::guild::{self as spec, Goods};
use crate::rules::totem::REWARD_POTIONS;
use crate::world::World;
use super::*;

pub fn receive(me: &mut Account, goods: Goods) {
    match goods {
        Goods::Thing(Cost::Gold(gold)) => me.add_gold(gold),
        Goods::Thing(Cost::Orbs(orbs)) => me.orbs += orbs,
        Goods::Thing(Cost::Tears(tears)) => me.tears += tears,
        Goods::Thing(Cost::Emeralds(emeralds)) => me.emeralds += emeralds,
        Goods::Thing(Cost::Artifact(kind, count)) => *me.artifacts.entry(kind).or_default() += count,
        Goods::Potion(kind, count) => *me.potions.entry(REWARD_POTIONS[kind].into()).or_default() += count,
        Goods::Sphere(id) => hall::deliver(me, id),
    }
}

pub fn add_xp(guild: &mut Guild, xp: i64) {
    guild.xp += xp;
    while guild.level < spec::LEVEL_MOST && guild.xp >= spec::xp_needed(guild.level) {
        guild.xp -= spec::xp_needed(guild.level);
        guild.level += 1;
        say(guild, Said::LevelUp, None, guild.level.to_string(), None);
    }
    guild.xp = guild.xp.min(spec::xp_needed(guild.level)); // only happens at the last level
}

/// High levels have to be maintained: XP drains every second, and when it runs out, the guild drops a level.
pub fn drain(world: &mut World) {
    for guild in world.guilds.values_mut() {
        let mut since = guild.drained.take().unwrap_or(now());
        while spec::drain(guild.level) > 0 {
            let (each, seconds) = (spec::drain(guild.level), (now() - since) as i64);
            if guild.xp >= seconds * each {
                guild.xp -= seconds * each;
                guild.drained = Some(since + seconds as f64);
                break;
            }
            since += (guild.xp / each + 1) as f64;
            guild.level -= 1;
            guild.xp = spec::xp_needed(guild.level) - 1;
            say(guild, Said::LevelDown, None, guild.level.to_string(), None);
        }
    }
}

pub(super) fn cards<'a>(world: &'a World, id: &str) -> &'a [Option<Cost>] {
    world.guild_of(id).and_then(|(_, guild)| guild.member(id)).map_or(&[], |member| &member.cards)
}

/// What the card of this rarity (counting from one) asks for, if there is one.
pub fn wanted(world: &World, id: &str, rarity: usize) -> Option<Cost> {
    *cards(world, id).get(rarity.checked_sub(1)?)?
}

/// The bin on a card: for gold the guild will ask for another, and a rare one it gives up.
pub fn discard(world: &mut World, me: &Account, rarity: usize) {
    let member = world.my_guild(&me.id).and_then(|guild| guild.member_mut(&me.id));
    let Some(card) = member.and_then(|member| member.cards.get_mut(rarity.wrapping_sub(1))) else { return };
    let before = card.take();
    while rarity == 1 && (card.is_none() || *card == before) {
        *card = Some(spec::card(rarity));
    }
}

/// Whether the guild needs XP.
pub fn takes(guild: &Guild) -> bool {
    guild.level < spec::LEVEL_MOST || guild.xp < spec::xp_needed(guild.level)
}

/// Gives the guild what the card of this rarity asks for. After any contribution the guild may ask for something rare.
pub fn donate(world: &mut World, me: &mut Account, rarity: usize) -> bool {
    let Some(guild) = world.my_guild(&me.id).filter(|guild| takes(guild)) else { return false };
    let member = guild.member_mut(&me.id).expect("there is a member");
    let Some(cost) = rarity.checked_sub(1).and_then(|n| *member.cards.get(n)?) else { return false };
    if !me.pay(cost) {
        return false;
    }
    member.cards[rarity - 1] = (rarity == 1).then(|| spec::card(rarity));
    for (n, card) in member.cards.iter_mut().enumerate().skip(1).filter(|(_, card)| card.is_none()) {
        *card = spec::wants(n + 1, rarity).then(|| spec::card(n + 1));
    }
    member.given += spec::worth(cost);
    add_xp(guild, spec::worth(cost));
    me.count("donations", 1);
    me.count("guild xp", spec::worth(cost));
    true
}

/// A purchase in the Arsenal. The client credits the item itself, a parcel is needed only for an artifact: its gems are in it.
pub fn purchase(world: &World, me: &mut Account, id: &str) -> bool {
    let level = world.guild_of(&me.id).map_or(0, |(_, guild)| guild.level);
    me.rests.retain(|_, until| *until > now());
    let Some(lot) = spec::arsenal().into_iter().find(|lot| lot.id == id && lot.level <= level && lot.glory <= me.glory && !me.rests.contains_key(id)) else { return false };
    me.glory -= lot.glory;
    me.count("glory spent", lot.glory);
    receive(me, lot.goods);
    if lot.rest > 0.0 {
        me.rests.insert(lot.id, now() + lot.rest);
    }
    true
}

fn price(cost: Cost) -> Msg {
    match cost {
        Cost::Gold(gold) => msg! { 1 => 1, 2 => gold, 3 => 1 },
        Cost::Orbs(orbs) => msg! { 1 => 1, 2 => orbs, 3 => 2 },
        Cost::Tears(tears) => msg! { 1 => 1, 2 => tears, 3 => 3 },
        Cost::Emeralds(emeralds) => msg! { 1 => 1, 2 => emeralds, 3 => 4 },
        Cost::Artifact(kind, count) => msg! { 1 => 2, 2 => count, 4 => kind },
    }
}

fn reward(goods: Goods) -> Msg {
    match goods {
        Goods::Thing(thing) => msg! { 2 => thing.resources() },
        Goods::Potion(kind, count) => msg! { 5 => vec![msg! { 1 => REWARD_POTIONS[kind], 2 => count }] },
        Goods::Sphere(_) => Msg::default(),
    }
}

fn cards_of(world: &World, me: &Account) -> Msg {
    let cards = cards(world, &me.id).iter().enumerate().filter_map(|(n, card)| Some((n, card.as_ref()?)));
    msg! { 1 => cards.map(|(n, card)| msg! { 1 => msg! { 1 => price(*card), 2 => spec::worth(*card) }, 2 => n + 1 }).collect::<Vec<_>>() }
}

pub fn show_cards(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    msg! { answer::GUILD_CARDS => msg! { 1 => cards_of(world, me) } }
}

pub fn replace_card(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    discard(world, me, ask.sub(108).int(1).unwrap_or(0) as usize);
    show_cards(world, me, ask)
}

/// 1 player, 2 guild level, 3 its XP, 4 new cards.
pub fn give(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    donate(world, me, ask.sub(108).int(1).unwrap_or(0) as usize);
    let (level, xp) = world.guild_of(&me.id).map_or((0, 0), |(_, guild)| (guild.level, guild.xp));
    msg! { answer::GUILD_GIVEN => msg! { 1 => user::info(world, me), 2 => level, 3 => xp, 4 => cards_of(world, me) } }
}

const LEVEL_LOCK: i64 = 3; // there is also 2: the required rank

// What is in an item
const REWARD: i64 = 1;
const SPHERE: i64 = 2;

pub fn arsenal(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let level = world.guild_of(&me.id).map_or(0, |(_, guild)| guild.level);
    let lots = spec::arsenal().into_iter().enumerate().map(|(n, lot)| {
        let group = match lot.goods {
            Goods::Thing(Cost::Artifact(..)) => "artifacts",
            Goods::Thing(_) => "resources",
            Goods::Potion(..) => "boosts",
            Goods::Sphere(_) => "unique_items",
        };
        let goods = match lot.goods {
            Goods::Sphere(id) => msg! { 1 => SPHERE, 2 => Msg::default(), 3 => id },
            goods => msg! { 1 => REWARD, 2 => reward(goods) },
        };
        let wait = me.rests.get(&lot.id).map_or(0.0, |until| until - now()).max(0.0);
        msg! { 1 => &lot.id, 2 => lot.title, 3 => lot.text, 4 => goods, 5 => lot.glory,
               6 => vec![msg! { 1 => LEVEL_LOCK, 2 => level >= lot.level, 4 => msg! { 1 => lot.level } }], 7 => n, 8 => group,
               9 => Maybe((lot.rest > 0.0).then_some(i64::from(wait == 0.0))), 10 => Maybe((wait > 0.0).then_some((wait * 1000.0) as i64)) }
    });
    msg! { answer::ARSENAL => msg! { 1 => lots.collect::<Vec<_>>() } }
}

pub fn buy(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let before = me.parcels.len();
    if !purchase(world, me, ask.sub(104).text(1)) {
        return error("not for sale");
    }
    msg! { answer::PARCELS => msg! { 1 => me.parcels[before..].iter().map(user::parcel).collect::<Vec<_>>() } }
}

/// Arena chests: the client opens them on tap, but the reward for all of them is already credited.
pub fn chests(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let rewards: Vec<Msg> = user::open_chests(me).into_iter().map(reward).collect();
    msg! { answer::ARENA_CHESTS => msg! { 1 => user::info(world, me), 2 => rewards } }
}
