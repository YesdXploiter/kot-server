//! Joe's game.

use super::{open, score, ticket};
use crate::account::{Account, What};
use crate::clock::now;
use crate::fair::{Card, Joe};
use crate::game::{answer, bazaar, user};
use crate::luck;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::events::joe::{EYE, Face, HEALTH, HOUND, LEVELS, RANSOM, REVIVE, SKILLS, SWORD, TORCH, TOUCH, deal};
use crate::rules::events::{AD, Event, MOST, middle, stage};
use crate::world::World;

/// A round that is paid for and that the thief has not lost yet.
fn play(me: &mut Account) -> Option<&mut Joe> {
    me.fair.joe.as_mut().filter(|joe| joe.paid)
}

/// Deals the first level. Payment happens when the cards are shuffled: until then the thief can still change their mind.
pub fn begin(me: &mut Account) {
    if open(me, Event::Joe) && me.fair.joe.is_none() {
        me.fair.joe = Some(Joe { health: HEALTH, ..Joe::default() });
        lay(me, 1);
    }
}

/// Deals a level. Keys do not carry over to it.
fn lay(me: &mut Account, level: i64) {
    let cards = deal(level, me.level).into_iter().map(|((x, y), rank, face)| Card { x, y, rank, face, open: false, seen: false, known: false, lit: false }).collect();
    let joe = me.fair.joe.as_mut().expect("a game is on");
    (joe.level, joe.cards, joe.fresh, joe.exit, joe.key) = (level, cards, true, false, false);
}

/// The cards lie face down, they can be opened.
pub fn shuffled(me: &mut Account) -> bool {
    let Some(paid) = me.fair.joe.as_ref().map(|joe| joe.paid) else { return false };
    let done = paid || ticket(me);
    if let Some(joe) = me.fair.joe.as_mut().filter(|_| done) {
        (joe.paid, joe.fresh) = (true, false);
    }
    done
}

/// New level: its key was found. Health stays the same.
pub fn next(me: &mut Account) -> bool {
    let Some(level) = play(me).filter(|joe| joe.key && !joe.dead).map(|joe| joe.level + 1) else { return false };
    lay(me, level);
    true
}

/// Which of the open enemies holds this card: an enemy locks all eight neighbours.
fn guards(joe: &Joe, x: i64, y: i64) -> impl Iterator<Item = &Card> {
    joe.cards.iter().filter(move |card| card.open && (card.x, card.y) != (x, y) && (card.x - x).abs() <= 1 && (card.y - y).abs() <= 1)
}

/// Whether this card can be tapped: one starts from the left edge, and then opens the neighbours of those already taken.
fn is_free(joe: &Joe, x: i64, y: i64) -> bool {
    let taken = |x: i64, y: i64| (0..6).contains(&x) && (0..4).contains(&y) && !joe.cards.iter().any(|card| (card.x, card.y) == (x, y));
    let reached = x == 0 || [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].into_iter().any(|(x, y)| taken(x, y));
    reached && guards(joe, x, y).next().is_none()
}

/// Taps a card. A closed one opens; an enemy stays on the table until tapped again. Returns the card as it was.
pub fn touch(me: &mut Account, x: i64, y: i64) -> Option<Card> {
    let joe = play(me).filter(|joe| !joe.dead && !joe.fresh)?;
    let place = joe.cards.iter().position(|card| (card.x, card.y) == (x, y))?;
    let card = joe.cards[place].clone();
    if !card.open && !is_free(joe, x, y) {
        return None;
    }
    let (mut points, mut stays) = (0, false);
    joe.health -= if card.open { 0 } else { TOUCH };
    match &card.face {
        Face::Enemy(_) if !card.open && !card.seen => stays = true,
        Face::Enemy(harm) | Face::Trap(harm) => joe.health -= harm,
        Face::Heart(health) => joe.health = (joe.health + health).min(HEALTH),
        Face::Exit => joe.exit = true,
        Face::Key => joe.key = true,
        Face::Points(count) => points = *count,
        Face::Ware(ware) => super::put(&mut joe.bag, ware.clone()),
    }
    (joe.dead, joe.health) = (joe.health <= 0, joe.health.max(0));
    if stays {
        joe.cards[place].open = true;
    } else {
        joe.cards.remove(place);
    }
    let cleared = (joe.cards.is_empty() && !joe.dead && joe.level < LEVELS).then_some(joe.level + 1);
    if points > 0 {
        score(me, Event::Joe, points);
    }
    if let Some(level) = cleared {
        lay(me, level);
    }
    Some(card)
}

/// Help for orbs. It is spent even if there is nothing to help with. Returns the cards it acted on.
pub fn help(me: &mut Account, kind: i64) -> Option<Vec<(i64, i64)>> {
    let (_, price, count) = *SKILLS.iter().find(|skill| skill.0 == kind)?;
    if play(me).is_none_or(|joe| joe.dead || joe.fresh) || !me.pay_orbs(price) {
        return None;
    }
    let joe = play(me)?;
    let fits = |card: &Card| match kind {
        SWORD => matches!(card.face, Face::Enemy(_)),
        _ if card.open || card.seen => false,
        TORCH => !card.known,
        HOUND => !card.lit && card.face.is_useful(),
        _ => true,
    };
    let places: Vec<usize> = (0..joe.cards.len()).filter(|n| fits(&joe.cards[*n])).collect();
    let mut chosen = luck::sample(&places, count);
    chosen.sort_unstable();
    let seen = chosen.iter().map(|n| (joe.cards[*n].x, joe.cards[*n].y)).collect();
    for n in chosen.into_iter().rev() {
        match kind {
            TORCH => joe.cards[n].known = true,
            EYE => joe.cards[n].seen = true,
            HOUND => joe.cards[n].lit = true,
            _ => drop(joe.cards.remove(n)),
        }
    }
    Some(seen)
}

/// Revive with full health at the same table.
pub fn revive(me: &mut Account) -> bool {
    let Some(price) = play(me).filter(|joe| joe.dead).map(|joe| revival(joe)) else { return false };
    let done = me.pay_orbs(price);
    if let Some(joe) = play(me).filter(|_| done) {
        (joe.dead, joe.health, joe.revived) = (false, HEALTH, joe.revived + 1);
    }
    done
}
/// The first time in a game one revives for a video.
fn revival(joe: &Joe) -> i64 {
    if joe.revived == 0 { AD } else { REVIVE[joe.level as usize - 1] }
}
/// Leave with the loot: free with a key, for orbs without it.
fn ransom(joe: &Joe) -> i64 {
    if joe.exit && !joe.dead { 0 } else { RANSOM[joe.level as usize - 1] }
}

pub fn leave(me: &mut Account) -> bool {
    let Some(price) = play(me).map(|joe| ransom(joe)) else { return false };
    let done = price == 0 || me.pay_orbs(price);
    if let Some(joe) = me.fair.joe.take_if(|_| done).filter(|joe| !joe.bag.is_empty()) {
        me.parcel(format!("joe-{}", now()), What::Loot { loot: joe.bag, event: Event::Joe, points: 0 });
    }
    done
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 3 health limit, 6 when it runs, 7 price of a missing ticket, 8 how many levels, 9 how many tickets there can be, 10 entry price, 11 gifted
/// tickets, 13 help {1 kind, 2 price, 4 number in the description}, 14 pictures (usual), 15 there is a championship.
pub fn config(when: Msg) -> Msg {
    let spec = Event::Joe.spec();
    let skills: Vec<Msg> = SKILLS.iter().map(|(kind, price, count)| msg! { 1 => *kind, 2 => *price, 3 => 0, 4 => *count }).collect();
    msg! { 1 => 0, 2 => 0, 3 => HEALTH, 4 => 0, 6 => when, 7 => spec.orbs, 8 => LEVELS, 9 => MOST, 10 => spec.price, 11 => spec.gift, 12 => 0, 13 => skills, 14 => "", 15 => true }
}

/// 1 points bar, 2 tickets, 4 daily gift waiting, 5 tickets for an ad, 6 a round is in progress.
pub fn profile(me: &Account) -> Msg {
    let (number, filled) = (me.fair.stage, me.fair.filled);
    let (half, orbs) = middle(Event::Joe, number);
    let marks = vec![msg! { 1 => half, 2 => bazaar::reward(&orbs), 3 => filled >= half }];
    let bar = msg! { 1 => filled, 2 => stage(Event::Joe, number), 3 => false, 4 => marks, 5 => false, 6 => number };
    msg! { 1 => bar, 2 => me.fair.tickets, 3 => 0, 4 => super::gift(me).is_some(), 5 => false, 6 => me.fair.joe.as_ref().is_some_and(|joe| joe.paid), 7 => super::modifier(me) }
}

/// Card: 1 place, 2 who holds it, 3 whether it can be opened, 4 marked useful, 5 frame, 6 kind. The game allows tapping an open enemy on its
/// own, and with our permission it cannot be killed.
fn card(joe: &Joe, card: &Card, open: bool) -> Msg {
    let held: Vec<Msg> = guards(joe, card.x, card.y).map(|guard| msg! { 1 => guard.x, 2 => guard.y }).collect();
    let free = !card.open && is_free(joe, card.x, card.y);
    let out = msg! { 1 => msg! { 1 => card.x, 2 => card.y }, 2 => held, 3 => free, 4 => card.lit, 5 => if open || card.known { card.rank } else { 1 } };
    if !open {
        return out;
    }
    match &card.face {
        Face::Ware(ware) => out.with(6, 1).with(9, bazaar::reward(ware)),
        Face::Enemy(harm) => out.with(6, 2).with(7, *harm),
        Face::Trap(harm) => out.with(6, 3).with(7, *harm),
        Face::Heart(health) => out.with(6, 4).with(7, *health),
        Face::Exit => out.with(6, 5),
        Face::Key => out.with(6, 6),
        Face::Points(count) => out.with(6, 7).with(7, *count),
    }
}

const RUNS: i64 = 1;
const DEAD: i64 = 2;
const OVER: i64 = 3;
const DEALT: i64 = 4;

/// Table: 1 what is going on, 2 cards, 3 health, 5 collected, 6 level, 7 help (without the list the game will not show it), 8 and 9 keys found,
/// 10 revive for an ad, 11 and 12 prices to revive and to leave, 13 what is in the chest for a full bar.
fn table(me: &Account) -> Msg {
    let chest = super::bar(me, Event::Joe);
    let Some(joe) = me.fair.joe.as_ref() else { return msg! { 1 => OVER, 3 => 0, 6 => 1, 13 => chest } };
    let state = if joe.dead { DEAD } else if joe.fresh { DEALT } else { RUNS };
    let cards: Vec<Msg> = joe.cards.iter().map(|one| card(joe, one, one.open || one.seen || joe.fresh)).collect();
    msg! {
        1 => state, 2 => cards, 3 => joe.health, 4 => 0, 5 => joe.bag.iter().map(bazaar::reward).collect::<Vec<_>>(), 6 => joe.level, 7 => SKILLS.iter().map(|(kind, ..)| msg! { 1 => 0, 2 => *kind }).collect::<Vec<_>>(),
        8 => joe.exit, 9 => joe.key && joe.level < LEVELS, 10 => false, 11 => revival(joe), 12 => ransom(joe), 13 => chest,
    }
}

/// Field 132: 1 next level, 2 open the table, 3 the cards are shuffled and lie face down.
pub fn look(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    match ask.sub(132).int(1) {
        Some(1) => drop(next(me)),
        Some(2) => begin(me),
        Some(3) => drop(shuffled(me)),
        _ => {}
    }
    msg! { answer::JOE => table(me) }
}

pub fn pick(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let place = ask.sub(127);
    let seen = touch(me, place.int(1).unwrap_or(0), place.int(2).unwrap_or(0));
    let shown = seen.zip(me.fair.joe.as_ref()).map(|(one, joe)| card(joe, &one, true));
    msg! { answer::JOE_CARD => msg! { 1 => table(me), 2 => Maybe(shown), 5 => user::info(world, me) } }
}

/// The game deducts the orbs for help itself.
pub fn use_skill(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let kind = ask.sub(126).int(1).unwrap_or(0);
    let places: Vec<Msg> = help(me, kind).unwrap_or_default().into_iter().map(|(x, y)| msg! { 1 => x, 2 => y }).collect();
    msg! { answer::JOE_SKILL => msg! { 1 => kind, 2 => table(me), 3 => places } }
}

/// Field 128: 1 - give up. Without the full player record in the reply the game resets it.
pub fn exit(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    if ask.sub(128).flag(1) { me.fair.joe = None } else { leave(me); }
    msg! { answer::JOE_EXIT => msg! { 1 => super::parcels(me, Event::Joe), 2 => user::info(world, me) } }
}

pub fn rise(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    revive(me);
    msg! { answer::JOE_REVIVED => msg! { 2 => table(me), 3 => user::info(world, me) } }
}

/// Bar rewards that have not been claimed yet.
pub fn bar(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    msg! { answer::PARCELS => msg! { 1 => super::marks(me, Event::Joe) } }
}
