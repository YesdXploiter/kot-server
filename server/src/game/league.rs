//! The league. Everyone sits at a table, both people and bots; everyone's rating changes for real. People of one league sit together and have
//! no free seats, while a table of bots only may be incomplete.

use super::raid::{meet, met_message};
use super::user::short;
use super::{answer, costumes, throne};
use crate::account::{Account, Id, League, What};
use crate::bots;
use crate::clock::{DAY, now};
use crate::luck;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::league::{BY_GROWTH, SIZE, count, league as spec, least, newcomers, prize, prizes, season_end};
use crate::rules::{costumes::Way, dungeon, raid, throne::KING};
use crate::world::{Table, World};

/// The table the account sits at.
pub fn table_of(world: &World, me: &Account) -> Option<u64> {
    me.league.as_ref()?.table.filter(|table| world.tables.contains_key(table))
}

/// Table neighbours, from strongest to weakest.
fn neighbours<'a>(world: &'a World, me: &Account) -> Vec<&'a Account> {
    let members = table_of(world, me).map_or(&[][..], |table| &world.tables[&table].members);
    let mut rows: Vec<&Account> = members.iter().filter(|id| **id != me.id).filter_map(|id| world.accounts.get(id)).collect();
    rows.sort_by_key(|one| -one.league_points());
    rows
}

/// Place at the table. With equal points the player stands above the rivals.
pub fn place(world: &World, me: &Account) -> usize {
    1 + neighbours(world, me).iter().filter(|one| one.league_points() > me.league_points()).count()
}

/// What this place would be at a full table: first is easier at an incomplete one, and not everyone gets promoted there either.
pub fn full_place(place: usize, members: usize) -> usize {
    ((place as f64 - 0.5) * SIZE as f64 / members as f64).ceil() as usize
}

// --- seasons----------------------------------------------------------------------------------------------------------
/// Whether the needed rating was reached early. The next league waits until the window with the last result is closed.
pub fn is_through(me: &Account) -> bool {
    let waiting = me.parcels.iter().any(|note| matches!(note.what, What::League { .. }));
    !waiting && me.league.as_ref().is_some_and(|league| now() < league.ends && me.league_goal(league.number).is_some_and(|goal| me.rating() >= goal))
}

/// Lets into the next league early. A person only together with a reply that has their full record: the client asks for the table separately,
/// but takes the league name from the record, and the new neighbours would end up under the old name.
pub fn go_through(world: &mut World, me: &mut Account) {
    if is_through(me) {
        leave(world, me);
        close_season(world, me, 1, false);
        settle(world, me);
    }
}

/// Seats at a table whoever has not sat at one yet, and starts their first season.
pub fn settle(world: &mut World, me: &mut Account) {
    let start = League { number: 1, season: 1, started: now(), ends: season_end(now()), from: me.rating(), last: None, table: None };
    let league = me.league.get_or_insert_with(|| start.clone());
    if league.ends <= now() && !league.table.is_some_and(|table| world.tables.contains_key(&table)) {
        (league.started, league.ends, league.from) = (start.started, start.ends, start.from); // this season went by without them
    }
    join(world, me);
}

/// Sums up tables whose season has ended and seats everyone anew: people first, then bots.
pub fn close_due(world: &mut World) {
    let due: Vec<u64> = world.tables.iter().filter(|(_, table)| table.ends <= now()).map(|(id, _)| *id).collect();
    let over: Vec<Table> = due.iter().filter_map(|id| world.tables.remove(id)).collect();
    let mut seekers = vec![];
    for table in over {
        let mut rows: Vec<(i64, bool, Id)> = table.members.iter().filter_map(|id| world.accounts.get(id))
            .map(|one| (-one.league_points(), one.is_bot(), one.id.clone())).collect();
        rows.sort();
        for (n, (_, _, id)) in rows.iter().enumerate() {
            world.with(id, |world, one| close_season(world, one, full_place(n + 1, rows.len()), true));
        }
        seekers.extend(rows.into_iter().map(|(_, bot, id)| (bot, id)));
    }
    seekers.sort();
    for (_, id) in &seekers {
        world.with(id, settle);
    }
}

/// The reward for the place and promotion to the next league (or demotion). Before the deadline the rating may be enough for several leagues at
/// once: then the player ends up in the last of them, and the rewards for all passed ones come together.
fn close_season(world: &mut World, me: &mut Account, place: usize, ended: bool) {
    let league = me.league.clone().expect("there is a league");
    let outgrown = (league.number..).take_while(|number| me.league_goal(*number).is_some_and(|goal| me.rating() >= goal)).count() as i64;
    let passed = if ended { 1 } else { outgrown };
    let prizes: Vec<_> = (0..passed).map(|n| prize(league.number + n, place)).collect();
    let (gold, orbs, step) = prizes.iter().fold((0, 0, 0), |(gold, orbs, step), one| (gold + one.gold, orbs + one.orbs, step + one.step));
    me.parcel(format!("league{}", league.season), What::League { league: league.number, place, gold, orbs, early: !ended });
    if league.number == count() && ended && place == 1 {
        costumes::grant(me, &Way::King); // the King's throne and costume are shown by the league result window itself
        // A league may have several tables: of one day's winners, the strongest is the King
        if throne::king(world).is_none_or(|king| king.honours[KING] + DAY <= now() || king.league_points() < me.league_points()) {
            throne::pass_on(world, KING, &[]);
            throne::honour(me, KING);
        }
    }
    me.league = Some(League { number: (league.number + step).clamp(1, count()), season: league.season + 1, started: now(),
                              ends: season_end(now()), from: me.rating(), last: Some(league.number), table: None });
}

// --- tables-----------------------------------------------------------------------------------------------------------
/// A bot's rating gain at a new table is counted anew, as for everyone who starts a season there.
fn sit(one: &mut Account, id: u64, table: &Table) {
    let (rating, bot) = (one.rating(), one.is_bot());
    let league = one.league.as_mut().expect("there is a league");
    (league.table, league.started, league.ends) = (Some(id), table.started, table.ends);
    if bot {
        league.from = rating;
    }
}

/// How many people are at the table.
fn people(world: &World, table: &Table) -> usize {
    table.members.iter().filter(|id| world.accounts.get(*id).is_some_and(|one| !one.is_bot())).count()
}

/// Seats at a table: a person with other people of their league, where a bot gives up its seat, and a bot where there is room and at least
/// `TOO_LATE` is left until the end of the season. If there is no such table, a new one is started.
fn join(world: &mut World, me: &mut Account) {
    if table_of(world, me).is_some() {
        return;
    }
    let (league, bot) = (me.league.clone().expect("there is a league"), me.is_bot());
    let open = world.tables.iter().filter(|(_, table)| table.league == league.number).filter(|(_, table)| if bot {
        table.members.len() < SIZE && table.ends - now() >= TOO_LATE
    } else {
        table.ends > now() && (1..SIZE).contains(&people(world, table))
    });
    let found = open.max_by_key(|(_, table)| if bot { table.members.len() } else { people(world, table) }).map(|(id, _)| *id);
    let id = found.unwrap_or_else(|| world.tables.keys().last().map_or(1, |last| last + 1));
    if found.is_none() {
        world.tables.insert(id, Table { league: league.number, started: league.started, ends: league.ends, members: vec![] });
    }
    if found.is_none() && !bot {
        gather(world, id, league.season);
    }
    take_seat(world, me, id);
}
const TOO_LATE: f64 = DAY;

/// Sits down at this table. If it is full, the bot closest in rating gives up its seat and looks for another.
fn take_seat(world: &mut World, me: &mut Account, id: u64) {
    let (rating, full) = (me.rating(), world.tables[&id].members.len() >= SIZE);
    let bots = world.tables[&id].members.iter().filter_map(|id| world.accounts.get(id)).filter(|one| full && one.is_bot());
    let polite = bots.min_by_key(|one| (one.rating() - rating).abs()).map(|one| one.id.clone());
    if let Some(bot) = &polite {
        world.with(bot, stand_up);
    }
    let table = world.tables.get_mut(&id).expect("there is a table");
    table.members.push(me.id.clone());
    sit(me, id, table);
    if let Some(bot) = &polite {
        world.with(bot, settle);
    }
}

/// Frees a seat. A table with nobody left is no longer played.
fn stand_up(world: &mut World, me: &mut Account) -> Option<u64> {
    let id = table_of(world, me)?;
    me.league.as_mut().expect("there is a league").table = None;
    let members = &mut world.tables.get_mut(&id).expect("there is a table").members;
    members.retain(|member| *member != me.id);
    if members.is_empty() {
        world.tables.remove(&id);
    }
    Some(id)
}

/// Leaves the table. If people remain there, another bot takes the seat.
pub fn leave(world: &mut World, me: &mut Account) {
    if let Some(id) = stand_up(world, me).filter(|id| world.tables.get(id).is_some_and(|table| people(world, table) > 0)) {
        fill(world, id);
    }
}

/// Moves a bot to this table.
fn invite(world: &mut World, bot: &Id, id: u64) {
    world.with(bot, |world, bot| {
        stand_up(world, bot);
        take_seat(world, bot, id);
    });
}

/// A person's neighbours for a new season: those who have already grown to this league, and new bots for the empty seats.
fn gather(world: &mut World, id: u64, season: i64) {
    let table = world.tables[&id].clone();
    let passed = ((now() - table.started) / (table.ends - table.started)).max(0.0);
    let rows = newcomers(table.league, season as u64, passed);
    // The first table is as it was remembered from the original
    let ready = if season == 1 { vec![] } else { spare_bots(world, table.league) };
    let mut chosen = luck::sample(&ready, rows.len());
    let missing: Vec<usize> = luck::sample(&(0..rows.len()).collect::<Vec<_>>(), rows.len() - chosen.len());
    for n in missing {
        chosen.push(bots::create(world, Some(&rows[n].name), rows[n].rating, rows[n].level, table.league));
    }
    for bot in &chosen {
        invite(world, bot, id);
    }
}

/// Bots of this league that have no people next to them.
fn spare_bots(world: &World, number: i64) -> Vec<Id> {
    let away = |bot: &&Account| table_of(world, bot).is_none_or(|table| people(world, &world.tables[&table]) == 0);
    world.bots().filter(|bot| bot.league_number() == number && bot.rating() >= least(number)).filter(away).map(|bot| bot.id.clone()).collect()
}

/// A bot comes to every empty seat at people's tables.
pub fn fill(world: &mut World, id: u64) {
    while world.tables[&id].members.len() < SIZE {
        let league = world.tables[&id].league;
        let ready = spare_bots(world, league);
        let bot = match luck::pick(&ready).filter(|_| luck::chance(0.6)) {
            Some(bot) => bot.clone(),
            None => {
                let rows = newcomers(league, luck::below(1_000_000) as u64, 0.0);
                let row = &rows[luck::between(10, rows.len() as i64 - 1) as usize];
                bots::create(world, Some(&row.name), row.rating, row.level, league)
            }
        };
        invite(world, &bot, id);
    }
}

/// Transfers to another league. If people sit there, the bot joins them in place of the one closest in rating.
pub fn transfer(world: &mut World, me: &mut Account, number: i64) {
    leave(world, me);
    let rating = me.rating();
    let league = me.league.as_mut().expect("there is a league");
    (league.number, league.from) = (number, rating);
    let friends = world.tables.iter().find(|(_, table)| me.is_bot() && table.league == number && table.ends > now() && people(world, table) > 0).map(|(id, _)| *id);
    match friends {
        Some(id) => take_seat(world, me, id),
        None => join(world, me),
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// One's own table.
pub fn show(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    list(world, me, me)
}

/// The table of the strongest in the last league. It is opened by the league's badge above the standings.
pub fn show_kings(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    let best = strongest(world).filter(|_| me.league_number() < count()).unwrap_or(&*me);
    list(world, me, best)
}
fn strongest(world: &World) -> Option<&Account> {
    world.accounts.values().filter(|one| one.league_number() == count() && table_of(world, one).is_some()).max_by_key(|one| one.league_points())
}

/// The table `owner` sits at: 1 rows, 2 rewards by place (4 cup, 5 "Demotion"), 3 league, 4 the current King of Kings (their name on the throne
/// card), 5 rating for early promotion and the reward for it.
fn list(world: &World, me: &Account, owner: &Account) -> Msg {
    let (number, place) = (owner.league_number(), place(world, owner));
    let mut table = neighbours(world, owner);
    table.insert(place - 1, owner);
    let rows: Vec<Msg> = table.iter().enumerate().map(|(n, one)| msg! {
        1 => short(one), 4 => n + 1, 5 => Maybe((number >= BY_GROWTH).then(|| one.league_points())) }).collect();
    let prizes: Vec<Msg> = prizes(number).iter().map(|row| msg! {
        1 => row.first, 2 => row.last, 3 => msg! { 2 => msg! { 1 => row.gold, 2 => row.orbs } }, 4 => row.step > 0, 5 => row.step < 0 }).collect();
    let mut out = msg! { 1 => rows, 3 => &spec(number).id };
    if let Some(goal) = owner.league_goal(number) {
        out.set(5, msg! { 1 => goal, 2 => prizes[0].sub(3).clone() });
    }
    let king = Some(me).filter(|me| me.honours.contains_key(KING)).or(throne::king(world));
    msg! { answer::LEAGUE => out.with(2, prizes).with(4, Maybe(king.map(short))) }
}

/// A table neighbour's dungeon. It becomes the found one, as after a normal search, but for free.
pub fn rival(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let wanted = ask.sub(39).text(1);
    if !neighbours(world, me).iter().any(|one| one.id == wanted) {
        return msg! { answer::RIVAL => dungeon::lesson_rival() };
    }
    if me.rival.as_ref().is_none_or(|met| met.id != wanted || now() - met.at > raid::FOUND_FOR) {
        meet(world, me, wanted, 0);
    }
    msg! { answer::RIVAL => me.rival.as_ref().map(|met| met_message(world, me, met)).unwrap_or_default() }
}
