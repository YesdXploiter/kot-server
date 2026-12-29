//! Bots at the big weekly events. They enter, pay and get loot through the same functions as people. A bot plays Joe and the Vault
//! move by move, and where running is needed, skill and the difficulty of the place decide the outcome.

use super::life::script;
use super::strength;
use crate::account::Account;
use crate::fair::Step;
use crate::game::events::{self, joe, maze, realm, tower, vault};
use crate::luck;
use crate::rules::events::{Event, maze as catacombs, realm as mystic, tower as totem, vault as chests};
use crate::rules::{bots as spec, dungeon, traps::is_trap};

/// Spends tickets while there are any, and a bot that is free with orbs buys one more go. Returns how many seconds it played.
pub fn play(bot: &mut Account) -> f64 {
    let Some(event) = bot.fair.event.filter(|event| events::open(bot, *event)) else { return 1.0 };
    let (price, mut spent) = (event.spec().price, 5.0);
    if bot.fair.tickets < price && generous(bot, price * event.spec().orbs, 0.15) {
        events::buy(bot, event, price - bot.fair.tickets);
    }
    while bot.fair.tickets >= price {
        spent += match event {
            Event::Tower => climb(bot),
            Event::Joe => gamble(bot),
            Event::Vault => steal(bot),
            Event::Maze => flee(bot),
            Event::Realm => brew(bot),
        };
    }
    spent
}

/// Whether it is ready to give that many orbs: it never spends half of what it has.
fn generous(bot: &mut Account, orbs: i64, share: f64) -> bool {
    bot.orbs >= 2 * orbs && luck::chance(script(bot).spender * share)
}

/// How many times it gets caught in a place of this difficulty.
fn slips(bot: &Account, difficulty: f64) -> usize {
    let trouble = luck::wait(1.0) * spec::deaths(strength::strength(bot), difficulty);
    trouble as usize + usize::from(luck::chance(trouble.fract()))
}

/// Living Totem: with each dungeon it is scarier to lose the runes, and a hard one puts it off at once.
fn climb(bot: &mut Account) -> f64 {
    let (fear, mut spent) = (luck::uniform(0.08, 0.35), 20.0);
    if !tower::begin(bot) {
        bot.fair.tower = None; // a run it abandoned
        return spent;
    }
    while let Some((place, floor)) = bot.fair.tower.as_ref().and_then(|run| Some((run.place.clone()?, run.floor))) {
        let kinds: Vec<i64> = place.objects.iter().map(|thing| i64::from(thing[0])).filter(|kind| is_trap(*kind)).collect();
        let difficulty = dungeon::difficulty(&place).unwrap_or(3.0);
        if floor > 0 && (luck::chance(fear) || spec::deaths(strength::strength(bot), difficulty) > 1.0 - fear) {
            break;
        }
        for _ in 0..slips(bot, difficulty) {
            tower::die(bot, luck::pick(&kinds).copied());
        }
        spent += luck::uniform(15.0, 60.0);
        let Some(run) = bot.fair.tower.as_ref().filter(|run| run.health == 0) else {
            tower::pass(bot);
            continue;
        };
        let price = totem::price(&totem::GO_ON, run.revived);
        if !generous(bot, price, 0.5) || !tower::revive(bot) {
            bot.fair.tower = None;
            return spent;
        }
    }
    tower::leave(bot);
    spent
}

/// Joe's game: opens cards at random, and attacks a guard only when there is nothing else to open.
fn gamble(bot: &mut Account) -> f64 {
    let (careful, mut spent) = (luck::between(15, 45), 10.0);
    joe::begin(bot);
    if !joe::shuffled(bot) {
        return spent;
    }
    while let Some(game) = &bot.fair.joe {
        spent += 1.5;
        if game.dead {
            if !generous(bot, 50, 0.3) || !joe::revive(bot) {
                bot.fair.joe = None;
            }
        } else if game.fresh {
            joe::shuffled(bot);
        } else if game.exit && game.health < careful {
            joe::leave(bot);
        } else if !(game.key && luck::chance(0.3) && joe::next(bot)) && !open_card(bot) {
            // only locked cards are left: the table is finished
            if !joe::next(bot) && !joe::leave(bot) {
                bot.fair.joe = None;
            }
        }
    }
    spent
}

fn open_card(bot: &mut Account) -> bool {
    let mut places: Vec<(bool, f64, i64, i64)> = bot.fair.joe.iter().flat_map(|game| &game.cards).map(|card| (card.open, luck::uniform(0.0, 1.0), card.x, card.y)).collect();
    places.sort_by(|one, two| one.0.cmp(&two.0).then(one.1.total_cmp(&two.1)));
    places.into_iter().any(|(_, _, x, y)| joe::touch(bot, x, y).is_some())
}

/// The Vault: after the first green floor, with each chest it is scarier to lose what was collected.
fn steal(bot: &mut Account) -> f64 {
    let (fear, mut spent) = (luck::uniform(0.1, 0.5), 10.0);
    bot.fair.vault = None; // a heist it abandoned
    vault::begin(bot);
    while let Some((step, room, fed)) = bot.fair.vault.as_ref().map(|run| (run.step, run.room, run.fed)) {
        spent += 4.0;
        match step {
            Step::Offer => {
                let open = generous(bot, chests::HIDDEN, 1.0);
                vault::hidden(bot, open);
            }
            Step::Guard => {
                if !generous(bot, chests::feed(fed), 0.7) || !vault::feed_guard(bot) {
                    bot.fair.vault = None;
                }
            }
            Step::Room if room > chests::SPECIAL[0] && !chests::SPECIAL.contains(&room) && luck::chance(fear) => vault::leave(bot),
            Step::Out => bot.fair.vault = None,
            _ => {
                let twice = generous(bot, chests::DOUBLE, 0.5);
                vault::take(bot, twice);
            }
        }
    }
    spent
}

/// Catacombs: from mark to mark while health lasts and losing the skulls is not too scary. Further on the road is longer and harder.
fn flee(bot: &mut Account) -> f64 {
    let (careful, fear, mut spent) = (luck::between(20, 90), luck::uniform(0.04, 0.25), 10.0);
    bot.fair.maze = None; // a run it abandoned
    maze::begin(bot);
    while let Some((mark, health, lay)) = bot.fair.maze.as_ref().map(|run| (run.mark, run.health, run.skulls.concat())) {
        if mark > 0 && (health < careful || luck::chance(fear)) {
            maze::leave(bot);
            break;
        }
        let mut found = [0; 4];
        let share = 0.4 + 0.5 * strength::strength(bot);
        lay.iter().filter(|_| luck::chance(share)).for_each(|(_, kind)| found[*kind as usize - 1] += 1);
        let found: Vec<(i64, i64)> = (1..).zip(found).collect();
        let harm = slips(bot, spec::CATACOMBS.0 + spec::CATACOMBS.1 * mark as f64) as i64 * luck::between(20, 30 + 4 * catacombs::traps(mark));
        spent += luck::uniform(20.0, 40.0);
        if harm < health {
            maze::reach(bot, &found, harm);
            continue;
        }
        maze::die(bot, &found);
        let price = catacombs::revive(bot.fair.maze.as_ref().map_or(0, |run| run.revived));
        if !generous(bot, price, 0.5) || !maze::rise(bot) {
            bot.fair.maze = None;
        }
    }
    spent
}

/// Mystic Realm: the more skilled the thief, the more samples per minute. Whoever dies and does not revive leaves with nothing.
fn brew(bot: &mut Account) -> f64 {
    if !realm::begin(bot) || !realm::run(bot) {
        realm::quit(bot);
        return 5.0;
    }
    let skill = strength::strength(bot);
    let all = realm::samples(bot);
    let count = ((spec::SAMPLES.0 + spec::SAMPLES.1 * skill) * luck::uniform(0.6, 1.4)) as usize;
    let found = luck::sample(&all, count);
    if slips(bot, spec::REALM) > 1 {
        realm::die(bot, &[], mystic::TIME / 2);
        if !generous(bot, mystic::REVIVE[0], 0.5) || !realm::rise(bot) || !realm::run(bot) {
            realm::quit(bot);
            return 45.0;
        }
    }
    realm::finish(bot, &found, mystic::TIME);
    realm::quit(bot);
    80.0
}
