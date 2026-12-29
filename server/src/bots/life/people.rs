//! Friends and guild.

use crate::account::Account;
use crate::bots::raids;
use crate::game::friends::Bond;
use crate::game::rare::craze;
use crate::game::{friends, guild, raid};
use crate::guild::{Cost, Role};
use crate::luck;
use crate::rules::{bots as spec, guild as guilds, rules};
use crate::world::World;
use super::*;

/// Accepts requests, exchanges tokens, helps retrieve a gem and now and then invites someone similar to be friends.
pub(super) fn do_friends(world: &mut World, bot: &mut Account) -> f64 {
    for id in friends::ids(world, bot, Bond::Asks) {
        friends::invite(world, bot, &id);
    }
    friends::exchange(world, bot);
    if bot.friends.len() < spec::FRIENDS && luck::chance(spec::SOCIABLE) {
        let mine = (bot.rating(), bot.level);
        let others: Vec<&Account> = world.bots().filter(|one| friends::bond(bot, one).is_none()).collect();
        let near = luck::sample(&others, 10).into_iter()
            .min_by(|a, b| raid::closeness(a.rating(), a.level, mine).total_cmp(&raid::closeness(b.rating(), b.level, mine))).map(|one| one.id.clone());
        if let Some(id) = near {
            friends::invite(world, bot, &id);
        }
    }
    luck::uniform(5.0, 30.0) + if luck::chance(spec::HELPS) { raids::help_a_friend(world, bot) } else { 0.0 }
}

/// In a guild the bot donates resources, spends Honor and chats, and if it is the leader, picks a deputy. Without a guild it looks for one.
pub(super) fn do_guild(world: &mut World, bot: &mut Account) -> f64 {
    let Some((_, mine)) = world.guild_of(&bot.id) else {
        let open = guild::advised(world, bot);
        if let Some(name) = luck::pick(&open).filter(|_| luck::chance(spec::JOINS)) {
            guild::join(world, bot, name);
        }
        return luck::uniform(5.0, 40.0);
    };
    if luck::chance(spec::LEAVES) && mine.member(&bot.id).is_some_and(|member| member.role == Role::Member) {
        guild::leave(world, bot);
        return luck::uniform(5.0, 20.0);
    }
    let leads = mine.member(&bot.id).is_some_and(|member| member.role == Role::Leader);
    if leads && !mine.members.iter().any(|member| member.role == Role::Officer) {
        let best = mine.members.iter().filter(|member| member.role == Role::Member).max_by_key(|member| member.given).map(|member| member.id.clone());
        if let Some(id) = best {
            guild::appoint(world, bot, &id, Role::Officer);
        }
    }
    let spender = script(bot).spender;
    craze::play(world, bot, spender);
    for (rarity, share) in [(1, 0.5), (2, 0.25), (3, 0.1)] {
        let dear = match guild::wanted(world, &bot.id, rarity) {
            Some(Cost::Gold(gold)) => gold > bot.gold / 4,
            card => rarity == 1 && card.is_some(), // a guard's eye is needed more for the throne
        };
        if dear {
            guild::discard(world, bot, rarity); // if less is asked for, it will give it another time
        } else if luck::chance(share * spender) {
            guild::donate(world, bot, rarity);
        }
    }
    let affordable: Vec<String> = guilds::arsenal().into_iter().filter(|lot| lot.glory <= bot.glory).map(|lot| lot.id).collect();
    if let Some(id) = luck::pick(&affordable).filter(|_| luck::chance(0.3)) {
        guild::purchase(world, bot, id);
    }
    if luck::chance(spec::TALKS) {
        if let Some(words) = luck::pick(&rules().names.talk) {
            guild::talk(world, bot, words);
        }
    }
    luck::uniform(5.0, 60.0)
}
