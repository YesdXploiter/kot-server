//! Players' complaints about each other. The server owner reads them, a complaint by itself changes nothing.

use super::answer;
use crate::account::{Account, Report};
use crate::clock::now;
use crate::msg;
use crate::proto::Msg;
use crate::rules::REPORTS;
use crate::world::World;

/// 1 about whom, 2 for what. A repeated complaint by the same player about the same thing replaces the previous one.
pub fn report(world: &mut World, me: &mut Account, ask: &Msg) -> Msg {
    let (id, reason) = (ask.sub(79).text(1), ask.sub(79).int(2).unwrap_or(0));
    let title = REPORTS.get(reason as usize).copied();
    if let (Some(title), Some(other)) = (title, world.edit(id)) {
        other.reports.retain(|old| old.by != me.id || old.reason != reason);
        other.reports.push(Report { by: me.id.clone(), reason, at: now() });
        let text = format!("{} reports {}: {title}", me.name, other.name);
        world.tell(Some(id), text);
    }
    msg! { answer::REPORTED => Msg::default() }
}
