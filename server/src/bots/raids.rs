//! Bot raids. Through a person's home the bot really runs (`sim` plays the run in advance), while for a bot's home the outcome is decided
//! by skill, dungeon difficulty and trap damage.

use super::life::{pick_lock, script};
use super::{Deed, orders, strength};
use crate::account::{Account, GemWish, Id, Met, Run, Siege, Stone, Theft, Wish};
use crate::clock::now;
use crate::game::raid::{besiege, closeness, guarded, face, look, lose_gem, odds, passed, purchase_potion, riches, robbed, suffer};
use crate::game::{blessings, feast, gems, guild, home, ritual, rush, skins, spells, theft, throne, tournament, user};
use crate::game::rare::fever;
use crate::luck;
use crate::rules::{bots as spec, castle, dungeon::{self, CRYSTAL}, guild::Bonus, league, raid, skins::Perk, spells::Effect, totem, traps};
use crate::world::World;

/// Finds a rival. It only walks up to a person's door: the raid starts with the first lock pick.
pub fn do_raid(world: &mut World, bot: &mut Account) -> f64 {
    if bot.shield > now() {
        if luck::chance(0.7) {
            return 1.0;
        }
        bot.shield = 0.0; // attacking removes the shield
    }
    blessings::receive(bot);
    fever::play(bot);
    if bot.picks() < 1 {
        return 1.0;
    }
    let Some(victim) = choose(world, bot) else { return 5.0 };
    for _ in 0..*luck::pick(&[0, 0, 0, 1, 1, 2]).unwrap() {
        bot.add_gold(-raid::skip_price(bot.level)); // "Skip" costs gold
    }
    if !world.accounts[&victim].is_bot() {
        return stand_at_door(bot, victim);
    }
    rob_bot(world, bot, &victim, luck::chance(spec::RAIDS_OUTSIDE))
}

fn stand_at_door(bot: &mut Account, house: Id) -> f64 {
    let script = script(bot);
    script.door = Some(house);
    script.todo.insert(0, Deed::Lock);
    luck::uniform(4.0, 25.0)
}

/// A rival for the bot: similar in rating and level, a person among them is like anyone else.
fn choose(world: &World, bot: &Account) -> Option<Id> {
    for person in world.people() {
        let angry = bot.log.iter().rev().take(spec::GRUDGES).any(|entry| entry.thief == person.id && !entry.avenged);
        if luck::chance(spec::RAIDS_ON_PEOPLE * if angry { 6.0 } else { 1.0 }) && orders::can_rob(world, bot, person) {
            return Some(person.id.clone());
        }
    }
    let everyone: Vec<&Account> = world.bots().collect();
    let mine = (bot.rating(), bot.level);
    let far = |other: &Account| closeness(other.rating(), other.level, mine) + luck::uniform(0.0, 1.5) + if ritual::runs(other) { 0.0 } else { 1.5 };
    luck::sample(&everyone, 40).into_iter().filter(|other| !other.peace && world.refusal(other, bot).is_none())
        .map(|other| (far(other), other)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, other)| other.id.clone())
}

/// A run through a bot's home. There is no `difficulty` if a person placed the traps.
fn fight(bot: &Account, met: &Met, difficulty: Option<f64>, potions: Vec<String>) -> Run {
    let whole = dungeon::parse(&dungeon::unpack(&met.dungeon));
    let (skill, difficulty) = (strength::strength(bot), difficulty.unwrap_or(3.0));
    let (home, all) = (guarded(met), trap_kinds(&whole).len().max(1) as f64);
    let kinds = trap_kinds(&home);
    let calmer = potions.iter().any(|potion| potion == totem::DISARM_POTION);
    let mut run = Run { won: true, health: throne::health(bot), potions, ..Run::default() };
    let mut trouble = luck::wait(1.0) * spec::deaths(skill, difficulty) * if calmer { 0.6 } else { 1.0 } * kinds.len() as f64 / all;
    while let Some(kind) = luck::pick(&kinds).filter(|_| run.won && luck::chance(trouble.min(1.0))) {
        trouble -= 1.0;
        let harm = if bot.lucky(castle::HEARTBEAT) { 0 } else { traps::damage(*kind, met.traps.get(kind).copied().unwrap_or(0)) };
        run.health = (run.health - harm).max(0);
        run.deaths.push((0, 0));
        run.won = run.health > 0 && !luck::chance(spec::GIVE_UP);
    }
    let crystals = home.objects.iter().filter(|thing| i64::from(thing[0]) == CRYSTAL).count();
    run.crystals = (0..crystals).filter(|_| luck::chance(0.45)).count() as i64;
    run
}

fn trap_kinds(home: &sim::Dungeon) -> Vec<i64> {
    home.objects.iter().map(|thing| i64::from(thing[0])).filter(|kind| traps::is_trap(*kind)).collect()
}

/// A run through a bot's home to order: the thief keeps trying until it comes out as asked.
pub fn rehearse(bot: &Account, house: &Account, wish: &Wish) -> Run {
    let met = face(bot, house);
    let potions = wish.potions.clone().unwrap_or_default();
    let home = guarded(&met);
    let again = || fight(bot, &met, home::difficulty(house), potions.clone());
    let mut run = again();
    if let Some(deaths) = wish.deaths {
        let least = trap_kinds(&home).iter().map(|kind| traps::damage(*kind, met.traps.get(kind).copied().unwrap_or(0))).min().unwrap_or(0);
        let left = throne::health(bot) - least * deaths as i64;
        run = Run { won: wish.won.unwrap_or(left > 0), health: left.max(0), deaths: vec![(0, 0); deaths], ..run };
    } else if let Some(won) = wish.won {
        run = std::iter::once(run).chain((0..200).map(|_| again())).find(|run| run.won == won)
            .unwrap_or_else(|| Run { won, health: throne::health(bot), potions: potions.clone(), ..Run::default() }); // without traps there is no way to die: the thief just leaves
    }
    run.ticks = (0..=run.deaths.len()).map(|_| luck::between(360, 1020)).collect();
    run
}

/// Now and then a bot drinks a potion from its stock before a raid, and a bot that is free with orbs also buys more.
fn drink(bot: &mut Account) -> Vec<String> {
    if bot.orbs > 3 * totem::POTION_PRICE && luck::chance(script(bot).spender * 0.1) {
        purchase_potion(bot, totem::POTIONS[luck::below(totem::POTIONS.len())].1);
    }
    let potions = fancy(bot);
    spend_potions(bot, &potions);
    potions
}

/// Which potion from the stock the bot decided to drink.
pub fn fancy(bot: &Account) -> Vec<String> {
    let stock: Vec<&String> = bot.potions.iter().filter(|(_, count)| **count > 0).map(|(name, _)| name).collect();
    luck::pick(&stock).filter(|_| luck::chance(spec::POTION)).map(|name| (*name).clone()).into_iter().collect()
}

fn spend_potions(bot: &mut Account, potions: &[String]) {
    for potion in potions {
        bot.potions.get_mut(potion).filter(|count| **count > 0).into_iter().for_each(|count| *count -= 1);
    }
}

/// A raid on a bot. `stranger` - on someone from the big world whom we do not store: they resemble `victim`, but nothing happens to
/// `victim` itself.
fn rob_bot(world: &mut World, bot: &mut Account, victim: &str, stranger: bool) -> f64 {
    let mut met = look(&world.accounts[victim]);
    if stranger {
        let share = luck::uniform(spec::STRANGER_GEM.0, spec::STRANGER_GEM.1);
        met.gems = vec![Stone { socket: 0, value: (league::worth(bot.league_number()) * share) as i64,
                                colour: luck::between(1, 5) }];
    }
    fever::enrich(bot, &mut met);
    let lock = pick_lock(bot, met.door);
    let picks = lock.picks;
    let mut spent = 6.0 + lock.tries as f64 * luck::uniform(2.0, 5.0);
    if !lock.opened {
        return spent;
    }
    let potions = drink(bot);
    let run = fight(bot, &met, world.accounts.get(&met.id).and_then(home::difficulty), potions);
    spent = (spent + (run.deaths.len() + 1) as f64 * luck::uniform(8.0, 25.0)).min(raid::LOCK_LIMIT);
    let loot = loot(bot, &met, &run, picks, GemWish::Luck, guild::percent(world, &bot.id, Bonus::Stolen));
    if !stranger {
        let house = world.edit(victim).expect("there is a dungeon");
        suffer(house, bot, &met, loot.stars, picks, run);
        if let Some((stone, chance)) = loot.gem {
            lose_gem(house, bot, &stone, chance);
            feast::sign(bot, house);
        }
        besiege(house, siege(bot, spent, picks, None, GemWish::Luck));
    }
    spent + luck::uniform(5.0, 120.0)
}

pub fn siege(bot: &Account, seconds: f64, picks: i64, run: Option<Run>, gem: GemWish) -> Siege {
    Siege { thief: bot.id.clone(), name: bot.name.clone(), at: now(), until: now() + seconds, picks, run, gem }
}

pub struct Haul {
    pub stars: i64,
    /// A gem and the chance with which it came up.
    pub gem: Option<(Stone, f64)>,
}

/// What the thief carries off: gold from the chest and, with luck on the roulette, a gem. Same as for a person. `bonus` - percent from the
/// guild.
pub fn loot(bot: &mut Account, met: &Met, run: &Run, picks: i64, wish: GemWish, bonus: i64) -> Haul {
    if !run.won {
        tournament::raided(bot, 0, 0, false);
        return Haul { stars: 0, gem: None };
    }
    let stars = raid::stars(run.health, throne::health(bot));
    let gold = riches(bot, met, stars, &run.potions);
    bot.add_gold(gold);
    user::add_experience(bot, stars * raid::STAR_XP + run.crystals, if run.deaths.is_empty() { picks } else { 0 });
    passed(bot, gold, stars, run.crystals, run.deaths.is_empty(), &run.potions);
    if met.gems.is_empty() || wish == GemWish::Leave {
        return Haul { stars, gem: None };
    }
    let (aim, chance) = odds(bot, met, stars);
    let won = (0..5).any(|spin| {
        let again = |bot: &mut Account| {
            let price = rush::spin_price(bot, spin - 1);
            price <= bot.orbs - 5 && luck::chance(script(bot).spender * 0.6) && bot.pay_orbs(price)
        };
        if spin > 0 && !again(bot) {
            return false;
        }
        let won = wish == GemWish::Take || luck::chance(chance);
        if !won {
            ritual::feed(bot, met.gems[aim].value, spin);
        }
        won
    });
    let gem = won.then(|| met.gems[aim].clone());
    if let Some(stone) = &gem {
        robbed(bot, stone);
        let value = spells::stolen(bot, stone.value, stone.colour, bonus);
        gems::store(bot, value, stone.colour);
    }
    Haul { stars, gem: gem.map(|stone| (stone, chance)) }
}

/// A trip to the thief to get the gem back: the gold from the chest goes to the bot at once. Retrieval is not a real attack: the thief
/// may be online.
fn win_back(world: &World, bot: &mut Account, theft: &Theft, effect: Effect) -> (bool, f64) {
    let Some(thief) = theft.thief.as_ref().and_then(|id| world.accounts.get(id)) else { return (false, 1.0) };
    let met = look(thief);
    let run = fight(bot, &met, home::difficulty(thief), vec![]);
    let stars = if run.won { raid::stars(run.health, throne::health(bot)) } else { 0 };
    bot.add_gold(raid::haul(met.gold, stars, &[], throne::step(bot).gold));
    let door = if effect == Effect::Retrieve { skins::perk(bot, Perk::Return) } else { 0 };
    let extra = throne::step(bot).gem + spells::percent(bot, effect) + door;
    let returned = run.won && luck::chance(raid::steal_chance(raid::STEAL_CHANCE, stars, extra));
    if returned {
        bot.count("returned", 1);
    }
    (returned, 20.0 * (run.deaths.len() + 1) as f64)
}

/// Tries to retrieve a gem for one of the friends or guildmates. Returns how many seconds it took.
pub fn help_a_friend(world: &mut World, bot: &mut Account) -> f64 {
    let Some((owner, stone)) = luck::pick(&theft::to_help(world, bot)).map(|(owner, stone)| (owner.id.clone(), (*stone).clone())) else { return 0.0 };
    let (returned, spent) = win_back(world, bot, &stone, Effect::Help);
    let (bonus, of) = (guild::percent(world, &bot.id, Bonus::Returned), world.banner_of(&bot.id));
    let owner = world.edit(&owner).expect("there is a friend");
    owner.thefts.iter_mut().filter(|one| one.id == stone.id).for_each(|one| one.helpers.push(bot.id.clone()));
    if returned {
        bot.count("saved", 1);
    }
    if returned && theft::give_back(owner, &stone.id, theft::Saver::Friend(bot, of), bonus).is_some() && !owner.is_bot() {
        let (id, text) = (owner.id.clone(), format!("{} retrieved a gem for {}", bot.name, owner.name));
        world.tell(Some(&id), text);
    }
    spent
}

/// Tries to retrieve a stolen gem (there is one attempt) or takes revenge on one of the recent offenders.
pub fn do_avenge(world: &mut World, bot: &mut Account) -> f64 {
    if let Some(theft) = bot.thefts.iter_mut().rev().find(|theft| theft.thief.is_some() && !theft.tried && !theft.returned) {
        theft.tried = true;
        let theft = theft.clone();
        let (returned, spent) = win_back(world, bot, &theft, Effect::Retrieve);
        if returned {
            let value = guild::raise(theft.value, guild::percent(world, &bot.id, Bonus::Returned));
            gems::store(bot, value, theft.colour);
            bot.thefts.iter_mut().filter(|one| one.id == theft.id).for_each(|one| one.returned = true);
        }
        return spent;
    }
    let Some(entry) = bot.log.iter_mut().rev().take(spec::GRUDGES).find(|entry| !entry.avenged && luck::chance(0.3)) else { return 1.0 };
    entry.avenged = true;
    let id = entry.thief.clone();
    let Some(thief) = world.accounts.get(&id) else { return 1.0 };
    if !thief.is_bot() {
        return if orders::can_rob(world, bot, thief) { stand_at_door(bot, id) } else { 4.0 };
    }
    if thief.peace || world.refusal(thief, bot).is_some() { 3.0 } else { rob_bot(world, bot, &id, false) }
}

/// The first lock pick in a person's lock. From this moment they are not let into the game, and if they managed to log in, there is no raid.
pub fn do_lock(world: &mut World, bot: &mut Account) -> f64 {
    let Some(house) = script(bot).door.take().filter(|id| world.accounts.get(id).is_some_and(|one| orders::can_rob(world, bot, one))) else {
        return 3.0;
    };
    let lock = pick_lock(bot, world.accounts[&house].castle_level(castle::LOCK));
    if lock.tries == 0 {
        return 2.0;
    }
    let mut spent = lock.tries as f64 * luck::uniform(2.0, 6.0);
    let mut run = None;
    if lock.opened { // otherwise the lock picks ran out: the home was under attack for a while and that is it
        run = world.prepared.get_mut(&house).and_then(|ready| ready.runs.remove(&bot.id));
        if luck::chance(spec::PAUSE) {
            spent += luck::uniform(300.0, 2400.0); // got distracted in the middle of the raid
        }
        spent += run.as_ref().map_or(0.0, orders::run_time);
        spend_potions(bot, run.as_ref().map_or(&[], |run| &run.potions));
    }
    besiege(world.edit(&house).expect("there is a dungeon"), siege(bot, spent, lock.picks, run, GemWish::Luck));
    spent + luck::uniform(5.0, 20.0)
}
