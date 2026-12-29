//! Friends and letters.

use crate::account::{Account, What};
use crate::control::grouped;
use crate::game::friends::{self, Outcome};
use crate::game::theft;
use crate::rules::friends::MOST as FRIENDS_MOST;
use crate::rules;
use crate::server::Server;
use crate::world::World;
use super::*;

pub(super) const LETTER: [&str; 4] = ["title", "text", "gold", "orbs"];

pub(super) fn friend(world: &mut World, me: &mut Account, args: &Args) -> Answer {
    let other = find(world, args.text("who").ok_or("Friends with whom?")?)?;
    match friends::unite(world, me, &other) {
        Outcome::Done => Ok(format!("is now friends with {}", world.accounts[&other].name)),
        _ => Err(format!("There can't be more than {FRIENDS_MOST} friends")),
    }
}

pub(super) fn unfriend(world: &mut World, me: &mut Account, args: &Args) -> Answer {
    let other = find(world, args.text("who").ok_or("Which friendship should end?")?)?;
    friends::part(world, me, &other);
    Ok(format!("is no longer friends with {}", world.accounts[&other].name))
}

pub(super) fn give_back(_: &mut World, me: &mut Account, args: &Args) -> Answer {
    let id = args.text("theft").unwrap_or("");
    let theft = me.thefts.iter().find(|theft| theft.id == id && !theft.returned && theft.thief.is_some()).ok_or("This gem doesn't need to be returned")?;
    let value = theft.value;
    theft::give_back(me, id, theft::Saver::Host, 0);
    Ok(format!("gem {} is returned", grouped(value)))
}

pub(super) fn compose(args: &Args) -> Result<What, String> {
    let text = |name: &str, most: usize| args.text(name).unwrap_or("").chars().take(most).collect::<String>();
    let (gold, orbs) = (args.whole("gold", "Gold", 0, rules::GOLD_MOST)?, args.whole("orbs", "Orbs", 0, rules::ORBS_MOST)?);
    let (title, letter) = (text("title", 60), text("text", 600));
    if title.is_empty() && letter.is_empty() {
        return Err("Write a title or a text".into());
    }
    Ok(What::Letter { title, letter, gold: gold.unwrap_or(0), orbs: orbs.unwrap_or(0) })
}

pub fn post(me: &mut Account, letter: What) {
    me.count("letters", 1);
    me.parcel(format!("letter{}", me.counts["letters"]), letter);
}

/// The game shows the letter in a second or as soon as the player returns home.
pub(super) fn letter(_: &mut World, me: &mut Account, args: &Args) -> Answer {
    post(me, compose(args)?);
    Ok("letter sent".into())
}

pub(super) fn letters(server: &Server, args: &Args) -> Answer {
    let (letter, mut world) = (compose(args)?, server.world());
    let people = world.people_ids();
    people.iter().for_each(|id| post(world.edit(id).expect("there is an account"), letter.clone()));
    Ok(format!("Letter sent, recipients: {}", people.len()))
}
