//! The totem and the ritual.
//!
//! When the time is up, the client sees a parcel with the reward, but the gem changes and the tooth breaks only once "Collect" is pressed.

use super::rare::festival;
use super::{answer, guild, hall, rush, secret, spells, throne, user};
use crate::account::{Account, Gem, Ritual, Spun, What};
use crate::clock::now;
use crate::msg;
use crate::proto::Msg;
use crate::rules::{castle::TEETH, rush::Cut, spells::Effect, totem as spec};
use crate::world::World;

pub fn runs(me: &Account) -> bool {
    me.ritual.as_ref().is_some_and(|ritual| ritual.started.is_some())
}

/// How many seconds are left. `None`: there is no ritual.
pub fn left(me: &Account) -> Option<f64> {
    let ritual = me.ritual.as_ref()?;
    Some(ritual.started.map_or(ritual.length - ritual.paused, |started| (started + ritual.length - now()).max(0.0)))
}

/// How many seconds the next ritual will take.
pub fn length(me: &Account) -> f64 {
    (if me.rituals == 0 { spec::FIRST_RITUAL } else { me.totem_spec().minutes * 60 }) as f64
}

pub fn destroyed(me: &Account) -> bool {
    me.totem.broken.len() as i64 >= me.totem_spec().teeth
}

pub fn fits(me: &Account, gem: &Gem) -> bool {
    me.totem_spec().takes(gem.value, me.level)
}

/// The socket with a gem too large for the ritual: a new gem stays in the totem when storage is full.
pub fn misfit(me: &Account) -> Option<i64> {
    me.socket_gems().find(|gem| !fits(me, gem)).map(|gem| gem.slot)
}

/// Why the ritual cannot be started now.
pub fn obstacle(me: &Account) -> Option<&'static str> {
    if runs(me) {
        Some("A ritual is already on")
    } else if destroyed(me) {
        Some("The totem is destroyed, it is time to move")
    } else if me.free_socket().is_some() {
        Some("Not all totem sockets are filled")
    } else if misfit(me).is_some() {
        Some("A gem in the totem is too big for a ritual")
    } else {
        None
    }
}

/// Starts a ritual; one interrupted by a theft continues from the same point.
pub fn begin(me: &mut Account) -> bool {
    if obstacle(me).is_some() {
        return false;
    }
    let ritual = me.ritual.take().unwrap_or_else(|| Ritual { length: length(me), spares: me.lucky(TEETH), begun: now(), ..Ritual::default() });
    me.ritual = Some(Ritual { started: Some(now() - ritual.paused), paused: 0.0, held: vec![], ..ritual });
    true
}

pub fn finish_now(me: &mut Account) {
    if let Some(ritual) = &mut me.ritual {
        (ritual.started, ritual.paused) = (Some(now() - ritual.length), 0.0);
        ritual.held.clear();
    }
}

/// Brings the end of the running ritual closer.
pub fn rush(me: &mut Account, seconds: f64) {
    if let Some(started) = me.ritual.as_mut().and_then(|ritual| ritual.started.as_mut()) {
        *started -= seconds;
    }
}

/// A theft roulette miss for a gem with rating `value`: the running ritual gets a part of it, more with each respin.
pub fn feed(me: &mut Account, value: i64, respins: i64) {
    if runs(me) && left(me) != Some(0.0) {
        let before = if respins > 0 { spec::miss_worth(value, respins - 1) } else { 0 };
        me.ritual.as_mut().expect("a ritual is on").extra += spec::miss_worth(value, respins) - before;
    }
}

/// Whether the gem in this slot takes part in the ritual that is running or interrupted by a theft.
pub fn holds(me: &Account, slot: i64) -> bool {
    let socket = slot - me.cell_count();
    socket >= 0 && me.ritual.as_ref().is_some_and(|ritual| ritual.started.is_some() || ritual.held.contains(&socket))
}

/// A theft stops the ritual; the stolen gem is no longer in the totem. If the time is up, a minute is left: so that there is something to
/// finish.
pub fn pause(me: &mut Account) {
    if let (true, Some(left)) = (runs(me), left(me)) {
        let cells = me.cell_count();
        let held = me.socket_gems().map(|gem| gem.slot - cells).collect();
        me.ritual = me.ritual.take().map(|ritual| Ritual { started: None, paused: ritual.length - left.max(60.0), held, ..ritual });
    }
}

/// The gem that will come out of the totem, and a potion with it: there is one only if all gems are of one colour.
/// The colour is given by the gem inserted last: the client counts it this way too when it shows the reward before the start. `bonus` is
/// percent from the guild.
pub fn reward(me: &Account, bonus: i64) -> Option<(Gem, Option<&'static str>)> {
    let burning: Vec<&Gem> = me.socket_gems().collect();
    let last = *burning.last()?;
    let cells = me.cell_count();
    // Storage is full: the gem will stay in the socket
    let slot = (0..cells + burning.len() as i64).find(|slot| !me.gems.iter().any(|gem| gem.slot == *slot && gem.slot < cells))?;
    let value = (burning.iter().map(|gem| gem.value).sum::<i64>() as f64 * me.totem_spec().bonus) as i64;
    let value = guild::raise(value, bonus + spells::wizards(me, last.colour)) + me.ritual.as_ref().map_or(0, |ritual| ritual.extra) + festival::bonus(me);
    let same = burning.iter().all(|gem| gem.colour == last.colour);
    Some((Gem { slot, value, colour: last.colour }, if same { spec::potion_of(last.colour) } else { None }))
}

/// A finished ritual: parcel name, which tooth's turn it is to break and whether it will not survive.
pub struct Ready {
    pub id: String,
    pub tooth: i64,
    pub spared: bool,
}

pub fn ready(me: &Account) -> Option<Ready> {
    let ritual = me.ritual.as_ref().filter(|_| runs(me) && left(me) == Some(0.0) && me.socket_gems().next().is_some())?;
    Some(Ready { id: format!("ritual{}", me.rituals + 1), tooth: spec::next_tooth(me.totem_spec().teeth, &me.totem.broken), spared: ritual.spares })
}

/// Takes the reward: the burnt gems and the new one.
pub fn collect(me: &mut Account, bonus: i64) -> Option<(Vec<Gem>, Gem)> {
    let ready = ready(me)?;
    let (won, potion) = reward(me, bonus)?;
    let secret = secret::harvest(me, bonus);
    me.guest.won += festival::bonus(me);
    let burnt: Vec<Gem> = me.socket_gems().cloned().collect();
    me.totem.broken.extend((!ready.spared).then_some(ready.tooth));
    me.totem.free = destroyed(me) && spells::strike(me, Effect::Revive).is_some();
    me.emeralds += hall::emeralds(me, won.value);
    me.gems.retain(|gem| !burnt.contains(gem));
    me.gems.push(won.clone());
    if let Some(name) = potion {
        *me.potions.entry(name.into()).or_default() += 1;
    }
    me.rituals += 1;
    if let Some(secret) = secret {
        me.parcel(format!("secret{}", me.rituals), What::Secret { secret });
    }
    me.count("ritual rating", won.value);
    me.count("pairs", i64::from(burnt.len() >= 2));
    me.ritual = None;
    throne::keep(me);
    if me.totem.level > 1 { // the first dungeon has no wheel
        let more = spells::strike(me, Effect::Items).map_or(0, |more| more as i64);
        me.artifact = Some(Spun { kind: spec::spin_artifact(me.totem.level), count: 1 + more, spins: 0 });
    }
    Some((burnt, won))
}

/// Swaps the contents of two slots. A gem too large cannot be put into the totem. Touching a ritual gem cancels the ritual: the client has
/// already asked about that. A finished one cannot be cancelled this way, its gems await the reward.
pub fn swap(me: &mut Account, source: i64, target: i64) -> bool {
    let cells = me.cell_count();
    let slots = 0..cells + me.totem_spec().sockets;
    if !slots.contains(&source) || !slots.contains(&target) {
        return false;
    }
    let enters = |from: i64, to: i64| from < cells && to >= cells && me.gems.iter().any(|gem| gem.slot == from && !fits(me, gem));
    if enters(source, target) || enters(target, source) {
        return false;
    }
    if holds(me, source) || holds(me, target) {
        if ready(me).is_some() {
            return false;
        }
        me.ritual = None;
    }
    for gem in &mut me.gems {
        gem.slot = if gem.slot == source { target } else if gem.slot == target { source } else { gem.slot };
    }
    // A gem that got into a socket becomes the last one, even if it was picked up and put back in the same place
    let socket = if target >= cells { target } else { source };
    if let Some(place) = me.gems.iter().position(|gem| gem.slot == socket && socket >= cells) {
        let gem = me.gems.remove(place);
        me.gems.push(gem);
    }
    true
}

/// Restores all teeth of a destroyed totem: one can stay in the same dungeon.
pub fn restore(me: &mut Account) -> bool {
    let price = if me.totem.free { 0 } else { spec::restore_price(me.totem.restored) };
    let done = destroyed(me) && me.ritual.is_none() && me.pay_orbs(price);
    if done {
        me.totem.free = false;
        me.totem.broken.clear();
        me.totem.restored += 1;
    }
    done
}

pub fn hurry(me: &mut Account, free: bool) -> bool {
    let Some(left) = left(me).filter(|left| runs(me) && *left > 0.0) else { return false };
    let paid = me.pay_orbs(if free { 0 } else { rush::speed_up_price(me, Cut::Ritual, left) });
    if paid {
        finish_now(me);
    }
    paid
}

// --- requests --------------------------------------------------------------------------------------------------------
pub fn progress(me: &Account) -> Msg {
    match (&me.ritual, left(me)) {
        (Some(ritual), Some(left)) => user::timer(ritual.length - left, ritual.length, if runs(me) { 3600.0 } else { 0.0 }),
        _ => user::timer(0.0, length(me), 0.0), // the length is needed before the start too: from zero the whole bar is grey
    }
}

/// 1 dungeon number from zero, 2 destroyed, 4 broken teeth, 5 can be restored for free, 6 how many wheel items the spell gave beyond one
/// ("x2"),
/// 7 how much rating the Color Festival will add. Without 9 and 10 the client does not accept the reply, but their meaning is not yet known.
pub fn totem(me: &Account) -> Msg {
    let more = me.artifact.as_ref().map_or(0, |spun| (spun.count - 1).max(0));
    msg! { 1 => me.totem.level - 1, 2 => destroyed(me), 4 => me.totem.broken.clone(), 5 => me.totem.free, 6 => more, 7 => festival::bonus(me), 9 => false, 10 => false }
}

pub fn move_gem(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(36);
    swap(me, order.int(1).unwrap_or(0), order.int(2).unwrap_or(0));
    msg! { answer::TOTEM => totem(me) }
}

pub fn start(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    begin(me);
    msg! { answer::RITUAL => msg! { 1 => progress(me), 2 => user::in_totem(me) } }
}

pub fn restore_totem(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    restore(me);
    user::fresh(world, me)
}

pub fn speed_up(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let free = ask.sub(52).flag(1) && me.rituals < spec::FREE_SPEED_UPS; // this is how the tutorial asks, beyond that it cannot be trusted
    hurry(me, free);
    user::fresh(world, me)
}
