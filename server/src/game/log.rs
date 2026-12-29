//! The defence log: who attacked, replay, revenge and retrieval.

use super::raid::{meet, met_message};
use super::answer;
use crate::account::{Account, Theft};
use crate::clock::now;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::{dungeon, raid, totem};
use crate::world::World;

// Which button an entry has
const REVENGE: i64 = 3;
const RETURN: i64 = 5;
const OFF: i64 = 2; // the trap is disabled and stands still
/// No more raids fit into the "Your dungeon was raided by:" window: it does not scroll, and the "Ok" button goes off the screen.
const SEEN_AT_ONCE: usize = 4;

fn stolen(theft: &Theft) -> Vec<Msg> {
    vec![dungeon::gem(0, theft.value, theft.colour, false)]
}

fn theft_of<'a>(me: &'a Account, id: &Option<String>) -> Option<&'a Theft> {
    me.thefts.iter().find(|theft| Some(&theft.id) == id.as_ref())
}

/// Raids since the last login. From this list the client itself opens the "Your dungeon was raided by:" window and adds the count to the badge
/// on the log button, so each raid is reported only once. Those where a gem was stolen go first. 1 name, 2 gold, 5 gem, 11 level, 12 stars,
/// 15 throne, 16 costume; the client requires the rest but does not show it.
pub fn new_raids(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let mut raids: Vec<_> = me.log.iter().rev().filter(|entry| entry.n > me.told).collect();
    raids.sort_by_key(|entry| entry.theft.is_none());
    let rows: Vec<Msg> = raids.into_iter().take(SEEN_AT_ONCE).map(|entry| msg! {
        1 => &entry.name, 2 => entry.gold, 3 => 0, 5 => theft_of(me, &entry.theft).map(stolen).unwrap_or_default(), 6 => 0, 9 => 0, 10 => false,
        11 => entry.level, 12 => entry.stars, 15 => &entry.throne, 16 => &entry.costume,
    }).collect();
    me.told = me.log.last().map_or(0, |entry| entry.n).max(me.told);
    msg! { answer::NEW_RAIDS => msg! { 1 => me.told, 2 => rows } }
}

/// 1 number, 2 thief's name, 3 gold, 4 stars, 6 gem, 7 and 14 deaths and lock picks, 8 seconds ago, 9 the button can be pressed, 11 has a
/// replay, 12 level, 18 which button, 19 what to retrieve, 20 the chance the gem was stolen with, 21 throne, 22 and 23 the thief is online or
/// shielded (instead of "Revenge"), 25 id, 26 costume. Once revenge is taken or retrieval is over, the button disappears.
pub fn show(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let mut rows: Vec<Msg> = me.log.iter().rev().map(|entry| {
        let (thief, theft) = (world.accounts.get(&entry.thief), theft_of(me, &entry.theft));
        let button = match theft {
            Some(theft) => (!theft.tried && !theft.returned).then_some(RETURN), // the gem could also have been retrieved by a friend or a spell
            None => (thief.is_some() && !entry.avenged).then_some(REVENGE),
        };
        let mut row = msg! {
            1 => entry.n, 2 => &entry.name, 3 => entry.gold, 4 => entry.stars, 7 => entry.deaths, 8 => (now() - entry.at) as i64,
            9 => button.is_some(), 11 => true, 12 => entry.level, 13 => 0, 14 => entry.picks, 16 => 0, 18 => Maybe(button),
            21 => &entry.throne, 25 => &entry.thief, 26 => &entry.costume,
        };
        if let Some(theft) = theft {
            row = row.with(6, stolen(theft)).with(19, &theft.id);
            row.set(20, Maybe(entry.chance));
        } else if let Some(why) = thief.filter(|_| !entry.avenged).and_then(|thief| world.refusal(thief, me)) {
            row.set(22, Maybe((why == raid::ONLINE).then_some(true)));
            row.set(23, Maybe((why == raid::UNDER_SHIELD).then_some(true)));
        }
        row
    }).collect();
    let lesson: Vec<&Theft> = me.thefts.iter().filter(|theft| theft.thief.is_none()).collect();
    rows.extend(lesson.into_iter().enumerate().rev().map(|(n, theft)| msg! {
        1 => n + 1, 2 => dungeon::THIEF_NAME, 3 => 0, 4 => 3, 6 => stolen(theft), 7 => 0, 8 => (now() - theft.at) as i64, 9 => !theft.returned,
        11 => false, 12 => 1, 13 => 0, 14 => 0, 16 => 0, 18 => Maybe((!theft.returned).then_some(RETURN)), 19 => &theft.id, 21 => dungeon::THIEF_THRONE, 25 => dungeon::THIEF,
        26 => dungeon::THIEF_COSTUME,
    }));
    msg! { answer::LOG => msg! { 1 => rows } }
}

/// The client shows all attempts at once. 1 the dungeon as it was, 2 attempt recordings {3 with a team of thieves}, 4 potions, 5 deaths,
/// 6 disabled traps (number and `OFF`), 7 dungeon number, 8 the thief's throne, 9 trap levels, 10 the thief's costume.
pub fn replay(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let wanted = ask.sub(26).int(1);
    let Some(entry) = me.log.iter().find(|entry| Some(entry.n) == wanted) else { return msg! { answer::REPLAY => Msg::default() } };
    let gang = entry.potions.iter().any(|potion| potion == totem::GANG_POTION);
    msg! { answer::REPLAY => msg! {
        1 => dungeon::unpack(&entry.dungeon), 2 => entry.ways.iter().map(|way| msg! { 1 => way.clone(), 3 => gang }).collect::<Vec<_>>(),
        4 => entry.potions.clone(), 5 => entry.deaths, 6 => entry.off.iter().map(|number| msg! { 1 => *number, 2 => OFF }).collect::<Vec<_>>(),
        7 => entry.index, 8 => &entry.throne,
        9 => entry.levels.iter().map(|(kind, level)| msg! { 1 => *kind, 2 => *level }).collect::<Vec<_>>(), 10 => &entry.costume,
    } }
}

/// "Revenge" is a real raid on the offender, so they must not be online or shielded.
pub fn revenge(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let wanted = ask.sub(27).int(1);
    let place = me.log.iter().position(|entry| Some(entry.n) == wanted);
    let thief = place.map_or(String::new(), |place| me.log[place].thief.clone());
    if let Some(why) = world.accounts.get(&thief).map_or(Some(raid::ONLINE), |one| world.refusal(one, me)) {
        return msg! { answer::ATTACK => msg! { 1 => false, 2 => why, 6 => 0 } };
    }
    meet(world, me, &thief, 0);
    me.rival.iter_mut().for_each(|met| met.revenge = true);
    if let Some(place) = place {
        me.log[place].avenged = true;
    }
    msg! { answer::RIVAL => me.rival.as_ref().map(|met| met_message(world, me, met)).unwrap_or_default() }
}
