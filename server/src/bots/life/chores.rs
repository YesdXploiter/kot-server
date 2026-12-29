//! Housekeeping: rewards, maze, ritual, Treasure Hall.

use crate::account::{Account, What};
use crate::bots::{Deed, strength};
use crate::game::raid::Report;
use crate::game::rare::festival;
use crate::game::{contracts, guild, hall, home, maze, mines, missions, pass, quests, random_traps, ritual, secret, solo, spells, spinner, stars, throne, user};
use crate::luck;
use crate::rules::{self, bots as spec, dungeon::CRYSTAL, guild::Bonus, hall::{self as treasury, Sphere}, pass as tickets, quests as tasks, random_traps::SET as RANDOM, secret as hidden, solo as levels, spells::SPELLS, spinner as wheel, totem};
use crate::world::World;
use super::*;

/// Pass and contracts: rewards for what was done, and a bot with plenty of orbs takes premium and a boost.
fn do_pass(bot: &mut Account, spender: f64) {
    if bot.orbs > 2 * tickets::PREMIUM && luck::chance(spender * 0.1) {
        pass::buy(bot);
    }
    if bot.pass.premium && bot.orbs > 4 * tickets::BOOST_PRICE && luck::chance(spender * 0.2) {
        pass::boost(bot);
    }
    pass::claim_all(bot);
    contracts::claim_all(bot);
}

/// Collects everything that is ready: ritual reward, parcels, gold, gems from the mines, missions and skulls.
pub(super) fn do_chores(world: &mut World, bot: &mut Account) -> f64 {
    let spender = script(bot).spender;
    for _ in 0..12 {
        let notes: Vec<String> = bot.parcels.iter().map(|note| note.id.clone()).collect();
        if notes.is_empty() && ritual::ready(bot).is_none() {
            break;
        }
        notes.iter().for_each(|note| drop(user::open_parcel(bot, note)));
        user::open_chests(bot);
        ritual::collect(bot, guild::percent(world, &bot.id, Bonus::Ritual));
        settle(world, bot);
    }
    if luck::chance(spender * 0.3) {
        throne::spin_again(bot);
    }
    throne::keep(bot);
    stars::spin(bot);
    if spinner::price(bot) == Some(0) {
        spinner::take(bot, wheel::spin(&wheel::wheel(bot.level)));
    }
    do_pass(bot, spender);
    mines::take_gold(bot, rules::GOLD_MOST);
    home::dig_up_skulls(bot);
    let bonus = guild::percent(world, &bot.id, Bonus::Mined);
    for mine in bot.gem_mines.keys().copied().collect::<Vec<_>>() {
        if bot.orbs > 60 && luck::chance(spender * 0.1) {
            mines::hurry(bot, mine, bonus);
        }
    }
    mines::take_all(bot, bonus);
    bot.parcels.retain(|note| !matches!(note.what, What::Mined { .. }));
    for id in bot.missions.as_ref().map(|missions| missions.ready.clone()).unwrap_or_default() {
        missions::take(bot, &id);
    }
    if quests::opened(bot) {
        for lesson in tasks::LESSONS {
            if !bot.learned(lesson) {
                bot.tutorial.push(lesson);
            }
        }
        quests::look(bot);
        if bot.quests.parts >= tasks::PARTS && !script(bot).todo.contains(&Deed::Maze) {
            script(bot).todo.insert(0, Deed::Maze);
        }
    }
    luck::uniform(10.0, 50.0)
}

/// Goes through the maze: the more skilled the bot, the more stars. The wheel is spun again by a bot that is free with orbs.
pub(super) fn do_maze(bot: &mut Account) -> f64 {
    if !maze::enter(bot) {
        return 1.0;
    }
    let skill = strength::strength(bot);
    maze::finish(bot, 1 + (0..2).filter(|_| luck::chance(spec::MAZE + skill * (1.0 - spec::MAZE))).count() as i64);
    if bot.orbs > 60 && luck::chance(script(bot).spender * 0.3) {
        maze::spin_again(bot);
    }
    maze::close(bot);
    luck::uniform(40.0, 180.0)
}

/// Fills the totem and starts the ritual, and moves when the totem is destroyed.
pub(super) fn do_ritual(world: &mut World, bot: &mut Account) -> f64 {
    let (spender, picky) = (script(bot).spender, script(bot).picky);
    if ritual::runs(bot) {
        if ritual::left(bot).is_some_and(|left| left > 0.0 && left < 1800.0) && luck::chance(spender * 0.4) {
            ritual::hurry(bot, false);
            return do_chores(world, bot);
        }
        grow_secret(world, bot);
        return luck::uniform(3.0, 10.0);
    }
    if ritual::destroyed(bot) {
        if bot.orbs > totem::restore_price(bot.totem.restored) + 60 && luck::chance(spender * 0.3) {
            ritual::restore(bot); // stays where it liked it
            return luck::uniform(5.0, 20.0);
        }
        // Generous ones take the expensive set, and random traps are placed right away
        let sets = [(RANDOM, spender * 0.4), (2, spender), (1, 1.0)];
        let moved = sets.into_iter().any(|(set, wish)| luck::chance(wish) && home::move_to(bot, bot.totem.level + 1, set, false));
        if moved {
            random_traps::build(bot);
        }
        return luck::uniform(20.0, 90.0);
    }
    let cells = bot.cell_count();
    while let Some(socket) = ritual::misfit(bot) {
        let smaller = bot.gems.iter().filter(|gem| gem.slot < cells && ritual::fits(bot, gem)).max_by_key(|gem| gem.value).map(|gem| gem.slot);
        let Some(cell) = bot.free_cell().or(smaller) else { return luck::uniform(3.0, 10.0) };
        ritual::swap(bot, socket, cell);
    }
    let mut stored: Vec<(i64, i64)> = bot.gems.iter().filter(|gem| gem.slot < cells && ritual::fits(bot, gem)).map(|gem| (gem.value, gem.slot)).collect();
    stored.sort_unstable_by(|a, b| b.cmp(a));
    festival::prefer(bot, &mut stored);
    let missing = (bot.totem_spec().sockets - bot.socket_gems().count() as i64).max(0) as usize;
    if stored.len() < missing {
        return luck::uniform(3.0, 10.0); // not enough gems for all sockets yet
    }
    if stored.len() > missing && luck::chance(picky) {
        stored.remove(0); // keeps the best gem safe from thieves
    }
    for (_, slot) in stored.into_iter().take(missing) {
        if let Some(socket) = bot.free_socket() {
            ritual::swap(bot, slot, socket);
        }
    }
    ritual::begin(bot);
    luck::uniform(8.0, 40.0)
}

/// Opens the secret slot if there are orbs to spare, and grows a gem in it for all the Suns there are.
fn grow_secret(world: &World, bot: &mut Account) {
    if bot.orbs >= 2 * hidden::OPENING {
        secret::open(bot);
    }
    let bonus = guild::percent(world, &bot.id, Bonus::Ritual);
    while secret::power(bot, false, bonus) || secret::power(bot, true, bonus) {}
}

/// Hides the best of the spare gems in the Treasure Hall when the storage fills up, opens artifacts and learns spells.
pub(super) fn do_treasure(bot: &mut Account) {
    let room = bot.cell_count() - bot.gems.iter().filter(|gem| gem.slot < bot.cell_count()).count() as i64;
    if room < 3 || luck::chance(script(bot).picky) {
        let mut slots: Vec<(i64, i64)> = bot.gems.iter().filter(|gem| gem.value >= spec::TREASURE).map(|gem| (gem.value, gem.slot)).collect();
        slots.sort_unstable_by(|a, b| b.cmp(a));
        if slots.into_iter().any(|(_, slot)| hall::seal(bot, slot)) && !bot.learned(treasury::LESSON) {
            bot.tutorial.push(treasury::LESSON);
        }
    }
    for sphere in [Sphere::Common, Sphere::Perfect] {
        while hall::open(bot, sphere) {}
    }
    // A level is better than a day: temporary spells and boosts get money only if there is some to spare
    let known: Vec<&str> = SPELLS.iter().filter(|spell| spells::affordable(bot, spell))
        .filter(|spell| spells::day_price(bot, spell).is_none_or(|price| bot.emeralds >= 2 * price)).map(|spell| spell.id).collect();
    if let Some(id) = luck::pick(&known) {
        spells::learn(bot, id);
    }
}

/// Solo level: the next one, or a past one that does not have all the stars yet.
pub(super) fn do_solo(bot: &mut Account) -> f64 {
    let skill = strength::strength(bot);
    let weak: Vec<i64> = bot.solo.iter().filter(|(_, level)| (1..3).contains(&level.stars)).map(|(number, _)| *number).collect();
    let passed = bot.solo.values().filter(|level| level.stars > 0).count() as i64;
    let number = luck::pick(&weak).copied().filter(|_| luck::chance(0.3)).unwrap_or(passed + 1);
    if number > levels::count() {
        return 1.0;
    }
    if !bot.solo.contains_key(&number) {
        let lock = pick_lock(bot, 0);
        if !lock.opened {
            return 4.0 * (lock.tries + 1) as f64;
        }
        solo::enter(bot, number);
    }
    let trouble = number as f64 / levels::count() as f64;
    let deaths = (luck::wait(1.0) * (0.6 + 2.5 * trouble) * (1.5 - skill)) as i64;
    let health = (throne::health(bot) - deaths * 10).max(0);
    let place = levels::place(number, 0, &[]);
    let crystals = place.sub(5).msgs(1).filter(|thing| thing.int(1) == Some(CRYSTAL) && luck::chance(0.7)).filter_map(|thing| thing.int(4));
    let report = Report { won: health > 0, deaths, health, crystals: crystals.collect(), ..Report::default() };
    solo::finish(bot, number, &report);
    luck::uniform(15.0, 40.0) * (deaths + 1) as f64
}
