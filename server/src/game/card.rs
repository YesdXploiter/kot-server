//! Player card and inspecting someone else's dungeon. Inspection changes nothing: neither gold nor lock picks.

use super::raid::{look, met_message};
use super::{answer, error, guild, hall, throne, user};
use crate::account::Account;
use crate::clock::{DAY, now};
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::{dungeon, league};
use crate::world::World;

// Words from the game's texts
const ONLINE: &str = "@ONLINE";
const AWAY: [(f64, &str); 4] = [(1.0, "@PROFILE_STATUS_LESS_THEN_A_DAY"), (7.0, "@PROFILE_STATUS_LESS_THEN_A_WEEK"), (30.0, "@PROFILE_STATUS_LESS_THEN_A_MONTH"), (f64::INFINITY, "@PROFILE_STATUS_BEEN_A_WHILE")];

fn place(world: &World, me: &Account, wanted: &str) -> Option<Msg> {
    match wanted {
        dungeon::RIVAL => return Some(dungeon::lesson_rival()),
        dungeon::THIEF => {
            let stone = me.thefts.iter().find(|theft| theft.thief.is_none() && !theft.returned);
            let (value, colour) = stone.map_or(dungeon::THIEF_GEM, |theft| (theft.value, theft.colour));
            return Some(dungeon::lesson_thief(value, colour, dungeon::LESSON_THIEF_CHANCE));
        }
        _ => {}
    }
    if let Some(met) = me.rival.as_ref().filter(|met| met.id == wanted) {
        return Some(met_message(world, me, met));
    }
    world.accounts.get(wanted).map(|one| met_message(world, me, &look(one)))
}

/// "Inspect dungeon" in the log and in the card.
pub fn inspect(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    place(world, me, ask.sub(65).text(1)).map_or_else(|| error("unknown player"), |place| msg! { answer::RIVAL => place })
}

/// While the reply does not carry the same id as the question, the window in the game loads forever.
pub fn show(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let wanted = ask.sub(93).text(1);
    let card = |name: &str, rating: i64, level: i64, throne: &str, costume: &str, number: i64, online: bool, seen: f64, returned: i64, gems: Vec<Msg>, hall: Option<&Account>| {
        let away = if online { ONLINE } else { AWAY.iter().find(|(days, _)| now() - seen < days * DAY).map_or("", |(_, text)| text) };
        msg! { answer::CARD => msg! {
            1 => msg! { 1 => wanted, 2 => name, 3 => rating, 4 => level }, 3 => throne, 4 => costume, 5 => &league::league(number).id,
            6 => online, 7 => away, 8 => Maybe(guild::banner_of(world, wanted)), 9 => returned, 10 => gems,
            12 => Maybe(hall.map(|one| hall::big(one).0)), 13 => Maybe(hall.map(|one| hall::big(one).1)), 14 => Maybe(hall.map(|one| hall::uniques(one.hall.uniques.clone()))),
        } }
    };
    let one = if wanted == me.id { Some(&*me) } else { world.accounts.get(wanted) };
    if let Some(one) = one {
        let online = wanted == me.id || world.online(one);
        let gems = one.gems.iter().map(|gem| user::gem(gem, false)).collect();
        return card(&one.name, one.rating(), one.level, throne::last(one).0, &one.costume, one.league_number(), online, one.seen, one.counts.get("returned").copied().unwrap_or(0), gems, Some(one));
    }
    let Some(place) = place(world, me, wanted) else { return error("unknown player") }; // the thief from the tutorial or the very first rival
    let gems: Vec<Msg> = place.msgs(13).cloned().collect();
    let rating = gems.iter().filter_map(|gem| gem.int(1)).sum();
    card(place.text(7), rating, place.int(10).unwrap_or(1), dungeon::THIEF_THRONE, dungeon::THIEF_COSTUME, me.league_number(), false, now(), 0, gems, None)
}
