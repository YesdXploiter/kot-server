//! Friends: requests by "Player ID", tokens and the help log.
//!
//! An account keeps only those it asks to be friends itself. Friendship is when both ask each other, a request is when only one does.

use super::{answer, theft, user};
use crate::account::{Account, Friend, Id, Theft, What};
use crate::clock::{HOUR, now};
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::{dungeon, friends as spec};
use crate::world::World;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bond {
    Friend = 1,
    /// I asked, no answer yet.
    Asked = 2,
    /// They are asking me.
    Asks = 3,
}

// What the client asks for and how it ended
const INVITE_BY_ID: i64 = 2;
const INVITE: i64 = 3;
const ACCEPT: i64 = 4;
const PART: i64 = 5;
const EXCHANGE: i64 = 6;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outcome {
    Done = 1,
    Failed = 2,
    Full = 3,
}

pub fn bond(me: &Account, other: &Account) -> Option<Bond> {
    match (me.friends.contains_key(&other.id), other.friends.contains_key(&me.id)) {
        (true, true) => Some(Bond::Friend),
        (true, false) => Some(Bond::Asked),
        (false, true) => Some(Bond::Asks),
        (false, false) => None,
    }
}

/// Everyone with a friendship or a request: first those waiting for an answer, then by rating.
pub fn bonds<'a>(world: &'a World, me: &'a Account) -> Vec<(&'a Account, Bond)> {
    let mut rows: Vec<_> = world.accounts.values().filter_map(|one| Some((one, bond(me, one)?))).collect();
    rows.sort_by_key(|(one, bond)| (*bond != Bond::Asks, -one.rating()));
    rows
}

/// Those with exactly this kind of bond.
pub fn ids(world: &World, me: &Account, wanted: Bond) -> Vec<Id> {
    bonds(world, me).into_iter().filter(|(_, bond)| *bond == wanted).map(|(one, _)| one.id.clone()).collect()
}

/// Sends a friend request. If they are already asking me, the friendship has started.
pub fn invite(world: &mut World, me: &mut Account, id: &str) -> Outcome {
    let Some(other) = world.accounts.get(id) else { return Outcome::Failed };
    if me.friends.contains_key(id) {
        return Outcome::Done;
    }
    if me.friends.len() >= spec::MOST {
        return Outcome::Full;
    }
    me.friends.insert(id.into(), Friend::default());
    let (name, person) = (other.name.clone(), !(me.is_bot() && other.is_bot()));
    if person {
        let mutual = other.friends.contains_key(&me.id);
        world.tell(Some(&me.id), if mutual { format!("{} and {name} are now friends", me.name) } else { format!("{} sends a friend request: {name}", me.name) });
    }
    Outcome::Done
}

/// Friendship at once, without requests: this is what the server owner does.
pub fn unite(world: &mut World, me: &mut Account, id: &str) -> Outcome {
    let full = |one: &Account, other: &str| one.friends.len() >= spec::MOST && !one.friends.contains_key(other);
    let Some(other) = world.accounts.get(id) else { return Outcome::Failed };
    if full(me, id) || full(other, &me.id) {
        return Outcome::Full;
    }
    me.friends.entry(id.into()).or_default();
    world.edit(id).expect("there is a friend").friends.entry(me.id.clone()).or_default();
    Outcome::Done
}

/// Declines a request, withdraws one's own or ends a friendship.
pub fn part(world: &mut World, me: &mut Account, id: &str) {
    me.friends.remove(id);
    if world.accounts.get(id).is_some_and(|other| other.friends.contains_key(&me.id)) {
        world.edit(id).expect("there is a friend").friends.remove(&me.id);
    }
}

/// Whether a token can be sent to this friend or taken from them now.
fn has_token(me: &Account, id: &str) -> bool {
    me.friends.get(id).is_some_and(|friend| friend.token || now() - friend.sent >= spec::EVERY)
}

/// "Send & Receive": a token to every friend and all tokens from them.
pub fn exchange(world: &mut World, me: &mut Account) {
    for id in ids(world, me, Bond::Friend) {
        let mine = me.friends.get_mut(&id).expect("there is a friend");
        me.tokens += i64::from(std::mem::take(&mut mine.token));
        if now() - mine.sent >= spec::EVERY {
            mine.sent = now();
            let theirs = world.edit(&id).expect("there is a friend").friends.get_mut(&me.id).expect("the friendship is mutual");
            theirs.token = true;
        }
    }
    while me.tokens >= spec::TOKENS {
        me.tokens -= spec::TOKENS;
        me.count("gifts", 1);
        me.parcel(format!("gift{}", me.counts["gifts"]), What::Gift { gift: spec::gift_gold(me.level), orbs: spec::GIFT_ORBS });
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 what to do, 2 or 4 with whom: number or "Player ID". The reply always has the whole list.
pub fn request(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(154);
    let named = if order.text(4).is_empty() { order.text(2) } else { order.text(4) }.trim();
    let id = &*world.by_code(named).map_or_else(|| named.to_owned(), |one| one.id.clone());
    let outcome = match order.int(1).unwrap_or(0) {
        INVITE_BY_ID | INVITE | ACCEPT => invite(world, me, id),
        PART => {
            part(world, me, id);
            Outcome::Done
        }
        EXCHANGE => {
            exchange(world, me);
            Outcome::Done
        }
        _ => Outcome::Done,
    };
    msg! { answer::FRIENDS => list(world, me).with(2, outcome as i64) }
}

/// 1 friends and requests {1 who, 3 has a token, 5 hours since last in the game, 6 kind}, 3 how many are allowed, 4 tokens, 5 gifts.
fn list(world: &World, me: &Account) -> Msg {
    let rows = bonds(world, me).into_iter().map(|(one, bond)| msg! {
        1 => user::ranked(one), 3 => bond == Bond::Friend && has_token(me, &one.id),
        5 => if world.online(one) { 0 } else { ((now() - one.seen) / HOUR) as i64 }, 6 => bond as i64,
    }).collect::<Vec<_>>();
    let gifts: Vec<Msg> = me.parcels.iter().filter(|note| matches!(note.what, What::Gift { .. })).map(user::parcel).collect();
    msg! { 1 => rows, 3 => spec::MOST, 4 => msg! { 2 => me.tokens, 3 => spec::TOKENS, 4 => false }, 5 => gifts }
}

/// Search by "Player ID". For an empty name the client shows "Player not found".
pub fn search(world: &mut World, _: &mut Account, ask: &Msg) -> Msg {
    let wanted = ask.sub(104).text(1).trim();
    let found = world.by_code(wanted).map_or_else(|| msg! { 1 => wanted, 2 => "", 3 => 0, 4 => 0 }, user::short);
    msg! { answer::PLAYER => found }
}

/// The help log: gems that could not be retrieved by their owners (one's own, friends' and guildmates'). 1 what to retrieve, 2 whose gem,
/// 5 seconds ago, 6 who retrieved it, 7 who failed, 8 the "Retrieve" button. Next to the helper's name the client draws their guild badge,
/// and without field 3 a face.
pub fn help(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let me = &*me;
    let who = |id: &Id| world.accounts.get(id).or((*id == me.id).then_some(me))
        .map(|one| msg! { 2 => &one.name, 3 => Maybe(world.guild_of(id).map(|(_, guild)| guild.badge)) });
    let row = |owner: &Account, theft: &Theft| {
        let name = if owner.id == me.id { theft.id.clone() } else { theft::name_of(owner, theft) };
        msg! {
            1 => &name, 2 => user::short(owner), 4 => dungeon::gem(0, theft.value, theft.colour, false), 5 => (now() - theft.at) as i64,
            6 => Maybe(theft.saver.as_ref().and_then(who)), 7 => theft.helpers.iter().filter(|id| theft.saver.as_ref() != Some(*id)).filter_map(who).collect::<Vec<_>>(),
            8 => owner.id != me.id && theft::find(world, me, &name).is_some(),
        }
    };
    let friends = world.accounts.values().filter(|one| bond(me, one) == Some(Bond::Friend) || world.are_mates(&me.id, &one.id));
    let mut thefts: Vec<(&Account, &Theft)> = friends.chain([me]).flat_map(|one| one.thefts.iter().map(move |theft| (one, theft)))
        .filter(|(_, theft)| theft.is_public()).collect();
    thefts.sort_by(|a, b| b.1.at.total_cmp(&a.1.at));
    msg! { answer::HELP => msg! { 1 => thefts.into_iter().map(|(owner, theft)| row(owner, theft)).collect::<Vec<_>>() } }
}
