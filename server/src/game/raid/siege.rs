//! Siege: a dungeon is locked while a thief is in it.

use crate::account::{Account, GemWish, Id, Kept, Raid, Run, Siege, Target};
use crate::bots;
use crate::clock::now;
use crate::game::{feast, guild};
use crate::rules::guild::Bonus;
use crate::rules::raid::*;
use crate::world::World;
use super::*;

pub fn begin(me: &mut Account, target: Target, free: bool) {
    me.raid = Some(Raid { target, free, opened: now(), locked: None, picks: 0, tries: 0, potions: vec![], off: vec![], spins: 0, loot: None, gem: None, cards: vec![], kept: Kept::default() });
}

/// The first lock pick in another's lock. `false`: the owner has already entered the game or hidden behind a shield.
pub(super) fn lock_door(world: &mut World, me: &mut Account) -> bool {
    let Some(Raid { target: Target::Rival(met), locked, .. }) = &me.raid else { return true };
    if locked.is_some() {
        return true;
    }
    let house = met.id.clone();
    if world.accounts.get(&house).is_none_or(|house| world.refusal(house, me).is_some()) {
        return false;
    }
    let siege = Siege { thief: me.id.clone(), name: me.name.clone(), at: now(), until: now() + LOCK_LIMIT, picks: 0, run: None, gem: GemWish::Luck };
    besiege(world.edit(&house).expect("there is a dungeon"), siege);
    me.raid.as_mut().expect("a raid is on").locked = Some(now());
    true
}

/// The dungeon is locked. The owner has to log in again: everything of theirs could have changed.
pub fn besiege(house: &mut Account, siege: Siege) {
    house.relogin = true;
    house.siege = Some(siege);
}

/// The thief finished or abandoned the raid: the dungeon is open again.
pub fn leave(world: &mut World, me: &Account) {
    let held: Vec<Id> = world.accounts.values().filter(|one| one.siege.as_ref().is_some_and(|siege| siege.thief == me.id))
        .map(|one| one.id.clone()).collect();
    for id in held {
        world.edit(&id).expect("there is a dungeon").siege = None;
    }
}

/// Walked away from a locked lock: never got inside, and the dungeon is open at once.
pub fn walk_away(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    me.raid.take_if(|raid| raid.loot.is_none());
    leave(world, me);
    ok()
}

/// Left the dungeon and is not spinning the wheel any more.
pub fn walk_out(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    if !is_busy(me) {
        leave(world, me);
    }
    ok()
}

/// Started a raid and vanished along with the game: for the owner it is a failed attack.
pub fn abandon(world: &mut World, me: &mut Account) {
    if let Some(raid) = me.raid.take_if(|raid| matches!(raid.target, Target::Rival(_))) {
        let ours = |house: &&mut Account| house.siege.as_ref().is_some_and(|siege| siege.thief == me.id);
        if let (Target::Rival(met), None) = (&raid.target, &raid.loot) {
            world.edit(&met.id).filter(ours).into_iter().for_each(|house| unfinished(house, me, &raid));
        }
    }
    leave(world, me);
}

fn unfinished(house: &mut Account, thief: &Account, raid: &Raid) {
    if let Target::Rival(met) = &raid.target {
        suffer(house, thief, met, 0, raid.picks, Run { potions: raid.potions.clone(), off: raid.off.clone(), ..Run::default() });
    }
}

/// Whether a run is in progress: in another's dungeon, on a single-player level or for a stolen gem.
pub fn is_busy(me: &Account) -> bool {
    me.raid.as_ref().is_some_and(|raid| raid.loot.is_none() && now() - raid.opened < LOCK_LIMIT)
}

/// Whether some person is standing at the door of this dungeon, not having touched the lock yet.
pub fn at_the_door(world: &World, house: &str) -> bool {
    world.people().filter(|one| world.online(one)).filter_map(|one| one.raid.as_ref()).any(|raid| {
        matches!(&raid.target, Target::Rival(met) if met.id == house)
            && raid.locked.is_none() && raid.loot.is_none() && (0.0..60.0).contains(&(now() - raid.opened))
    })
}

/// A human thief is thrown out of the dungeon. Returns the raid they did not finish.
pub fn throw_out(world: &mut World, thief: &str, house: &str) -> Option<Raid> {
    let inside = |raid: &mut Raid| raid.loot.is_none() && matches!(&raid.target, Target::Rival(met) if met.id == house);
    let thief = world.edit(thief)?;
    let raid = thief.raid.take_if(inside)?;
    thief.relogin = true;
    let id = thief.id.clone();
    world.kick(&id);
    Some(raid)
}

/// The owner is logging in. `false`: the dungeon is still being robbed.
pub fn knock(world: &mut World, me: &mut Account) -> bool {
    let Some(siege) = &me.siege else { return true };
    if now() < siege.until.min(siege.at + LOCK_LIMIT) {
        return false;
    }
    let broken = now() < siege.until; // the thief did not make it in time
    finish_siege(world, me, broken);
    true
}

/// The end of a raid on this dungeon. Loot to a bot thief, skulls and a log entry to the owner. A human finishes their run themselves.
pub fn finish_siege(world: &mut World, me: &mut Account, broken: bool) {
    let Some(siege) = me.siege.take() else { return };
    let Some(run) = siege.run else {
        let raid = throw_out(world, &siege.thief, &me.id);
        return raid.into_iter().for_each(|raid| unfinished(me, &world.accounts[&siege.thief], &raid));
    };
    let met = look(me);
    let thief = siege.thief.clone();
    world.with(&thief, |world, bot| {
        let run = Run { won: run.won && !broken, ..run };
        let loot = bots::raids::loot(bot, &met, &run, siege.picks, siege.gem, guild::percent(world, &bot.id, Bonus::Stolen));
        suffer(me, bot, &met, loot.stars, siege.picks, run);
        if let Some((stone, chance)) = loot.gem {
            lose_gem(me, bot, &stone, chance);
            feast::sign(bot, me);
        }
    });
}
