//! The shop: the "Special Offers" tab. The client draws the "Magic Items" tab itself, its purchases are request 20.

use rand::seq::IndexedRandom;

use super::rare::{fever, running};
use super::{answer, architect, bazaar, cards, costumes, events, feast, pass, rush, secret, skins, user};
use crate::account::{Account, Deal, What};
use crate::clock::now;
use crate::luck;
use crate::msg;
use crate::proto::Msg;
use crate::rules::architect::ID as ARCHITECT;
use crate::rules::cards::card;
use crate::rules::events::{BOOSTERS, Event, boost};
use crate::rules::rare::{Rare, fever::SOLD as STICKS_LOT};
use crate::rules::{bazaar::Ware, missions};
use crate::rules::rush::{Rush, booster_tickets};
use crate::rules::shop::{self as spec, DEAL, Offer, Price, Shelf};
pub use crate::rules::shop::Goods;
use crate::world::World;

// Tabs known to the client
const SPECIAL: &str = "SPECIAL";
const BUILDER: &str = "SUBSCRIPTION"; // Architect
const EVENT: &str = "EVENT"; // boosters and wands
const SPHERES: &str = "MAGICSPHERES"; // Treasure Hall artifacts
const ARTIFACTS: &str = "ARTIFACT";
const FEAST: &str = "FEAST"; // and this one it draws using our name and picture
const FREE: i64 = 2;
// What is sold and what it is paid with, by protocol numbers
const PASS: i64 = 37;
const SKIN: i64 = 23;
const STICKS: i64 = 15;
const BOOSTER: i64 = 26;
const POINTS: i64 = 2; // event points
const SOLD: i64 = 62; // parcel kinds
const TRADED: i64 = 97; // for festival souvenirs
const DAILY: i64 = 107;
const FOR_ORBS: i64 = 1;
const WIDE: i64 = 3; // wide card: a narrow one does not show the description
const GIFT: i64 = 1;

/// What is on sale to this player: a taken gift and an already owned shop costume disappear. A newcomer gets nothing until reaching missions,
/// and free items even later.
pub fn offers(me: &Account) -> Vec<Offer> {
    if !me.learned(missions::TOLD) {
        return vec![];
    }
    let dealt = |offer: &Offer| me.deal.id == offer.id;
    let mut all: Vec<Offer> = spec::offers(now(), me.level).into_iter().chain(for_event(me)).chain(feast::offers(me)).chain(skins::bare(me).map(|(skin, door)| spec::door(skin, door, now()))).collect();
    for offer in &mut all {
        let ours = dealt(offer);
        if let Goods::Chance { wares, got, next } = &mut offer.goods {
            if ours {
                got.clone_from(&me.deal.got);
            }
            let left: Vec<usize> = (0..wares.len()).filter(|n| !got.contains(n)).collect();
            *next = left.choose(&mut luck::fixed(&format!("{}{}", me.id, offer.id), got.len() as u64)).copied().unwrap_or(0);
        }
    }
    all.into_iter().filter(|offer| match &offer.goods {
        _ if matches!(offer.price, Price::Free) => me.learned(spec::GIFT_LESSON) && me.gift != offer.id && me.party.gift != offer.id,
        Goods::Costume(one) => !me.costumes.contains(&one.id),
        Goods::Pass => pass::opened(me) && !me.pass.premium,
        Goods::Wares(wares) if wares.iter().any(|ware| matches!(ware, Ware::Suns(_))) => secret::has_slot(me), // there is nowhere to spend them earlier
        Goods::Chance { wares, got, .. } => got.len() < wares.len(),
        _ => !dealt(offer),
    }).collect()
}

/// What is sold while an event runs.
fn for_event(me: &Account) -> Vec<Offer> {
    let booster = events::next_booster(me).map(|(event, step)| {
        let (title, orbs, _) = BOOSTERS[step];
        Offer::new(format!("booster{step}"), title, Goods::Booster(event, step, booster_tickets(rush::runs(me, Rush::Tickets))), Price::Orbs(orbs), (me.fair.starts, me.fair.ends)).cheaper(2 * orbs)
    });
    let sticks = (running(me) == Some(Rare::Fever)).then(|| {
        Offer::new("sticks", "@GOLD_FEVER_3_HELP_TITLE_1", Goods::Sticks(STICKS_LOT.0), Price::Orbs(STICKS_LOT.1), (me.guest.starts, me.guest.ends)).cheaper(2 * STICKS_LOT.1)
    });
    booster.into_iter().chain(sticks).map(|offer| offer.on(Shelf::Event)).collect()
}

/// A purchase. It is credited at once, and only what came up from a "Chanced Bundle" waits in a parcel until the client shows it.
pub fn purchase(me: &mut Account, id: &str) -> bool {
    if id == ARCHITECT {
        return architect::hire(me);
    }
    if card(id).is_some() {
        return cards::buy(me, id);
    }
    let Some(offer) = offers(me).into_iter().find(|offer| offer.id == id) else { return false };
    if let Goods::Pass = offer.goods {
        return pass::buy(me);
    }
    let paid = match offer.price {
        Price::Free => {
            *(if offer.shelf == Shelf::Feast { &mut me.party.gift } else { &mut me.gift }) = offer.id.clone();
            true
        }
        Price::Orbs(orbs) => me.pay_orbs(orbs),
        Price::Coins(coin, count) => feast::pay(me, coin, count),
    };
    if !paid {
        return false;
    }
    if offer.id.starts_with(DEAL) && me.deal.id != offer.id {
        me.deal = Deal { id: offer.id.clone(), got: vec![] };
    }
    match offer.goods {
        Goods::Gift(orbs) => me.orbs += orbs,
        Goods::Wares(wares) => wares.iter().for_each(|ware| bazaar::give(me, ware)),
        Goods::Chance { wares, next, .. } => {
            me.deal.got.push(next);
            me.parcel(format!("{}-{next}", offer.id), What::Lucky { lucky: wares[next].clone(), place: next });
        }
        Goods::Costume(one) => costumes::gain(me, &one.id),
        Goods::Door(skin) => me.doors.push(skin.id.into()),
        Goods::Booster(..) => events::add_booster(me),
        Goods::Sticks(_) => fever::stock(me),
        Goods::Pass => {}
    }
    true
}

fn goods(goods: &Goods) -> Vec<Msg> {
    match goods {
        Goods::Gift(orbs) => vec![bazaar::reward(&Ware::Orbs(*orbs))],
        Goods::Wares(wares) => wares.iter().map(bazaar::reward).collect(),
        Goods::Chance { wares, next, .. } => vec![bazaar::reward(&wares[*next])], // the client takes the reward for the purchase window from here, it is not visible on the card
        Goods::Costume(one) => vec![bazaar::reward(&Ware::Costume(one.id.clone()))],
        Goods::Pass => vec![msg! { 1 => PASS, 2 => 1 }],
        Goods::Door(skin) => vec![msg! { 1 => SKIN, 2 => 1, 18 => skin.id }],
        Goods::Sticks(count) => vec![msg! { 1 => STICKS, 2 => *count }],
        Goods::Booster(event, step, tickets) => {
            let number = match event {
                Event::Tower => 1,
                Event::Maze => 4,
                Event::Joe => 5,
                _ => 6,
            };
            vec![msg! { 1 => BOOSTER, 21 => POINTS, 22 => number, 23 => boost(step + 1) - boost(*step) }, events::ticket_reward(*event, *tickets)]
        }
    }
}

/// 1 id, 2 deadline, 4 what is inside, 5 price {4 orbs or 5 souvenir kind and 6 how many}, 6 text, 7 discount in percent, 12 title, 14 what may
/// come up {2 {1 place, 2 percent, 3 reward, 4 already received}, 3 hide percentages, 4 received ones do not come up}, 16 which window opens,
/// 24 = 1: a free gift with its own button.
/// The client hides an expired offer.
pub fn message(me: &Account, offer: &Offer) -> Msg {
    // Only words speak of the door: it has no picture of its own in the shop. And when there are not enough souvenirs the client says nothing,
    // so we write how many there are
    let (title, about) = match &offer.goods {
        Goods::Wares(_) | Goods::Costume(_) if let Price::Coins(coin, count) = offer.price => (offer.title.into(), feast::have(me, coin, count)),
        Goods::Door(skin) => (format!("Door: {}", offer.title), format!("A new door for this skin.\nThe bonuses last forever, with any skin:\n{}", skin.door.iter().flat_map(|door| door.perks).map(|(perk, percent)| format!("+{percent} % {}", perk.title())).collect::<Vec<_>>().join("\n"))),
        _ => (offer.title.into(), String::new()),
    };
    let mut out = msg! { 1 => &offer.id, 2 => user::timer(now() - offer.from, offer.until - offer.from, 3600.0),
        4 => msg! { 1 => false, 2 => goods(&offer.goods) }, 6 => about, 12 => title, 16 => 1, 26 => false };
    match offer.price {
        Price::Free => out.set(24, GIFT),
        Price::Orbs(orbs) => out.set(5, msg! { 1 => FOR_ORBS, 4 => orbs }),
        Price::Coins(coin, count) => out = out.with(5, msg! { 5 => coin + 1, 6 => count }).with(17, WIDE),
    }
    if let Some(cut) = offer.cut() {
        out.set(7, cut.to_string());
    }
    if let Goods::Chance { wares, got, .. } = &offer.goods {
        let chance = 100 / (wares.len() - got.len()).max(1);
        let some: Vec<Msg> = wares.iter().enumerate().map(|(n, ware)| msg! { 1 => n, 2 => if got.contains(&n) { 0 } else { chance }, 3 => bazaar::reward(ware), 4 => got.contains(&n) }).collect();
        out.set(14, msg! { 2 => some, 3 => false, 4 => true });
    }
    out
}

/// Shop tabs: 1 id, 2 name, 3 picture address (the client knows its own tabs itself), 4 offers, 5 order, 6 the "Free" mark.
/// The client hides an empty events tab.
pub fn tabs(world: &World, me: &Account, offers: &[Offer]) -> Vec<Msg> {
    let tab = |id: &str, title: &str, picture: &str, shelf: Option<Shelf>, place: i64| {
        let goods = || offers.iter().filter(move |offer| Some(offer.shelf) == shelf);
        let free = goods().any(|offer| matches!(offer.price, Price::Free));
        msg! { 1 => id, 2 => title, 3 => picture, 4 => goods().map(|offer| message(me, offer)).collect::<Vec<_>>(), 5 => place, 6 => free.then_some(FREE).into_iter().collect::<Vec<_>>() }
    };
    let mut tabs = vec![tab(SPECIAL, "", "", Some(Shelf::Main), 1), tab(BUILDER, "", "", None, 2), tab(ARTIFACTS, "", "", None, 3), tab(SPHERES, "", "", None, 4)];
    if offers.iter().any(|offer| offer.shelf == Shelf::Event) {
        tabs.push(tab(EVENT, "", "", Some(Shelf::Event), 5));
    }
    if let Some((title, picture)) = feast::tab(world, me) {
        tabs.push(tab(FEAST, title, &picture, Some(Shelf::Feast), 6));
    }
    tabs
}

// --- requests --------------------------------------------------------------------------------------------------------
/// The client has already deducted the price itself. On a "sold" parcel it opens the purchase window right in the shop, and only then takes the
/// rest. The number is new every time: the client skips ones it has seen.
pub fn buy(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let wanted = ask.sub(104).text(1);
    let offer = offers(me).into_iter().find(|offer| offer.id == wanted);
    if !purchase(me, wanted) {
        return msg! { answer::PARCELS => Msg::default() };
    }
    me.count("purchases", 1);
    let sold = offer.map(|offer| msg! { 1 => format!("sold-{}", me.counts["purchases"]),
        2 => if matches!(offer.price, Price::Coins(..)) { TRADED } else { SOLD }, 31 => msg! { 1 => true, 2 => goods(&offer.goods) } });
    let lucky = me.parcels.iter().filter(|note| matches!(note.what, What::Lucky { .. })).map(user::parcel);
    msg! { answer::PARCELS => msg! { 1 => sold.into_iter().chain(lucky).collect::<Vec<_>>() }, answer::FRESH => true }
}

/// Free gift: 1 offer, 2 tab. The parcel in the reply is needed only for the "Your reward" window.
pub fn take_gift(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let gift = offers(me).into_iter().find(|offer| offer.id == ask.sub(151).text(1) && matches!(offer.price, Price::Free));
    let shown = gift.filter(|gift| purchase(me, &gift.id)).map(|gift| {
        let note = msg! { 1 => &gift.id, 2 => DAILY };
        // The client expects orbs in the old field, souvenirs in the new one
        if let Goods::Gift(orbs) = gift.goods { note.with(3, vec![user::letter(&[Ware::Orbs(orbs)]).0]) } else { note.with(31, msg! { 1 => true, 2 => goods(&gift.goods) }) }
    });
    msg! { answer::USER => user::info(world, me).with(user::PARCELS, shown.into_iter().collect::<Vec<_>>()) }
}
