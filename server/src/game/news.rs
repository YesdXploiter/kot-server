//! The envelope button: news from the server owner and of short events, the same for everyone. Letters do not get here, they come as parcels.

use super::{answer, rush};
use crate::account::Account;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::world::{News, World};

/// The button under a news item opens an address.
const LINK: i64 = 1;
/// The client downloads the picture by its address.
const PICTURE: i64 = 1;

/// News from the owner and of the short event, oldest first.
fn all(world: &World) -> Vec<News> {
    let mut all: Vec<News> = world.news.iter().cloned().chain(rush::news(world)).collect();
    all.sort_by_key(|one| one.id);
    all
}

/// 1 unread (the number on the envelope), 2 read. When there is no news at all, the client hides the button too, so there is always one item.
pub fn count(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let all = all(world);
    let fresh = all.iter().filter(|one| one.id > me.news).count();
    msg! { answer::NEWS_COUNT => msg! { 1 => fresh, 2 => (all.len() - fresh).max(1) } }
}

/// All news, newest on top. 1 number, 2 picture, 3 title, 4 text, 5 button, 6 link for "Share".
pub fn list(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let pictures = world.pictures(&me.id, "news");
    let all = all(world);
    me.news = all.last().map_or(me.news, |one| one.id);
    let rows = all.iter().rev().map(|one| msg! {
        1 => one.id,
        2 => Maybe(one.picture.as_ref().map(|picture| msg! { 1 => format!("{pictures}{}", picture.file), 2 => PICTURE, 3 => picture.width, 4 => picture.height })),
        3 => &one.title, 4 => &one.text,
        5 => Maybe(one.button.as_ref().map(|button| msg! { 1 => LINK, 2 => &button.title, 4 => &button.link })),
        6 => "" });
    msg! { answer::NEWS => msg! { 1 => rows.collect::<Vec<_>>() } }
}
