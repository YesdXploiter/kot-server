//! Storage: cells and gem sales.

use super::{ritual, user};
use crate::account::{Account, Gem};
use crate::proto::Msg;
use crate::rules::totem::{CELL_PRICES, SELL_RATE};
use crate::world::World;

/// The cell of a gem that found no place: with this number the client shows it being sold.
pub const NOWHERE: i64 = -1;

pub fn sell_price(value: i64) -> i64 {
    (value as f64 * SELL_RATE) as i64
}

/// Sells the gem from this cell. A gem burning in the ritual cannot be sold.
pub fn sell_slot(me: &mut Account, slot: i64) -> bool {
    if ritual::holds(me, slot) {
        return false;
    }
    let Some(place) = me.gems.iter().position(|gem| gem.slot == slot) else { return false };
    let gem = me.gems.remove(place);
    me.add_gold(sell_price(gem.value));
    true
}

/// Puts away an obtained gem: into storage, and when that is full, into an empty socket of an intact totem or in place of the weakest gem
/// that can be sold. If it is the weakest itself, it is sold, and the client only shows it.
pub fn store(me: &mut Account, value: i64, colour: i64) -> Gem {
    let gem = |slot| Gem { slot, value, colour };
    let cells = me.cell_count();
    let place = me.free_cell().or_else(|| me.free_socket().filter(|slot| !ritual::destroyed(me) && ritual::fits(me, &gem(*slot)))).or_else(|| {
        me.gems.iter().filter(|gem| gem.slot < cells).min_by_key(|gem| gem.value).filter(|weak| weak.value < value).map(|weak| weak.slot)
    });
    let Some(slot) = place else {
        me.add_gold(sell_price(value));
        return gem(NOWHERE);
    };
    sell_slot(me, slot);
    me.gems.push(gem(slot));
    gem(slot)
}

/// Totem sockets come right after the cells, so their numbers shift.
pub fn set_cells(me: &mut Account, cells: i64) {
    let (first, shift) = (me.cell_count(), cells - me.cells);
    me.gems.iter_mut().filter(|gem| gem.slot >= first).for_each(|gem| gem.slot += shift);
    me.cells = cells;
}

/// The next locked cell for orbs.
pub fn add_cell(me: &mut Account) -> bool {
    let Some(price) = CELL_PRICES.get(me.cells as usize) else { return false };
    let paid = me.pay_orbs(*price);
    if paid {
        set_cells(me, me.cells + 1);
    }
    paid
}

// --- requests --------------------------------------------------------------------------------------------------------
pub fn sell(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    sell_slot(me, ask.sub(42).int(1).unwrap_or(-1));
    user::fresh(world, me)
}

pub fn buy_cell(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    add_cell(me);
    user::fresh(world, me)
}
