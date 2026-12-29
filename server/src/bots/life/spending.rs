//! What a bot spends on.

use crate::account::Account;
use crate::clock::{DAY, now};
use crate::game::{architect, bazaar, cards, castle, costumes, daily, feast, gems, home, ritual, shop, skins, stickers, throne, trap_costumes, traps, user};
use crate::guild::Cost;
use crate::luck;
use crate::rules::{architect::ORBS, bazaar::LOTS, bots as spec, cards::CARDS, castle as castles, costumes as wardrobe, rules, skins as looks, stickers as door, trap_costumes as suits};
use super::*;

/// Spends gold and orbs: castle, traps, throne, cells, speed-ups, shield.
pub(super) fn do_spend(bot: &mut Account) -> f64 {
    daily::collect(bot);
    let (builder, spender, shields) = (script(bot).builder, script(bot).spender, script(bot).shields);
    if !luck::chance(builder) {
        return 1.0;
    }
    do_treasure(bot);
    let offers = shop::offers(bot);
    let gift = offers.iter().find(|offer| matches!(offer.goods, shop::Goods::Gift(_)));
    let wish = offers.iter().filter(|offer| offer.orbs().is_some_and(|orbs| orbs <= bot.orbs - 20) && luck::chance(spender * 0.05));
    let ids: Vec<String> = gift.into_iter().chain(wish.take(1)).map(|offer| offer.id.clone()).collect();
    ids.iter().for_each(|id| _ = shop::purchase(bot, id));
    visit_bazaar(bot);
    feast::celebrate(bot);
    if !architect::hired(bot) && bot.orbs >= ORBS + 20 && luck::chance(spender * 0.3) {
        architect::hire(bot);
    }
    if let Some(card) = CARDS.iter().rfind(|card| bot.orbs >= cards::price(bot, card) + 20).filter(|_| bot.cards.is_empty() && luck::chance(spender * 0.2)) {
        cards::buy(bot, card.id);
    }
    let mut wishes: [fn(&mut Account, f64); 3] = [
        |bot, _| for branch in castles::BRANCHES {
            let affordable: Vec<&castles::Upgrade> = rules().castle.branch(branch).iter().filter(|one| castle::affordable(bot, one)).collect();
            if let Some(one) = luck::pick(&affordable) {
                castle::begin(bot, &one.id, false);
            }
        },
        |bot, _| {
            let stand: Vec<i64> = traps::kinds(bot).into_iter()
                .filter(|kind| home::untouched(bot, bot.trap_set).objects.iter().any(|thing| i64::from(thing[0]) == *kind)).collect();
            // A busy builder would prevent moving, and a trap being upgraded does not guard the gems in the totem
            let calm = !ritual::destroyed(bot) && (!ritual::runs(bot) || luck::chance(spec::BUILDS_IN_RITUAL));
            if let Some(kind) = luck::pick(&stand).filter(|_| calm) {
                traps::begin(bot, *kind, false);
            }
        },
        |bot, spender| {
            if bot.orbs > 150 && luck::chance(spender * 0.3) {
                throne::buy(bot, 0, 0, &[(luck::between(1, 2), 1)]);
            }
            throne::create(bot, false);
        },
    ];
    luck::shuffle(&mut wishes);
    wishes.iter().for_each(|wish| wish(bot, spender));
    if luck::chance(spender) && bot.orbs >= 20 {
        let works: Vec<String> = bot.works.iter().map(|work| work.name.clone()).collect();
        let busy: Vec<i64> = traps::running(bot).map(|(kind, _)| kind).collect();
        match (luck::pick(&works).filter(|_| luck::chance(0.5)), luck::pick(&busy)) {
            (Some(id), _) => castle::hurry(bot, id, false),
            (None, Some(kind)) => traps::hurry(bot, *kind, false),
            _ => {}
        }
    }
    if bot.orbs >= 300 && luck::chance(0.5) && bot.gems.len() as i64 >= bot.cell_count() {
        gems::add_cell(bot);
    }
    if shields && bot.orbs >= spec::SHIELD_PRICE + 20 && luck::chance(0.1) && bot.pay_orbs(spec::SHIELD_PRICE) {
        bot.shield = bot.shield.max(now()) + DAY; // durations of several shields add up
    }
    luck::uniform(10.0, 60.0)
}

/// The "Style-O-Thief" machine, buying a costume and trying it on.
pub(super) fn do_style(bot: &mut Account) -> f64 {
    let leaves = bot.artifacts.get(&1).copied().unwrap_or(0).min(wardrobe::MACHINE_MOST);
    if leaves >= 5 {
        (0..luck::between(5, leaves)).for_each(|_| costumes::put_in(bot, 1));
        costumes::pull_lever(bot, false);
    } else if luck::chance(script(bot).spender) {
        let goods: Vec<&str> = rules().costumes.iter().filter(|one| one.price().is_some_and(|price| price <= bot.orbs - 20))
            .filter(|one| !bot.costumes.contains(&one.id)).map(|one| one.id.as_str()).collect();
        if let Some(id) = luck::pick(&goods) {
            costumes::purchase(bot, id);
        }
    }
    for note in bot.parcels.iter().map(|note| note.id.clone()).collect::<Vec<_>>() {
        user::open_parcel(bot, &note);
    }
    if let Some(id) = luck::pick(&bot.costumes).cloned() {
        costumes::put_on(bot, &id);
    }
    decorate(bot);
    repaint(bot);
    dress_trap(bot);
    improve_door(bot);
    luck::uniform(20.0, 90.0)
}

/// Takes almost everything from the Bazaar, and a rich and generous one also swaps an empty place for a new item.
fn visit_bazaar(bot: &mut Account) {
    let swaps = bot.orbs >= 100 && luck::chance(script(bot).spender * 0.2);
    for place in 0..LOTS {
        if luck::chance(spec::CLAIMS) {
            bazaar::claim(bot, place);
        }
    }
    if swaps {
        bazaar::replace(bot, luck::below(LOTS));
    }
}

/// Buys a dungeon skin or switches to another of its own.
fn repaint(bot: &mut Account) {
    if luck::chance(script(bot).spender * 0.5) {
        if let Some(one) = luck::pick(&looks::SKINS).filter(|one| matches!(one.way, looks::Way::Orbs(price) if price <= bot.orbs - 50)) {
            if skins::buy(bot, one.id) {
                skins::wear(bot, one.id);
            }
        }
    }
    if luck::chance(spec::REPAINTS) {
        let own: Vec<&str> = looks::SKINS.iter().filter(|one| skins::owns(bot, one)).map(|one| one.id).collect();
        if let Some(id) = luck::pick(&own) {
            skins::wear(bot, id);
        }
    }
}

/// Buys the improved door for its skin if there are orbs to spare.
fn improve_door(bot: &mut Account) {
    let doors = shop::offers(bot).into_iter().filter(|offer| matches!(offer.goods, shop::Goods::Door(_)) && offer.orbs().is_some_and(|orbs| can_spare(bot, Cost::Orbs(orbs))));
    if let Some(door) = luck::pick(&doors.collect::<Vec<_>>()).filter(|_| luck::chance(script(bot).spender)) {
        shop::purchase(bot, &door.id);
    }
}

/// Dresses up a trap from its home if there are orbs to spare.
fn dress_trap(bot: &mut Account) {
    let stand: Vec<i64> = traps::kinds(bot);
    let fits: Vec<String> = suits::all().filter(|one| stand.contains(&one.trap) && !bot.trap_costumes.worn.contains_key(&one.trap)).map(|one| one.id).collect();
    if let Some(id) = luck::pick(&fits).filter(|_| bot.level >= suits::LEVEL && bot.orbs >= 2 * suits::PRICE && luck::chance(script(bot).spender)) {
        trap_costumes::buy(bot, id);
        trap_costumes::wear(bot, id);
    }
}

/// Whether half of what there is covers the decoration.
fn can_spare(bot: &Account, price: Cost) -> bool {
    match price {
        Cost::Gold(gold) => gold <= bot.gold / 2,
        Cost::Orbs(orbs) => orbs <= bot.orbs / 2,
        Cost::Tears(tears) => tears <= bot.tears / 2,
        Cost::Emeralds(emeralds) => emeralds <= bot.emeralds / 2,
        Cost::Artifact(..) => false,
    }
}

/// Buys a sticker or a place for one and puts on the door whatever is not stuck on yet.
fn decorate(bot: &mut Account) {
    if luck::chance(script(bot).spender * 0.5) && bot.orbs >= 80 {
        if luck::chance(0.5) {
            stickers::buy_slot(bot);
        } else if let Some(one) = luck::pick(&rules().stickers).filter(|one| can_spare(bot, one.price)) {
            stickers::buy(bot, &one.id);
        }
    }
    let own: Vec<String> = bot.stickers.own.keys().cloned().collect();
    let (from, to) = door::SIDES[luck::below(door::SIDES.len())];
    let at = (luck::between(from, to), luck::between(door::ROWS.0, door::ROWS.1));
    if let Some(id) = luck::pick(&own).filter(|id| stickers::put(bot, id, None, at)) {
        stickers::turn(bot, id, at, luck::gauss(0.0, 15.0).clamp(-door::TURN_MOST, door::TURN_MOST));
    }
}
