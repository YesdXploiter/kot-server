//! News and promo codes.

use crate::clock::now;
use crate::game::promo;
use crate::luck;
use crate::net::http;
use crate::rules::{self, bazaar::Ware, totem};
use crate::server::Server;
use crate::world::{Button, News, Picture, Promo};
use super::*;

const CODE: std::ops::RangeInclusive<usize> = 3..=20; // how many characters

pub(super) fn code(server: &Server, args: &Args) -> Answer {
    let code = promo::clean(args.text("code").unwrap_or(""));
    if !CODE.contains(&code.chars().count()) || !code.chars().all(char::is_alphanumeric) {
        return Err("A code is 3 to 20 letters and digits".into());
    }
    let goods: [(&str, &str, i64, fn(i64) -> Ware); 6] = [
        ("gold", "Gold", rules::GOLD_MOST, Ware::Gold), ("orbs", "Orbs", rules::ORBS_MOST, Ware::Orbs), ("picks", "Lock Picks", 1000, Ware::Picks), ("tears", "Tears", 100_000, Ware::Tears),
        ("emeralds", "Emeralds", 100_000, Ware::Emeralds), ("gem", "Gem rating", totem::GEM_MOST, |value| Ware::Gem { value, colour: luck::between(1, 5) }),
    ];
    let mut wares = vec![];
    for (name, title, most, ware) in goods {
        wares.extend(args.whole(name, title, 0, most)?.filter(|count| *count > 0).map(ware));
    }
    if wares.is_empty() {
        return Err("What does the code give?".into());
    }
    let most = args.whole("most", "Number of players", 1, 1_000_000)?.map(|most| most as usize);
    let mut world = server.world();
    if world.codes.iter().any(|promo| promo.code == code) {
        return Err("This code already exists".into());
    }
    world.codes.push(Promo { code: code.clone(), wares, most, used: vec![] });
    server.store.save_all(&mut world).map_err(|error| error.to_string())?;
    Ok(format!("promo code {code} is ready"))
}

pub(super) fn code_delete(server: &Server, args: &Args) -> Answer {
    let (code, mut world) = (promo::clean(args.text("code").unwrap_or("")), server.world());
    let place = world.codes.iter().position(|promo| promo.code == code).ok_or("There is no such code")?;
    world.codes.remove(place);
    server.store.save_all(&mut world).map_err(|error| error.to_string())?;
    Ok(format!("promo code {code} is removed"))
}

const NEWS_MOST: usize = 20;

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let digit = |sign: u8| Some(match sign {
        b'A'..=b'Z' => sign - b'A',
        b'a'..=b'z' => sign - b'a' + 26,
        b'0'..=b'9' => sign - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    } as u32);
    let mut out = vec![];
    for four in text.trim_end_matches('=').as_bytes().chunks(4) {
        let bits = four.iter().try_fold(0, |bits, sign| Some(bits << 6 | digit(*sign)?))? << (6 * (4 - four.len()));
        out.extend(&bits.to_be_bytes()[1..four.len()]);
    }
    Some(out)
}

pub(super) fn news(server: &Server, args: &Args) -> Answer {
    let text = |name: &str, most: usize| args.text(name).unwrap_or("").trim().chars().take(most).collect::<String>();
    let (title, words) = (text("title", 60), text("text", 1000));
    if title.is_empty() && words.is_empty() {
        return Err("Write a title or a text".into());
    }
    let button = match (text("button", 24), text("link", 300)) {
        (title, link) if title.is_empty() && link.is_empty() => None,
        (title, link) if !title.is_empty() && (link.starts_with("https://") || link.starts_with("http://")) => Some(Button { title, link }),
        _ => return Err("The button needs both a name and an address that starts with https://".into()),
    };
    let mut world = server.world();
    let id = world.news.last().map_or(0, |last| last.id + 1).max(now() as i64);
    let picture = match args.text("picture") {
        None => None,
        Some(picture) => {
            let body = unbase64(picture).filter(|body| body.starts_with(&http::JPEG) || body.starts_with(&http::PNG)).ok_or("The picture must be JPEG or PNG")?;
            let size = |name| args.whole(name, "Picture size", 1, 4096)?.ok_or("The picture size is missing".to_owned());
            let picture = Picture { file: format!("{id}.{}", if body.starts_with(&http::JPEG) { "jpg" } else { "png" }), width: size("width")?, height: size("height")? };
            server.store.keep_picture(&picture.file, &body).map_err(|error| error.to_string())?;
            Some(picture)
        }
    };
    world.news.push(News { id, at: now(), title, text: words, picture, button });
    let extra = world.news.len().saturating_sub(NEWS_MOST);
    let old: Vec<News> = world.news.drain(..extra).collect();
    old.iter().for_each(|one| forget_picture(server, one));
    server.store.save_all(&mut world).map_err(|error| error.to_string())?;
    Ok("news item published".into())
}

pub(super) fn news_delete(server: &Server, args: &Args) -> Answer {
    let (id, mut world) = (args.whole("news", "News item", 0, i64::MAX)?, server.world());
    let place = world.news.iter().position(|one| Some(one.id) == id).ok_or("There is no such news item")?;
    let one = world.news.remove(place);
    forget_picture(server, &one);
    server.store.save_all(&mut world).map_err(|error| error.to_string())?;
    Ok("news item removed".into())
}

fn forget_picture(server: &Server, one: &News) {
    if let Some(picture) = &one.picture {
        server.store.drop_picture(&picture.file);
    }
}
