//! Daily quests and key parts.

use super::user;
use crate::account::{Account, Quest, QuestState};
use crate::clock::now;
use crate::luck;
use crate::msg;
use crate::proto::Msg;
use crate::rules::missions::OPENS_TREE;
use crate::rules::quests::{self as spec, Goal, PARTS, QUESTS, SLOTS};
use crate::world::World;

/// Quests, the maze and the Tree open together, once the mission about the thief's level is completed.
pub fn opened(me: &Account) -> bool {
    me.missions.as_ref().is_some_and(|missions| missions.done.contains_key(OPENS_TREE) || missions.ready.iter().any(|id| id == OPENS_TREE))
}

/// New quests every day. Unfinished ones are lost, while completed ones wait until their key part is claimed.
pub fn settle(me: &mut Account) {
    let today = spec::day(now());
    if !opened(me) || me.quests.day == today {
        return;
    }
    me.quests.day = today;
    me.quests.list.retain(|quest| quest.state == QuestState::Done);
    for slot in 0..SLOTS {
        draw(me, slot);
    }
}

/// A new quest for this slot, different from the others.
fn draw(me: &mut Account, slot: i64) {
    let fresh: Vec<&spec::Quest> = QUESTS.iter().filter(|one| me.quests.list.iter().all(|quest| quest.kind != one.id)).collect();
    let one = luck::pick(&fresh).expect("there are more kinds than places");
    let need = spec::need(one.goal, me.level, me.rating());
    me.quests.list.push(Quest { slot, kind: one.id.into(), state: QuestState::New, have: 0, need });
    me.quests.list.sort_by_key(|quest| quest.slot); // what was completed yesterday stays ahead of the new
}

/// The thief did something in another's dungeon. While a past quest in the same slot awaits its reward, the new one is not counted.
pub fn add(me: &mut Account, goal: Goal, amount: i64) {
    let waiting = me.quests.done_slots();
    for quest in me.quests.list.iter_mut().filter(|quest| quest.state.is_open() && !waiting.contains(&quest.slot)) {
        if spec::quest_named(&quest.kind).is_some_and(|one| one.goal == goal) {
            quest.advance(amount);
        }
    }
}

/// The player looked at the list: key parts for completed quests are claimed, new quests are started. The client does the same on its side.
pub fn look(me: &mut Account) {
    let waiting = me.quests.done_slots();
    let quests = &mut me.quests;
    for quest in &mut quests.list {
        match quest.state {
            QuestState::Done if quests.parts < PARTS => (quest.state, quests.parts) = (QuestState::Taken, quests.parts + 1),
            QuestState::New if !waiting.contains(&quest.slot) => quest.state = QuestState::Active,
            _ => {}
        }
    }
    let list = quests.list.clone();
    quests.list.retain(|quest| quest.state != QuestState::Taken || list.iter().filter(|other| other.slot == quest.slot).count() == 1);
}

/// Buys a new quest instead of one that has been fully claimed or one that is not liked.
pub fn renew(me: &mut Account, slot: i64) -> bool {
    let good = opened(me) && (0..SLOTS).contains(&slot) && !me.quests.done_slots().contains(&slot) && me.pay_orbs(spec::PRICE);
    if good {
        me.quests.list.retain(|quest| quest.slot != slot);
        draw(me, slot);
    }
    good
}

// --- requests --------------------------------------------------------------------------------------------------------
/// 1 slot, 2 kind from setting 127, 3 state, 5 {1 done, 2 needed}.
pub fn list(me: &Account) -> Vec<Msg> {
    me.quests.list.iter().map(|quest| msg! { 1 => quest.slot, 2 => &quest.kind, 3 => quest.state as i64, 5 => msg! { 1 => quest.have, 2 => quest.need } }).collect()
}

/// Without the player in the reply the client is left with an empty one and crashes when leaving the window.
pub fn seen(world: &mut World, me: &mut Account, _: &Msg) -> Msg {
    look(me);
    user::fresh(world, me)
}

pub fn buy(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    renew(me, ask.sub(90).int(1).unwrap_or(0));
    user::fresh(world, me)
}
