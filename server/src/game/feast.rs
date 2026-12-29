//! The postcard festival: which one is running, what the thief has and what they left in other dungeons. The theme (souvenirs, their pictures,
//! postcards and the shop tab) is taken by the client entirely from here.

use super::{answer, bazaar, home};
use crate::account::{Account, Target};
use crate::clock::{self, DAY, now};
use crate::fair::{Party, Postcard};
use crate::luck;
use crate::msg;
use crate::proto::Msg;
use crate::rules::bazaar::Ware;
use crate::rules::costumes;
use crate::rules::dungeon;
use crate::rules::events::LEVEL;
use crate::rules::feast::{self as spec, CHOSEN, COSTUME, DAILY, FEASTS, FOR_HOST, FOR_MARK, Feast, HELD, LIES, PACK};
use crate::rules::shop::{Goods, Offer, Price, Shelf};
use crate::world::{Slot, World};

const REWARD: i64 = 96; // parcel kind

// --- when-------------------------------------------------------------------------------------------------------------
pub fn turn(world: &mut World) {
    let due = spec::current(now()).filter(|_| !world.quiet.feast).map(|(feast, starts, ends)| (feast.id, starts, ends));
    Slot::turn(&mut world.feast, due);
}
pub fn start(world: &mut World, feast: &Feast, seconds: f64) {
    world.feast = Some(Slot::now(feast.id, seconds));
}
pub fn stop(world: &mut World) {
    if let Some(slot) = world.feast.as_mut().filter(|slot| !slot.closed) {
        (slot.ends, slot.closed) = (now(), true);
    }
}

/// Which festival is running for this thief.
pub fn running(me: &Account) -> Option<&'static Feast> {
    spec::named(&me.party.feast).filter(|_| me.party.ends > now())
}

/// Joins a festival that is already running. Souvenirs and postcards of the previous one are lost.
pub fn settle(world: &World, me: &mut Account) {
    if let Some(slot) = world.feast.as_ref().filter(|_| me.level >= LEVEL) {
        if me.party.starts != slot.starts && !slot.closed {
            me.party = Party { starts: slot.starts, feast: slot.what.clone(), ..Party::default() };
        }
        if me.party.starts == slot.starts {
            me.party.ends = slot.ends; // the server owner may have ended it earlier
        }
    }
    let runs = running(me).is_some();
    me.postcards.retain(|one| runs && one.until > now());
}

// --- souvenirs--------------------------------------------------------------------------------------------------------
pub fn give(me: &mut Account, coin: usize, count: i64) {
    if running(me).is_some() {
        me.party.coins[coin] += count;
    }
}
pub fn pay(me: &mut Account, coin: usize, count: i64) -> bool {
    let done = running(me).is_some() && me.party.coins[coin] >= count;
    if done {
        me.party.coins[coin] -= count;
    }
    done
}

/// What the festival adds to the reward for a mark on the event bar.
pub fn for_mark(me: &Account) -> Option<Ware> {
    running(me).map(|_| Ware::Coin(0, FOR_MARK))
}

/// The festival tab in the shop.
pub fn offers(me: &Account) -> Vec<Offer> {
    let Some(feast) = running(me) else { return vec![] };
    let day = (now() / DAY).floor();
    let whole = (me.party.starts, me.party.ends);
    let costume = costumes::costume(feast.costume).map(|one| Offer::new("feast-costume", "Special costume", Goods::Costume(one), Price::Coins(COSTUME.0, COSTUME.1), whole));
    let gifts = spec::gifts(me.level).into_iter().enumerate().map(|(n, (title, (coin, price), wares))| Offer::new(format!("feast-{n}"), title, Goods::Wares(wares), Price::Coins(coin, price), whole));
    let coins = |count| Goods::Wares(vec![Ware::Coin(0, count)]);
    let title = feast.coins[0].title;
    [Offer::new(format!("feast-day{day}"), title, coins(DAILY), Price::Free, (day * DAY, (day + 1.0) * DAY)), Offer::new("feast-pack", title, coins(PACK.0), Price::Orbs(PACK.1), whole)]
        .into_iter().chain(gifts).chain(costume).map(|offer| offer.on(Shelf::Feast)).collect()
}

// --- postcards--------------------------------------------------------------------------------------------------------
pub fn buy(me: &mut Account, card: i64) -> bool {
    let Some(deck) = running(me).map(Feast::deck).filter(|deck| deck.contains(&card) && !me.party.cards.contains(&card)) else { return false };
    let done = pay(me, 0, spec::price(&deck, card));
    if done {
        me.party.cards.push(card);
    }
    done
}

/// Takes a postcard along on raids. An extra one pushes out the oldest.
pub fn choose(me: &mut Account, card: i64) {
    if me.party.cards.contains(&card) && !me.party.chosen.contains(&card) {
        me.party.chosen.push(card);
        let extra = me.party.chosen.len().saturating_sub(CHOSEN);
        me.party.chosen.drain(..extra);
    }
}

/// Leaves a postcard in a robbed dungeon. Returns what was given for it.
pub fn leave(me: &mut Account, house: &mut Account, card: i64) -> Option<Vec<Ware>> {
    if running(me).is_none() || !me.party.chosen.contains(&card) {
        return None;
    }
    if house.postcards.len() < HELD && running(house).is_some() {
        house.postcards.push(Postcard { card, from: me.name.clone(), until: (now() + LIES).min(house.party.ends) });
    }
    let prize: Vec<Ware> = spec::prize(card).into_iter().map(|(coin, count)| Ware::Coin(coin, count)).collect();
    prize.iter().for_each(|ware| bazaar::give(me, ware));
    Some(prize)
}

/// After stealing a gem, a bot leaves one of the postcards it took along.
pub fn sign(bot: &mut Account, house: &mut Account) {
    if let Some(card) = luck::pick(&bot.party.chosen).copied() {
        leave(bot, house, card);
    }
}

/// The owner takes down a postcard at home.
pub fn pick(me: &mut Account, card: i64) -> Option<Vec<Ware>> {
    let place = me.postcards.iter().position(|one| one.card == card)?;
    me.postcards.remove(place);
    give(me, 0, FOR_HOST);
    Some(vec![Ware::Coin(0, FOR_HOST)])
}

/// A bot celebrates like a person does: takes the daily gift, takes down postcards, buys new ones and trades souvenirs for gifts.
pub fn celebrate(bot: &mut Account) {
    let Some(feast) = running(bot) else { return };
    while let Some(card) = bot.postcards.first().map(|one| one.card) {
        pick(bot, card);
    }
    let dear: Vec<i64> = feast.deck().into_iter().rev().filter(|card| !bot.party.cards.contains(card)).collect();
    if let Some(card) = dear.into_iter().find(|card| luck::chance(0.5) && buy(bot, *card)) {
        choose(bot, card);
    }
    for offer in offers(bot).into_iter().filter(|offer| !matches!(offer.price, Price::Orbs(_))) {
        if matches!(offer.price, Price::Free) || luck::chance(0.5) {
            super::shop::purchase(bot, &offer.id);
        }
    }
}

// --- messages---------------------------------------------------------------------------------------------------------
/// The client checks these deadlines against its own clock: milliseconds since 1970.
fn stamp(moment: f64) -> i64 {
    ((clock::real() + moment - now()) * 1000.0) as i64
}

/// Where the client downloads the picture from. The folder is `content/feast`.
fn picture(world: &World, me: &Account, name: &str) -> String {
    format!("{}{name}.png", world.pictures(&me.id, "feast"))
}
pub fn is_picture(name: &str) -> bool {
    FEASTS.iter().flat_map(|feast| &feast.coins).any(|coin| name.strip_suffix(".png") == Some(coin.picture))
}

/// 1 kind counting from one, 2 start, 3 end, 4 how many there are, 5 name, 6 picture address. The client has its own only for Valentine's Day.
pub fn purse(world: &World, me: &Account) -> Vec<Msg> {
    running(me).into_iter().flat_map(|feast| feast.coins.iter().enumerate()).map(|(n, coin)| {
        msg! { 1 => n + 1, 2 => stamp(me.party.starts), 3 => stamp(me.party.ends), 4 => me.party.coins[n], 5 => coin.title, 6 => picture(world, me, coin.picture) }
    }).collect()
}

/// Whether there are enough souvenirs, and if not, where to get them.
pub fn have(me: &Account, coin: usize, price: i64) -> String {
    let (Some(feast), have) = (running(me), me.party.coins[coin]) else { return String::new() };
    let whence = if coin == 0 { "Comes in the gifts of this tab" } else { "Given for postcards in other dungeons" };
    format!("{}: you have {have} of {price}{}", feast.coins[coin].title, if have < price { format!(".\n{whence}") } else { String::new() })
}

/// A shop tab of its own: its name and picture address.
pub fn tab(world: &World, me: &Account) -> Option<(&'static str, String)> {
    running(me).map(|feast| (feast.title, picture(world, me, feast.coins[0].picture)))
}

fn name(card: i64) -> String {
    format!("CARD_{card}")
}

/// 1 is the festival running, 2 postcards {1 id, 2 state: 2 can be bought, 3 bought, 4 chosen, 5 free, 3 what is given for a sent one
/// {1 kind, 2 how many}, 4 price, 6 rarity, 7 name}, 3 ones left in my dungeon {1 id, 2 until what time, 5 and 6 cell, 7 from whom}.
/// The client draws only the first.
pub fn message(me: &Account) -> Option<Msg> {
    let deck = running(me)?.deck();
    let cards: Vec<Msg> = deck.iter().map(|card| {
        let price = spec::price(&deck, *card);
        let state = if me.party.chosen.contains(card) { 4 } else if me.party.cards.contains(card) { 3 } else if price == 0 { 5 } else { 2 };
        msg! { 1 => name(*card), 2 => state, 3 => spec::prize(*card).into_iter().map(|(coin, count)| msg! { 1 => coin + 1, 2 => count }).collect::<Vec<_>>(),
               4 => msg! { 1 => 1, 2 => price }, 6 => spec::rarity(*card) as i64, 7 => spec::title(*card) }
    }).collect();
    let (x, y) = cell(me);
    let placed: Vec<Msg> = me.postcards.iter().map(|one| msg! { 1 => name(one.card), 2 => stamp(one.until), 5 => x, 6 => y, 7 => &one.from }).collect();
    Some(msg! { 1 => true, 2 => cards, 3 => placed })
}

/// A free cell of the dungeon. The client avoids traps and buttons itself, but does not see walls.
fn cell(me: &Account) -> (usize, usize) {
    let home = dungeon::parse(&home::current(me).0);
    let busy = |x: usize, y: usize| home.objects.iter().any(|thing| (thing[1] / 128, thing[2] / 128) == (x as i32, y as i32));
    let free = home.room.iter().enumerate().flat_map(|(y, row)| row.bytes().enumerate().filter(|(_, cell)| *cell == b'.').map(move |(x, _)| (x, y)));
    free.min_by_key(|(x, y)| (busy(*x, *y), x.abs_diff(3))).unwrap_or_default()
}

// --- request----------------------------------------------------------------------------------------------------------
/// 1 what to do: 1 the lying one has expired, 2 take down the lying one, 3 buy, 4 choose, 5 put away, 6 leave for the rival after a raid;
/// 2 id, 4 rival.
/// Reply: 1 parcels with souvenirs (already credited), 2 same as in the player record.
pub fn ask(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(145);
    let card = order.text(2).strip_prefix("CARD_").and_then(|number| number.parse().ok()).unwrap_or(0);
    let mut prize = None;
    match order.int(1) {
        Some(2) => prize = pick(me, card),
        Some(3) => _ = buy(me, card),
        Some(4) => choose(me, card),
        Some(5) => me.party.chosen.retain(|one| *one != card),
        Some(6) => prize = send(world, me, card, order.text(4)),
        _ => {}
    }
    me.count("postcards", 1);
    let note = prize.map(|prize| msg! { 1 => format!("postcard-{}", me.counts["postcards"]), 2 => REWARD, 31 => bazaar::rewards(&prize) });
    msg! { answer::POSTCARDS => msg! { 1 => note.into_iter().collect::<Vec<_>>(), 2 => message(me).unwrap_or_default() } }
}

/// A postcard is left only if a gem was stolen, and each one only once per raid.
fn send(world: &mut World, me: &mut Account, card: i64, rival: &str) -> Option<Vec<Ware>> {
    let mut raid = me.raid.take()?;
    let ours = matches!(&raid.target, Target::Rival(met) if met.id == rival) && raid.gem.is_some() && !raid.cards.contains(&card);
    let prize = world.edit(rival).filter(|_| ours).and_then(|house| leave(me, house, card));
    if prize.is_some() {
        raid.cards.push(card);
    }
    me.raid = Some(raid);
    prize
}
