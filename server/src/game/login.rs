//! Login, registration and what the client asks to remember.

use super::{answer, costumes, league, maze, ok, raid, theft, throne, user};
use crate::account::Account;
use crate::msg;
use crate::proto::Msg;
use crate::rules::{costumes::platform, dungeon};
use crate::world::World;

// Login replies other than zero
/// "X is attacking your dungeon right now, please wait."
pub const ATTACKED: i64 = 1;
/// No such player: the phone registers anew.
const UNKNOWN: i64 = 2;
/// "Your account has been suspended. For all questions contact: ...".
const BANNED: i64 = 3;
const CONTACT: &str = "server owner";
const NAME_MOST: usize = 24;

pub fn rename(me: &mut Account, name: &str) -> bool {
    let name: String = name.trim().chars().filter(|sign| !sign.is_control()).take(NAME_MOST).collect();
    let good = !name.is_empty();
    if good {
        me.name = name;
    }
    good
}

pub fn unknown() -> Msg {
    msg! { answer::LOGIN => msg! { 1 => UNKNOWN } }
}

pub fn banned(me: &Account) -> Msg {
    msg! { answer::LOGIN => msg! { 1 => BANNED, 6 => msg! { 1 => CONTACT, 2 => &me.code, 3 => "" } } }
}

/// First launch of the game on a new phone: the account appears by itself.
pub fn register(world: &mut World, ask: &Msg) -> Msg {
    let mut one = Account::person(world.next_id(1001), "");
    rename(&mut one, ask.sub(9).text(1));
    one.home = dungeon::first_home();
    let reply = msg! { answer::REGISTER => msg! { 1 => &one.id, 2 => &one.secret } };
    world.changed.insert(one.id.clone());
    world.tell(Some(&one.id), format!("New player {} \"{}\"", one.code, one.name));
    world.accounts.insert(one.id.clone(), one);
    reply
}

pub fn login(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    if !raid::knock(world, me) {
        let thief = me.siege.as_ref().map_or("", |siege| &siege.name);
        return msg! { answer::LOGIN => msg! { 1 => ATTACKED, 2 => thief } };
    }
    raid::abandon(world, me); // the game was restarted: the previous raid can no longer be continued
    (me.relogin, me.edited) = (false, false);
    maze::close(me); // The maze cannot be continued, but the reward that came up stays
    throne::keep(me);
    theft::rewind_lesson(me);
    me.language = ask.sub(15).text(3).into();
    costumes::arrive(me, platform(ask.sub(15).int(4).unwrap_or(0)));
    msg! { answer::LOGIN => msg! { 1 => 0 }, answer::USER => user::info(world, me) }
}

/// Deletes an account for good: it leaves the raid, the league, the guild and friends.
pub fn delete(world: &mut World, id: &str) -> Option<Account> {
    world.with(id, |world, me| {
        raid::leave(world, me);
        if me.league.is_some() {
            league::leave(world, me);
        }
    });
    world.remove(id)
}

pub fn save_tutorial(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let part = ask.sub(47).int(1).unwrap_or(0);
    if part > 0 && !me.learned(part) {
        me.tutorial.push(part);
    }
    ok()
}

pub fn save_preference(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let pair = ask.sub(69).sub(1);
    if !pair.text(1).is_empty() {
        me.preferences.insert(pair.text(1).into(), pair.text(2).into());
    }
    ok()
}
