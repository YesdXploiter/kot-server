//! One's own home: the dungeon, the editor, moving and skulls.
//!
//! A move leads to a random place. It is chosen when the client first asks to show it, and does not change until the move.
//! A home is stored in the account in full, so that an edit of `homes.json` cannot replace it.

use super::{answer, error, random_traps, ritual, skins, spells, traps, user};
use crate::account::{Account, Layout, Totem};
use crate::msg;
use crate::proto::{Maybe, Msg};
use crate::rules::{castle, dungeon, raid, random_traps::SET as RANDOM, rules, spells::Effect, totem};
use crate::world::World;
use sim::Dungeon;

/// Trap sets to choose between. The very first dungeon has no choice.
pub fn sets(level: i64) -> &'static [i64] {
    if level > 1 { &totem::TRAP_SETS } else { &[1] }
}

/// Whether this set is offered in this dungeon. The random one only from the next move after the first gem in the Treasure Hall.
fn gives(me: &Account, level: i64, set: i64) -> bool {
    let bought = level == me.totem.level && me.trap_sets.contains(&set);
    sets(level).contains(&set) && (set != RANDOM || bought || me.hall.rating > 0 && me.hall.since < level)
}

/// The random set has no home of its own: its traps are placed in the home of the first one.
fn choose(home: &[Dungeon], set: i64) -> &Dungeon {
    home.get((set.max(1) - 1) as usize).or(home.first()).unwrap_or(&rules().lessons.homes[0])
}

/// One's own home before edits in the editor.
pub fn untouched(me: &Account, set: i64) -> &Dungeon {
    choose(&me.home, set)
}

/// How everything in this set stands now and how the owner ran it.
pub fn plan(me: &Account, set: i64) -> (Msg, Vec<i64>) {
    let home = untouched(me, set);
    let way = pauses(home);
    match me.layouts.get(&set) {
        Some(layout) => (dungeon::unpack(&layout.dungeon), if layout.run.is_empty() { way } else { layout.run.clone() }),
        None => (dungeon::message(home), way),
    }
}

/// Difficulty of the current layout. None if the owner placed the traps.
pub fn difficulty(me: &Account) -> Option<f64> {
    me.layouts.get(&me.trap_set).and_then(|layout| layout.difficulty).or_else(|| dungeon::difficulty(&dungeon::parse(&plan(me, me.trap_set).0)))
}

/// The home as a thief will see it, and the owner's route through it.
pub fn current(me: &Account) -> (Msg, Vec<i64>) {
    let (home, way) = plan(me, me.trap_set);
    (skins::dress(me, home), way)
}

pub fn layout(home: &Msg, run: Vec<i64>) -> Layout {
    Layout { dungeon: dungeon::pack(home), run, difficulty: None }
}

fn prepare_next(me: &mut Account) {
    if me.next_home.is_empty() {
        let mut rooms = me.rooms.clone();
        rooms.extend(me.home.first().map(|home| home.room.clone()));
        me.next_home = if me.totem.level == 1 { dungeon::second_home() } else { dungeon::random_home(&rooms) };
    }
}

/// Swaps the offered dungeon for another, for orbs. The client allows this after the last described dungeon.
pub fn skip(me: &mut Account) -> bool {
    let done = me.totem.level >= totem::TOTEMS && !me.next_home.is_empty() && me.pay_orbs(totem::SKIP);
    if done {
        me.rooms.extend(std::mem::take(&mut me.next_home).first().map(|home| home.room.clone()));
        me.skips += 1;
        prepare_next(me);
    }
    done
}

/// Moves into another dungeon. Editor changes stay in the old one.
pub fn settle_in(me: &mut Account, home: Vec<Dungeon>) {
    me.rooms.extend(me.home.first().map(|home| home.room.clone()));
    me.rooms.drain(..me.rooms.len().saturating_sub(dungeon::ROOMS_REMEMBERED));
    me.home = home;
    (me.trap_set, me.trap_sets, me.slots) = (1, vec![1], vec![]);
    me.layouts.clear();
    me.drafts.clear();
    dig_up_skulls(me);
}

/// Moves to the next dungeon if all totem teeth are broken and the builder is free, or changes the trap set.
pub fn move_to(me: &mut Account, level: i64, set: i64, free: bool) -> bool {
    let moving = level == me.totem.level + 1;
    if !(moving && ritual::destroyed(me) && me.ritual.is_none() || level == me.totem.level)
        || !gives(me, level, set) || traps::running(me).next().is_some() {
        return false;
    }
    let owned = !moving && me.trap_sets.contains(&set);
    if !owned && !free && !me.pay(totem::set_price(level, set)) {
        return false;
    }
    if moving {
        prepare_next(me);
        let home = std::mem::take(&mut me.next_home);
        settle_in(me, home);
        (me.totem, me.trap_sets, me.skips) = (Totem::new(level), vec![], 0);
    }
    take_set(me, set);
    true
}

pub fn take_set(me: &mut Account, set: i64) {
    if !me.trap_sets.contains(&set) {
        me.trap_sets.push(set);
        if set == RANDOM {
            random_traps::open(me);
        }
    }
    me.trap_set = set;
}

fn pauses(home: &Dungeon) -> Vec<i64> {
    home.way.iter().map(|pause| i64::from(*pause)).collect()
}

/// The same when the layout was made up by the server.
pub fn arrange(me: &mut Account, home: &Dungeon, difficulty: Option<f64>) {
    rebuild(me, &dungeon::message(home), pauses(home));
    me.layouts.get_mut(&me.trap_set).expect("just placed").difficulty = difficulty;
}

/// Places the traps anew. `run` is how the owner ran the result.
pub fn rebuild(me: &mut Account, home: &Msg, run: Vec<i64>) {
    me.layouts.insert(me.trap_set, layout(home, run));
    me.drafts.remove(&me.trap_set);
    me.count("edits", 1);
}

/// Every death of a thief leaves a skull.
pub fn bury(me: &mut Account, places: &[(i64, i64)]) {
    if places.is_empty() {
        return;
    }
    let price = me.castle_value(castle::SKULLS);
    let skulls = me.skulls.get_or_insert_default();
    skulls.gold += price * places.len() as i64;
    skulls.count += places.len() as i64;
    skulls.places.extend(places);
    skulls.places.drain(..skulls.places.len().saturating_sub(raid::SKULLS_MOST));
}

pub fn dig_up_skulls(me: &mut Account) {
    if let Some(skulls) = me.skulls.take() {
        me.add_gold(skulls.gold);
        me.count("skulls", skulls.count);
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
/// One's own dungeon or the next one to move to: 1 number, 2 true: as thieves see it, false: the editor draft. One record per trap set:
/// 1 the dungeon itself, 2 the run recording, 3 set number. Separately: what came up in the random set.
pub fn show(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let (level, order) = (me.totem.level, ask.sub(29));
    let moving = order.int(1).unwrap_or(level - 1) == level;
    if moving {
        prepare_next(me);
    } else {
        random_traps::prepare(me);
    }
    let shown = level + i64::from(moving);
    let entries: Vec<Msg> = sets(shown).iter().filter(|set| gives(me, shown, **set)).map(|set| {
        let place = choose(if moving { &me.next_home } else { &me.home }, *set);
        let layout = me.layouts.get(set).filter(|_| !moving);
        let draft = me.drafts.get(set).filter(|_| !moving && !order.flag(2));
        let mut home = skins::dress(me, draft.or(layout.map(|layout| &layout.dungeon)).map_or_else(|| dungeon::message(place), |text| dungeon::unpack(text)));
        if let Some(skulls) = me.skulls.as_ref().filter(|_| !moving && *set == me.trap_set) {
            let mut things: Vec<Msg> = home.msgs(1).cloned().collect();
            things.extend(dungeon::skulls(&skulls.places, things.len()));
            home = home.with(1, things).with(2, skulls.gold).with(6, skulls.count);
        }
        // the theft scene needs a run recording: an empty one crashes the client
        let run = layout.map(|layout| layout.run.clone()).filter(|run| !run.is_empty())
            .unwrap_or_else(|| pauses(place));
        msg! { 1 => home, 2 => msg! { 1 => run, 3 => false }, 3 => *set }
    }).collect();
    msg! { answer::MY_DUNGEON => msg! { 1 => entries, 2 => Maybe((!moving && !me.slots.is_empty()).then(|| random_traps::message(me))) } }
}

/// The "Skip" button when looking at the next dungeon. The client deducts the orbs itself and at once asks to show it again.
pub fn skip_next(_: &mut World, me: &mut Account, _: &Msg) -> Msg {
    skip(me);
    super::ok()
}

/// 1 dungeon number, 2 free (the tutorial gives the first move for free), 3 set.
pub fn switch(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(34);
    let level = order.int(1).unwrap_or(0) + 1;
    let gift = order.flag(2) && level == 2 && me.totem.level == 1;
    if move_to(me, level, order.int(3).unwrap_or(0), gift) {
        user::fresh(world, me)
    } else {
        error("cannot move")
    }
}

/// An item was moved in the editor: 1 its number, 2 and 3 position, 4 and 5 where the guard turns, 6 where the cannon points. The home stays
/// as it was until the owner completes the new layout.
pub fn sketch(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let order = ask.sub(30);
    let home = me.drafts.get(&me.trap_set).map_or_else(|| plan(me, me.trap_set).0, |text| dungeon::unpack(text));
    let things: Vec<Msg> = home.msgs(1).cloned().map(|mut thing| {
        if thing.int(4).unwrap_or(0) == order.int(1).unwrap_or(0) && thing.int(1) != Some(dungeon::WALL) {
            [(2, 2), (3, 3), (4, 11), (5, 12), (6, 10)].into_iter().filter_map(|(from, to)| Some((to, order.int(from)?))).for_each(|(field, value)| thing.set(field, value));
        }
        thing
    }).collect();
    me.drafts.insert(me.trap_set, dungeon::pack(&home.with(1, things)));
    super::ok()
}

/// The editor sends the whole dungeon once the owner has run it to the end. Without a door the client crashes, without a totem there is nothing
/// to guard, and other walls, foreign traps or ones placed against the editor rules only come from cheaters: such a dungeon is not saved.
pub fn save(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let edited = ask.sub(10);
    let (place, own) = (dungeon::parse(edited.sub(6)), dungeon::parse(&plan(me, me.trap_set).0));
    let kinds = |place: &Dungeon| -> Vec<i32> {
        let mut kinds: Vec<i32> = place.objects.iter().map(|thing| thing[0]).collect();
        kinds.sort_unstable();
        kinds
    };
    let good = edited.int(1).unwrap_or(0) == me.totem.level - 1 && place.room == own.room && kinds(&place) == kinds(&own) && place.impossible().is_none();
    // Normally the owner runs the home twice. With the spell, the client asks after the first run too, and on refusal waits for the second without
    // the player
    if good && edited.flag(8) && spells::strike(me, Effect::Once).is_none() {
        return msg! { answer::DUNGEON_SAVED => msg! { 1 => false } };
    }
    if good {
        rebuild(me, &dungeon::message(&place), edited.sub(3).ints(1));
    }
    msg! { answer::DUNGEON_SAVED => msg! { 1 => good, 2 => user::info(world, me) } }
}

pub fn collect_skulls(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    dig_up_skulls(me);
    user::fresh(world, me)
}
