//! "Top players": all accounts of the server by rating.

use super::{answer, user};
use crate::account::Account;
use crate::msg;
use crate::proto::Msg;
use crate::world::World;

const ROWS: usize = 100;

/// 1 rows, 2 own place, 3 total number of players.
pub fn show(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let me = &*me;
    let mut rows: Vec<&Account> = world.accounts.values().chain([me]).collect();
    rows.sort_by_key(|one| (-one.rating(), one.id != me.id));
    let place = 1 + rows.iter().position(|one| one.id == me.id).unwrap_or(0);
    msg! { answer::TOP => msg! { 1 => rows.iter().take(ROWS).map(|one| user::ranked(one)).collect::<Vec<_>>(), 2 => place, 3 => rows.len() } }
}
