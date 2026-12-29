//! Dungeon skins: the list in the editor, buying and choosing. The skin stays on a move.

use super::{answer, stickers::orbs};
use crate::account::Account;
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::skins::{Door, Perk, SKINS, Skin, Way, skin};
use crate::world::World;

// What to do with a skin
const BUY: i64 = 1;
const WEAR: i64 = 2; // and 3 is only show the list
// Reply kind: without it "Skins" in the editor loads forever and does not close
const BOUGHT: i64 = 1;
const LISTED: i64 = 3;
const PARCEL: i64 = 75;

pub fn owns(me: &Account, skin: &Skin) -> bool {
    matches!(skin.way, Way::Level(level) if me.level >= level) || me.skins.iter().any(|own| own == skin.id)
}

pub fn wear(me: &mut Account, id: &str) -> bool {
    let fits = skin(id).is_some_and(|one| owns(me, one));
    if fits {
        me.skin = id.into();
    }
    fits
}

pub fn buy(me: &mut Account, id: &str) -> bool {
    let bought = skin(id).filter(|one| !owns(me, one)).is_some_and(|one| matches!(one.way, Way::Orbs(price) if me.pay_orbs(price)));
    if bought {
        me.skins.push(id.into());
    }
    bought
}

pub fn has_door(me: &Account, id: &str) -> bool {
    me.doors.iter().any(|own| own == id)
}

/// The player's skins for which a door can still be bought.
pub fn bare(me: &Account) -> impl Iterator<Item = (&'static Skin, &'static Door)> {
    SKINS.iter().filter(|one| owns(me, one) && !has_door(me, one.id)).filter_map(|one| Some((one, one.door.as_ref()?)))
}

/// Percent from all bought doors: they work with any skin.
pub fn perk(me: &Account, perk: Perk) -> i64 {
    let doors = SKINS.iter().filter(|one| has_door(me, one.id)).filter_map(|one| one.door.as_ref());
    doors.flat_map(|door| door.perks).filter(|(kind, _)| *kind == perk).map(|(_, percent)| percent).sum()
}

/// The home in the owner's skin: 3 skin, 7 is the door upgraded.
pub fn dress(me: &Account, home: Msg) -> Msg {
    home.with(3, Maybe(skin(&me.skin).map(|one| one.number))).with(7, has_door(me, &me.skin))
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 id, 2 price, 5 already owned, 7 name, 9 from which level it opens, 10 door upgraded, 11 its bonuses {1 kind, 2 share}. While there is no
/// door, we keep quiet about the bonuses: with them the client draws a button to buy for money. The door is sold for orbs by the shop.
fn message(me: &Account, one: &Skin) -> Msg {
    let own = owns(me, one);
    let (price, level) = match one.way {
        Way::Level(level) => (None, Some(level)),
        Way::Orbs(price) => (Some(orbs(price)).filter(|_| !own), None),
        Way::Event => (None, None),
    };
    let door = one.door.as_ref().filter(|_| has_door(me, one.id));
    let perks: Vec<Msg> = door.iter().flat_map(|door| door.perks).map(|(perk, percent)| msg! { 1 => *perk as i64, 2 => *percent as f64 / 100.0 }).collect();
    msg! { 1 => one.id, 2 => Maybe(price), 5 => own, 7 => one.title, 9 => Maybe(level), 10 => has_door(me, one.id), 11 => perks }
}

/// 1 what to do, 2 skin. The client always looks for the current skin in the list. It deducts orbs itself, and puts on what was bought when it
/// receives the parcel. Reply: 1 bought skin, 2 all skins, 3 reply kind, 4 parcels.
pub fn change(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(125);
    let id = order.text(2);
    let bought = order.int(1) == Some(BUY) && buy(me, id);
    if order.int(1) == Some(WEAR) {
        wear(me, id);
    }
    // The game's own code crashes after buying a skin that has a door, so without our fixes these skins are not for sale
    let sold = |one: &Skin| !matches!(one.way, Way::Event) && !(me.stock && one.door.is_some());
    let known = SKINS.iter().filter(|one| sold(one) || owns(me, one) || me.skin == one.id);
    let out = msg! { 2 => known.map(|one| message(me, one)).collect::<Vec<_>>(), 3 => if bought { BOUGHT } else { LISTED } };
    msg! { answer::SKINS => if bought { out.with(1, id).with(4, vec![msg! { 1 => format!("skin-{id}"), 2 => PARCEL }]) } else { out } }
}
