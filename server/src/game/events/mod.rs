//! Big weekly events: which one is running, tickets for it and the championship. The events themselves are in the neighbouring files.

pub mod joe;
pub mod maze;
pub mod realm;
pub mod tower;
pub mod vault;

use super::user::{LETTER, letter, short};
use super::{answer, bazaar, feast, guild, rush};
use crate::account::{Account, Parcel, What};
use crate::clock::now;
use crate::fair::Fair;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::bazaar::Ware;
use crate::rules::events::{BOOSTERS, Event, LEVEL, MOST, Turn, boost, chest, day, found, group, levels, middle, prizes, stage, turns};
use crate::rules::rush::{Rush, booster_tickets};
use crate::world::{Slot, World};

const POINTS: i64 = 2; // bonus kind
const SHOWN: usize = 6; // how many top places of each prize are shown in the table

// --- when ----
/// Starts an event by the calendar and finishes a past one.
pub fn turn(world: &mut World) {
    if let Some(fair) = world.fair.clone().filter(|fair| !fair.closed && fair.ends <= now()) {
        world.fair = Some(Slot { closed: true, ..fair.clone() });
        reward(world, &fair);
    }
    let (Turn { event, starts, ends }, _) = turns(now());
    let fresh = world.fair.as_ref().is_none_or(|fair| fair.closed && fair.starts < starts);
    if fresh && !world.quiet.fair && now() < ends {
        world.fair = Some(Slot { what: event.id().into(), starts, ends, closed: false });
    }
}

/// An out-of-turn event. The running one ends at once, with prizes.
pub fn start(world: &mut World, event: Event, seconds: f64) {
    stop(world);
    world.fair = Some(Slot::now(event.id(), seconds));
}
pub fn stop(world: &mut World) {
    if let Some(fair) = world.fair.as_mut().filter(|fair| !fair.closed) {
        fair.ends = now();
        turn(world);
    }
}

/// Whether this event is running for the thief.
pub fn open(me: &Account, event: Event) -> bool {
    me.fair.event == Some(event) && me.fair.ends > now()
}

/// Joins an event that is already running and gets the daily gift.
pub fn settle(world: &World, me: &mut Account) {
    if let Some(fair) = world.fair.as_ref().filter(|fair| fair.starts == me.fair.starts) {
        me.fair.ends = fair.ends; // the server owner may have ended it earlier
    }
    if me.fair.event.is_some() && me.fair.ends <= now() {
        me.parcels.retain(|note| !matches!(note.what, What::Tickets { .. })); // tickets disappear along with the event
    }
    let Some(fair) = world.fair.as_ref().filter(|fair| !fair.closed && me.level >= LEVEL) else { return };
    let Some(event) = Event::named(&fair.what) else { return };
    if me.fair.starts != fair.starts {
        me.fair = Fair { starts: fair.starts, ends: fair.ends, event: Some(event), group: group(me.level), ..Fair::default() };
    }
    if me.fair.day != day(now()) {
        me.fair.day = day(now());
        me.parcels.retain(|note| !matches!(note.what, What::Tickets { .. }));
        me.parcel(format!("tickets-{}", me.fair.day), What::Tickets { tickets: event.spec().gift, event });
    }
}

// --- tickets --
/// The daily gift not yet taken.
pub fn gift(me: &Account) -> Option<&Parcel> {
    me.parcels.iter().find(|note| matches!(note.what, What::Tickets { .. }))
}

/// The game asks for the daily gift itself, and only Mystic Realm looks for it in the player record.
pub fn is_shown(note: &Parcel) -> bool {
    !matches!(note.what, What::Tickets { event, .. } if event != Event::Realm)
}

/// A gift does not raise the count above the limit.
pub fn give(me: &mut Account, tickets: i64) {
    if me.fair.event.is_some() {
        me.fair.tickets = (me.fair.tickets + tickets).min(MOST).max(me.fair.tickets);
    }
}

/// Pays for entry.
pub fn ticket(me: &mut Account) -> bool {
    let price = me.fair.event.map_or(i64::MAX, |event| event.spec().price);
    let done = me.fair.tickets >= price;
    if done {
        me.fair.tickets -= price;
    }
    done
}

pub fn buy(me: &mut Account, event: Event, count: i64) -> bool {
    let done = open(me, event) && me.pay_orbs(count * event.spec().orbs);
    if done {
        me.fair.tickets += count;
    }
    done
}

/// Tickets for completing someone else's home.
pub fn raided(me: &mut Account) {
    if let Some(event) = me.fair.event.filter(|event| open(me, *event)) {
        give(me, found(event, rush::times(me, Rush::Tickets) as f64));
    }
}

// --- bar ------
/// Points go into the championship and move the bar, and parcels drop from its marks. Past a full bar a new one begins. After the event ends
/// they are worth nothing.
pub fn score(me: &mut Account, event: Event, points: i64) {
    if points == 0 || !open(me, event) {
        return;
    }
    let (points, souvenirs) = (boosted(me, points), feast::for_mark(me));
    let (level, fair) = (me.level, &mut me.fair);
    let mut from = fair.filled;
    (fair.points, fair.filled) = (fair.points + points, from + points);
    let mut won = vec![];
    loop {
        let (number, full) = (fair.stage, stage(event, fair.stage));
        let (half, orbs) = middle(event, number);
        if (from + 1..=fair.filled).contains(&half) {
            won.push((number, half, vec![orbs], false));
        }
        if fair.filled < full {
            break;
        }
        won.push((number, full, chest(event, number, level).open(), true));
        (fair.filled, fair.stage, from) = (fair.filled - full, number + 1, 0);
    }
    for (number, mark, mut prizes, full) in won {
        prizes.extend(souvenirs.clone());
        me.parcel(format!("{}-{number}-{mark}", event.id()), What::Mark { mark, prizes, full, event });
    }
}

/// Points together with the booster bonus.
pub fn boosted(me: &Account, points: i64) -> i64 {
    (points as f64 * (1.0 + boost(me.fair.boost))).round() as i64
}

/// The next booster step. The Vault has none: it has no points.
pub fn next_booster(me: &Account) -> Option<(Event, usize)> {
    let event = me.fair.event.filter(|event| open(me, *event) && *event != Event::Vault)?;
    (me.fair.boost < BOOSTERS.len()).then_some((event, me.fair.boost))
}
pub fn add_booster(me: &mut Account) {
    me.fair.boost += 1;
    me.fair.tickets += booster_tickets(rush::runs(me, Rush::Tickets));
}

/// The "x1.0" plate: 1 kind (event points), 2 bonus.
pub fn modifier(me: &Account) -> Vec<Msg> {
    vec![msg! { 1 => POINTS, 2 => boost(me.fair.boost) }]
}

/// Bar: 1 how much there is, 2 how much is needed, 3 marks {1 where, 3 taken, 4 reward}, 4 main reward, 7 stage.
pub fn bar(me: &Account, event: Event) -> Msg {
    let (filled, number) = (me.fair.filled, me.fair.stage);
    let (half, orbs) = middle(event, number);
    msg! { 1 => filled, 2 => stage(event, number), 3 => vec![msg! { 1 => half, 3 => filled >= half, 4 => bazaar::reward(&orbs) }], 4 => box_of(me, event), 5 => false, 6 => false, 7 => number }
}

/// Main reward of a stage: 1 what is always given, 2 the rest {1 chance, 2 reward}, 3 how many of it drop.
fn box_of(me: &Account, event: Event) -> Msg {
    let chest = chest(event, me.fair.stage, me.level);
    let some: Vec<Msg> = chest.some.iter().filter(|(chance, _)| *chance > 0.0).map(|(chance, ware)| msg! { 1 => *chance, 2 => bazaar::reward(ware) }).collect();
    msg! { 1 => chest.sure.iter().map(bazaar::reward).collect::<Vec<_>>(), 2 => some, 3 => chest.count }
}

// --- champions ---
/// The group's thieves from first place to last. Those who have scored nothing yet are not in the table.
fn table<'a>(world: &'a World, me: Option<&'a Account>, fair: &Slot, group: usize) -> Vec<&'a Account> {
    world.ranked(me, |one| (one.fair.starts == fair.starts && one.fair.group == group && one.fair.points > 0).then_some(one.fair.points))
}

/// How many thieves can get into a group: which places get a prize depends on it.
fn crowd(world: &World, me: Option<&Account>, number: usize) -> usize {
    world.accounts.values().chain(me).filter(|one| one.level >= LEVEL && group(one.level) == number).count()
}

fn reward(world: &mut World, fair: &Slot) {
    let Some(event) = Event::named(&fair.what) else { return };
    for group in 0..crate::rules::events::GROUPS {
        let places: Vec<String> = table(world, None, fair, group).iter().map(|one| one.id.clone()).collect();
        let prizes = prizes(event, group, crowd(world, None, group));
        for (n, id) in places.into_iter().enumerate() {
            let (Some(prizes), Some(one)) = (prizes.iter().find(|prize| n < prize.last).map(|prize| prize.wares.clone()), world.edit(&id)) else { continue };
            one.parcel(format!("fair-{}", fair.starts as i64), What::Champion { champion: n + 1, event, prizes });
        }
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// Kind of parcel with the daily gift and with loot.
pub fn gift_kind(event: Event) -> i64 {
    match event {
        Event::Tower => 59,
        Event::Joe => 77,
        Event::Realm => 89,
        Event::Maze => 65,
        Event::Vault => 61,
    }
}
pub fn loot_kind(event: Event) -> i64 {
    match event {
        Event::Tower => 58,
        Event::Joe => 76,
        Event::Realm => 87,
        Event::Maze => 66,
        Event::Vault => 60,
    }
}

/// Loot: event points, if any, and items.
pub fn loot(event: Event, points: i64, wares: &[Ware]) -> Msg {
    let points = Some(points_reward(event, points)).filter(|_| points > 0);
    msg! { 1 => true, 2 => points.into_iter().chain(wares.iter().map(bazaar::reward)).collect::<Vec<_>>() }
}
/// Runes, bones and coins as a reward.
pub fn points_reward(event: Event, count: i64) -> Msg {
    match event {
        Event::Joe => msg! { 1 => 24, 2 => count, 19 => 1 },
        Event::Maze => msg! { 1 => 14, 2 => count, 13 => 2 },
        _ => msg! { 1 => 11, 2 => count, 11 => 1 },
    }
}

/// Puts an item together with others like it.
pub fn put(bag: &mut Vec<Ware>, ware: Ware) {
    let more = ware.clone().count().map_or(0, |count| *count);
    match bag.iter_mut().find(|one| one.is_same(&ware)).and_then(Ware::count) {
        Some(count) => *count += more,
        None => bag.push(ware),
    }
}

/// Kind of parcel from a bar mark and for the whole bar.
pub fn mark_kind(event: Event, full: bool) -> i64 {
    match (event, full) {
        (Event::Joe, false) => 79,
        (Event::Joe, true) => 80,
        (Event::Tower, false) => 56,
        (Event::Tower, true) => 57,
        _ => 64,
    }
}

/// Event tickets as a reward.
pub fn ticket_reward(event: Event, count: i64) -> Msg {
    match event {
        Event::Tower => msg! { 1 => 11, 2 => count, 11 => 2 },
        Event::Joe => msg! { 1 => 24, 2 => count, 19 => 2 },
        Event::Realm => msg! { 1 => 28, 2 => count, 26 => 1 },
        Event::Maze => msg! { 1 => 14, 2 => count, 13 => 1 },
        Event::Vault => msg! { 1 => 13, 2 => count },
    }
}

/// Letter with the place in the championship.
pub fn champion(place: usize, event: Event, prizes: &[Ware]) -> Msg {
    msg! { 2 => LETTER, 18 => event.spec().title, 19 => format!("The championship is over. Your place: {place}"), 3 => vec![letter(prizes).0] }
}

fn ms(until: f64) -> i64 {
    ((until - now()).max(0.0) * 1000.0) as i64
}

/// Event settings: which one is running or will be next. The game asks for them only at login, so it learns of the next one in advance.
pub fn config(world: &World, me: Option<&Account>) -> Msg {
    let running = world.fair.as_ref().filter(|fair| fair.ends > now()).and_then(|fair| Some((Event::named(&fair.what)?, fair.starts, fair.ends)));
    let (_, next) = turns(now());
    let Some((event, starts, ends)) = running.or((!world.quiet.fair).then_some((next.event, next.starts, next.ends))) else { return Msg::default() };
    let when = msg! { 1 => me.is_some_and(|me| me.level >= LEVEL), 2 => msg! { 1 => ms(starts), 2 => ms(ends) } }; // no point showing it to lower levels
    match event {
        Event::Vault => msg! { 4 => vault::config(when) },
        Event::Joe => msg! { 6 => joe::config(when) },
        Event::Tower => msg! { 2 => tower::config(when) },
        Event::Maze => msg! { 5 => maze::config(when) },
        Event::Realm => msg! { 7 => realm::config(when) },
    }
}

/// Event state in the player record.
pub fn profile(me: &Account) -> Msg {
    match me.fair.event.filter(|event| open(me, *event)) {
        Some(Event::Vault) => msg! { 3 => vault::profile(me) },
        Some(Event::Joe) => msg! { 6 => joe::profile(me) },
        Some(Event::Tower) => msg! { 2 => tower::profile(me) },
        Some(Event::Maze) => msg! { 4 => maze::profile(me) },
        Some(Event::Realm) => msg! { 8 => realm::profile(me) },
        None => Msg::default(),
    }
}

/// Event parcels that the game takes by itself. The rest lie in the player record.
pub fn parcels(me: &Account, event: Event) -> Vec<Msg> {
    me.parcels.iter().filter(|note| match &note.what {
        What::Loot { event: of, .. } => *of == event,
        What::Skulls { .. } => event == Event::Maze,
        _ => false,
    }).map(super::user::parcel).collect()
}

/// Rewards from the event bar.
pub fn marks(me: &Account, event: Event) -> Vec<Msg> {
    me.parcels.iter().filter(|note| matches!(&note.what, What::Mark { event: of, .. } if *of == event)).map(super::user::parcel).collect()
}

/// Daily gift: the game asks for it from its window and takes it at once.
pub fn take_gift(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    msg! { answer::PARCELS => msg! { 1 => gift(me).map(super::user::parcel).into_iter().collect::<Vec<_>>() } }
}

/// The same table for Living Totem: it has its own request. 4 and 5 group levels, 6 and 7 how many ms until the start and the end, 8 own place.
pub fn tower_champions(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let table = champions(world, me, ask).sub(answer::CHAMPIONSHIP).clone();
    let (starts, ends) = world.fair.as_ref().map_or((0, 0), |fair| (ms(fair.starts), ms(fair.ends)));
    let (least, most) = (table.int(4).unwrap_or(0), table.int(5).unwrap_or(0));
    let mut out = msg! { 4 => least, 5 => most, 6 => starts, 7 => ends, 8 => table.sub(8).clone() };
    for field in [2, 3] {
        out.set(field, table.msgs(field).cloned().collect::<Vec<_>>());
    }
    msg! { answer::TOWER_CHAMPIONSHIP => msg! { 1 => out } }
}

/// Prize: 1 whether it is one item or several, 2 the one, 3 all together. The game draws a single one as is, and several as a chest.
fn prize_of(wares: &[Ware]) -> Msg {
    match wares {
        [ware] => msg! { 1 => 1, 2 => bazaar::reward(ware) },
        _ => msg! { 1 => 2, 3 => bazaar::rewards(wares) },
    }
}

/// Championship table: 2 top places, 3 prizes, 4 and 5 group levels, 8 own place.
pub fn champions(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let Some(fair) = world.fair.as_ref() else { return msg! { answer::CHAMPIONSHIP => Msg::default() } };
    let table = table(world, Some(me), fair, me.fair.group);
    let event = Event::named(&fair.what).unwrap_or(Event::Tower);
    let prizes = prizes(event, me.fair.group, crowd(world, Some(me), me.fair.group));
    let row = |place: usize, one: &Account| msg! { 1 => short(one), 2 => Maybe(guild::banner_of(world, &one.id)), 4 => place, 5 => one.fair.points };
    let best: Vec<Msg> = prizes.iter().flat_map(|prize| (prize.first..=prize.last).take(SHOWN)).filter(|place| *place <= table.len()).map(|place| row(place, table[place - 1])).collect();
    let own = table.iter().position(|one| one.id == me.id).map_or(table.len(), |n| n) + 1;
    let rewards: Vec<Msg> = prizes.iter().map(|prize| msg! { 1 => prize.first, 2 => prize.last, 3 => prize_of(&prize.wares), 4 => "", 5 => "" }).collect();
    let (least, most) = levels(me.fair.group);
    msg! { answer::CHAMPIONSHIP => msg! { 2 => best, 3 => rewards, 4 => least.max(LEVEL), 5 => most, 8 => row(own, me), 9 => "" } }
}
