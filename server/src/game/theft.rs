//! Stolen gems: the tutorial theft and the trip to retrieve a gem, one's own or a friend's.
//!
//! Retrieval is not a real raid: the thief loses nothing, though as much gold is given from the chest. There is one attempt, as in the
//! original; in the tutorial, as many as needed. When the owner fails, their friends try: once each and one at a time.

use super::raid::{Report, look, lost, met_message, sack};
use super::{answer, error, friends, gems, guild, home, ritual, rush, skins, spells, throne, user};
use crate::account::{Account, Gem, Id, Loot, Ritual, Stone, Target, Theft, What};
use crate::clock::now;
use crate::luck;
use crate::guild::Banner;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::{dungeon, guild::Bonus, raid, skins::Perk, spells::Effect};
use crate::world::World;

const LESSON_THEFT: &str = "theft1";

/// Who retrieved the gem.
pub enum Saver<'a> {
    Friend(&'a Account, Option<Banner>),
    Host,
    Spell,
}

/// What the client calls a theft from a friend. Own ones it knows simply by number.
pub fn name_of(owner: &Account, theft: &Theft) -> String {
    format!("{}/{}", owner.id, theft.id)
}
/// Whose theft it is (`None`: own) and its number.
fn parts(name: &str) -> (Option<&str>, &str) {
    name.split_once('/').map_or((None, name), |(owner, id)| (Some(owner), id))
}

fn known<'a>(world: &'a World, me: &'a Account, name: &str) -> Option<(&'a Account, &'a Theft)> {
    let (owner, id) = parts(name);
    let owner = owner.map_or(Some(me), |owner| world.accounts.get(owner))?;
    owner.thefts.iter().find(|theft| theft.id == id).map(|theft| (owner, theft))
}
fn edit<'a>(world: &'a mut World, me: &'a mut Account, name: &str) -> Option<&'a mut Theft> {
    let (owner, id) = parts(name);
    let owner = if let Some(owner) = owner { world.edit(owner)? } else { me };
    owner.thefts.iter_mut().find(|theft| theft.id == id)
}

/// A gem that can still be retrieved.
pub fn find<'a>(world: &'a World, me: &'a Account, name: &str) -> Option<&'a Theft> {
    let (owner, theft) = known(world, me, name).filter(|(_, theft)| !theft.returned)?;
    let allowed = if owner.id == me.id { !theft.tried } else { can_help(world, me, owner, theft) };
    allowed.then_some(theft)
}

pub fn can_help(world: &World, me: &Account, owner: &Account, theft: &Theft) -> bool {
    let name = name_of(owner, theft);
    let taken = |one: &&Account| super::raid::is_busy(one) && matches!(&one.raid, Some(raid) if raid.target == Target::Theft(name.clone()));
    theft.is_public() && !theft.returned && !theft.helpers.contains(&me.id) && !owner.is_closed()
        && (friends::bond(me, owner) == Some(friends::Bond::Friend) || world.are_mates(&me.id, &owner.id)) && world.people().find(taken).is_none()
}

/// All gems they can try to retrieve for friends and guildmates: whose and which theft.
pub fn to_help<'a>(world: &'a World, me: &Account) -> Vec<(&'a Account, &'a Theft)> {
    world.accounts.values().flat_map(|owner| owner.thefts.iter().map(move |theft| (owner, theft))).filter(|(owner, theft)| can_help(world, me, owner, theft)).collect()
}

/// The gem is with the owner again, and when the owner logs in, the client will show it. `bonus` is percent from the guild of whoever
/// retrieved it.
pub fn give_back(owner: &mut Account, id: &str, saver: Saver, bonus: i64) -> Option<Gem> {
    let (friend, by, of) = match saver {
        Saver::Friend(one, of) => (Some(one.id.clone()), one.name.as_str(), of),
        Saver::Host => (None, "Server owner", None),
        Saver::Spell => (None, "Spell \"@SPELL_NAME_AUTO_RETRIEVE_ITEM\"", None),
    };
    let theft = owner.thefts.iter_mut().find(|theft| theft.id == id)?;
    (theft.returned, theft.saver) = (true, friend);
    let (value, colour) = (guild::raise(theft.value, bonus), theft.colour);
    let gem = gems::store(owner, value, colour);
    owner.parcel(format!("returned-{id}"), What::Returned { returned: gem.clone(), by: by.into(), of });
    Some(gem)
}

/// The route through the thief's home for the ghost.
pub fn way(world: &World, me: &Account, name: &str) -> Option<Vec<i64>> {
    let thief: &Id = known(world, me, name)?.1.thief.as_ref()?;
    world.accounts.get(thief).map(|thief| home::current(thief).1)
}

/// If the game is quit in the middle of the theft lesson, it starts the lesson over, and crashes without a gem in the totem. So on login
/// everything goes back to the start: the gem is in the totem, the ritual is running and will not end in the middle of the lesson.
pub fn rewind_lesson(me: &mut Account) {
    if !me.learned(raid::LESSON) || me.learned(raid::THEFT_LESSON) || me.ritual.is_none() {
        return;
    }
    let left = ritual::left(me).unwrap_or(0.0);
    if me.thefts.is_empty() && left >= 600.0 {
        return;
    }
    for theft in std::mem::take(&mut me.thefts) {
        if let Some(place) = me.gems.iter().position(|gem| (gem.value, gem.colour) == (theft.value, theft.colour)).filter(|_| theft.returned) {
            me.gems.remove(place); // retrieved, but the ritual was not continued
        }
        me.gems.push(Gem { slot: me.cell_count(), value: theft.value, colour: theft.colour });
    }
    me.ritual = me.ritual.take().map(|ritual| Ritual { started: Some(now() - ritual.length + left.max(600.0).min(ritual.length)), paused: 0.0, held: vec![], ..ritual });
    me.raid = None;
}

/// The dungeon where the stolen gem lies. The totem there is always one-eyed, as in the first dungeon.
/// `friend`: stolen not from `me` but from a friend.
fn place(world: &World, me: &Account, theft: &Theft, friend: bool) -> Msg {
    let Some(thief) = &theft.thief else { return dungeon::lesson_thief(theft.value, theft.colour, dungeon::LESSON_THIEF_CHANCE) };
    let chance = raid::STEAL_CHANCE + (throne::step(me).gem + if friend { 0 } else { skins::perk(me, Perk::Return) }) as f64 / 100.0;
    let Some(thief) = world.accounts.get(thief) else { // quit the game
        let mut place = dungeon::lesson_thief(theft.value, theft.colour, chance);
        place.set(2, raid::CHEST_BONUS.0);
        return place;
    };
    let mut met = look(thief);
    (met.sockets, met.index) = (1, 0);
    met.gems = vec![Stone { socket: 0, value: theft.value, colour: theft.colour }];
    met_message(world, me, &met).with(17, chance)
}

// --- requests --------------------------------------------------------------------------------------------------------
/// The tutorial asks to stage a theft: the gem leaves the totem, the ritual is paused. A player has only one such theft.
pub fn lesson(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let burning = me.socket_gems().next().cloned().filter(|_| ritual::runs(me) && me.thefts.is_empty());
    if let Some(gem) = burning {
        me.gems.retain(|one| *one != gem);
        ritual::pause(me);
        me.thefts.push(Theft { id: LESSON_THEFT.into(), value: gem.value, colour: gem.colour, at: now(), ..Theft::default() });
    }
    user::fresh(world, me)
}

pub fn open(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let name = ask.sub(72).text(1);
    let Some(theft) = find(world, me, name) else { return error("nothing to return") };
    let place = place(world, me, theft, parts(name).0.is_some());
    let theft = edit(world, me, name).expect("there is a theft");
    theft.crystals = place.sub(5).msgs(1).filter(|thing| thing.int(1) == Some(dungeon::CRYSTAL)).filter_map(|thing| thing.int(4)).collect();
    theft.chance = if let Some(crate::proto::Value::Real(chance)) = place.get(17) { *chance } else { 0.0 };
    theft.gold = place.int(2).unwrap_or(0);
    msg! { answer::RIVAL => place }
}

/// The trip result. In the tutorial the gem comes up at once, then the wheel spins as in a raid, and a respin costs the same.
pub fn result(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let name = if let Some(Target::Theft(name)) = me.raid.as_ref().map(|raid| &raid.target) { name.clone() } else { return lost(world, me, None) };
    let mut raid = me.raid.take().expect("a heist is on");
    let Some((_, theft)) = known(world, me, &name).filter(|(_, theft)| !theft.returned) else { return lost(world, me, None) };
    let (theft, real, (friend, id)) = (theft.clone(), theft.thief.is_some(), parts(&name));
    if raid.loot.is_none() {
        let (helper, theft) = (me.id.clone(), edit(world, me, &name).expect("there is a theft"));
        if friend.is_some() { theft.helpers.push(helper) } else { theft.tried = real }
    }
    let mut report = Report::read(ask.sub(73));
    report.crystals.extend(ask.sub(73).ints(10));
    if !report.won {
        return lost(world, me, way(world, me, &name));
    }
    let loot = raid.loot.clone().unwrap_or_else(|| {
        let (stars, throne) = (raid::stars(report.health, throne::health(me)), throne::step(me));
        let extra = match (real, friend) {
            (false, _) => 0,
            (true, Some(_)) => spells::percent(me, Effect::Help),
            (true, None) => spells::percent(me, Effect::Retrieve),
        };
        let loot = Loot {
            stars, gold: raid::haul(theft.gold, stars, &raid.potions, throne.gold), aim: 0, xp: theft.crystals.iter().filter(|crystal| report.crystals.contains(crystal)).count() as i64,
            lock_picks: 0, // the lock opens by itself on this trip
            chance: raid::steal_chance(theft.chance, stars, extra),
        };
        me.add_gold(loot.gold);
        user::add_experience(me, loot.xp, loot.lock_picks);
        loot
    });
    let price = if real && raid.spins > 0 { rush::spin_price(me, raid.spins - 1) } else { 0 };
    let bonus = guild::percent(world, &me.id, Bonus::Returned);
    let of = world.banner_of(&me.id);
    let mut gem = None;
    if me.pay_orbs(price) {
        raid.spins += 1;
        if !real || luck::chance(loot.chance) {
            me.count("returned", 1);
            gem = if let Some(friend) = friend {
                me.count("saved", 1);
                let owner = world.edit(friend).expect("there is a friend");
                let gem = give_back(owner, id, Saver::Friend(me, of), bonus);
                let text = format!("{} retrieved a gem for {}", me.name, owner.name);
                world.tell(Some(friend), text);
                gem
            } else {
                edit(world, me, &name).expect("there is a theft").returned = true;
                Some(gems::store(me, guild::raise(theft.value, bonus), theft.colour))
            };
        }
    }
    let mut bag = sack(loot.gold, loot.xp);
    bag.set(4, Maybe(gem.as_ref().map(|gem| vec![user::gem(gem, false)])));
    // Without 3 and 6 there will be no wheel and the client gets stuck
    let mut out = msg! { 1 => user::after_raid(world, me), 2 => msg! { 1 => "return", 3 => vec![bag] },
        3 => vec![dungeon::gem(0, theft.value, theft.colour, false)], 6 => 0, 10 => loot.lock_picks, 18 => loot.chance };
    if gem.is_none() {
        out.set(5, rush::spin_price(me, raid.spins - 1));
    }
    raid.loot = Some(loot);
    me.raid = Some(raid).filter(|_| gem.is_none());
    msg! { answer::RAID_RESULT => out }
}
