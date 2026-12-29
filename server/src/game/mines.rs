//! The home gold mine and the gem mines on the maps.

use super::{gems, guild, ok, rush, solo, spells, user};
use crate::account::{Account, Gem, GemMine, Stock, What};
use crate::clock::now;
use crate::msg;
use crate::proto::Msg;
use crate::rules::solo::{MINES, Mine, mine};
use crate::rules::{castle, dungeon, guild::Bonus, rush::Rush, spells::Effect, totem};
use crate::world::World;

const GOLD_MINE: i64 = 1; // number of the home mine

/// Takes gold from the mine, but no more than has accumulated.
pub fn take_gold(me: &mut Account, asked: i64) {
    let stored = me.mine_gold();
    let taken = asked.clamp(0, stored as i64);
    if taken > 0 {
        me.add_gold(taken);
        me.mine = Stock { left: stored - taken as f64, at: now() };
    }
}

fn dig(me: &mut Account, mine: &Mine) {
    let (value, colour) = mine.gem(me.level);
    me.gem_mines.insert(mine.number, GemMine { started: now(), length: mine.hours * 3600.0, value, colour });
}

/// Starts the gem mines: there is one on every map of single-player levels, and only those work that the thief has reached and grown into.
pub fn start_new(me: &mut Account) {
    let (found, level) = (1 + solo::map(me), me.level);
    me.gem_mines.retain(|number, _| *number <= found);
    for mine in MINES.iter().filter(|mine| mine.number <= found && level >= mine.level) {
        if !me.gem_mines.contains_key(&mine.number) {
            dig(me, mine);
        }
    }
}

/// Ready mines. The phone's clock counts whole seconds and may run a little fast.
fn ready(me: &Account) -> Vec<&'static Mine> {
    MINES.iter().filter(|mine| me.gem_mines.get(&mine.number).is_some_and(|work| work.started + work.length <= now() + 2.0)).collect()
}

/// The gem goes to storage, the mine starts on the next at once. No room: the gem waits in the mine. `bonus` is percent from the guild.
fn take(me: &mut Account, mine: &Mine, bonus: i64) {
    let (Some(slot), Some(work)) = (me.free_cell(), me.gem_mines.get(&mine.number).cloned()) else { return };
    let gem = Gem { slot, value: guild::raise(work.value, bonus + spells::percent(me, Effect::Mines)), colour: work.colour };
    me.gems.push(gem.clone());
    me.mined += 1;
    me.parcel(format!("mine{}", me.mined), What::Mined { mined: vec![gem], all: false });
    dig(me, mine);
}

/// Collects all ready ones. If there is not enough room, the weakest gems are sold: the client warns about that beforehand.
pub fn take_all(me: &mut Account, bonus: i64) {
    let ready = ready(me);
    if ready.is_empty() {
        return;
    }
    let cells = me.cell_count();
    let works: Vec<GemMine> = ready.iter().map(|mine| me.gem_mines[&mine.number].clone()).collect();
    let mut fresh: Vec<Gem> = works.into_iter()
        .map(|work| Gem { slot: -1, value: guild::raise(work.value, bonus + spells::percent(me, Effect::Mines)), colour: work.colour }).collect();
    let mut stored: Vec<Gem> = me.gems.iter().filter(|gem| gem.slot < cells).chain(&fresh).cloned().collect();
    stored.sort_by_key(|gem| gem.value);
    for weak in &stored[..stored.len().saturating_sub(cells as usize)] {
        let list = if weak.slot < 0 { &mut fresh } else { &mut me.gems };
        list.remove(list.iter().position(|gem| gem == weak).expect("the gem was here a moment ago"));
        me.add_gold(gems::sell_price(weak.value));
    }
    for gem in &mut fresh {
        gem.slot = me.free_cell().expect("the place is free now");
        me.gems.push(gem.clone());
    }
    me.mined += ready.len() as i64;
    me.parcel(format!("mines{}", me.mined), What::Mined { mined: fresh, all: true });
    for mine in ready {
        dig(me, mine);
    }
}

/// Speeds up a mine for orbs. The client promises a gem "right now", so the mine hands it over at once.
pub fn hurry(me: &mut Account, number: i64, bonus: i64) {
    let (Some(mine), Some(work)) = (mine(number), me.gem_mines.get(&number).cloned()) else { return };
    if me.pay_orbs(totem::speed_up_price(work.started + work.length - now(), totem::ORBS_PER_HOUR)) {
        me.gem_mines.insert(number, GemMine { started: work.started.min(now() - work.length), ..work });
        take(me, mine, bonus);
    }
}

// --- requests --------------------------------------------------------------------------------------------------------
pub fn gold(me: &Account) -> Msg {
    msg! { 1 => GOLD_MINE, 3 => msg! { 1 => me.mine_gold(), 2 => me.castle_value(castle::MINE_SIZE), 3 => me.castle_value(castle::MINE_SPEED) * rush::times(me, Rush::Mine) } }
}

/// Timers and gems of working mines. Closed ones are not here: the client learns about them from the level in the settings.
pub fn list(me: &Account) -> (Vec<Msg>, Vec<Msg>) {
    me.gem_mines.iter().map(|(number, work)| (
        msg! { 1 => *number, 2 => user::timer(now() - work.started, work.length, 3600.0) },
        msg! { 1 => *number, 2 => dungeon::gem(0, work.value, work.colour, false) },
    )).unzip()
}

/// The client shows the increase itself and reports how much it collected.
pub fn collect_gold(_: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    take_gold(me, ask.sub(14).int(2).unwrap_or(0));
    ok()
}

pub fn collect(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let wanted = ask.sub(43).int(1);
    let bonus = guild::percent(world, &me.id, Bonus::Mined);
    if let Some(mine) = ready(me).into_iter().find(|mine| Some(mine.number) == wanted) {
        take(me, mine, bonus);
    }
    user::fresh(world, me)
}

pub fn speed_up(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    hurry(me, ask.sub(53).int(1).unwrap_or(0), guild::percent(world, &me.id, Bonus::Mined));
    user::fresh(world, me)
}

pub fn collect_all(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    take_all(me, guild::percent(world, &me.id, Bonus::Mined));
    user::fresh(world, me)
}
