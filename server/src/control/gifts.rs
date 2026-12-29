//! An edit that only adds things. It reaches a player who is online as a gift, and there is no need to disconnect them.

use serde_json::{Map, Value};

use crate::account::{Account, What};
use crate::rules::bazaar::Ware;
use crate::rules::spells::{LEVELS, spell};

/// What to hand over so that the player has as much as is asked. None if the edit does not only add things.
pub fn gifts(me: &Account, set: &Map<String, Value>) -> Option<Vec<What>> {
    let mut wares = vec![];
    for (field, value) in set {
        wares.extend(added(me, field, value)?);
    }
    let (costumes, present): (Vec<_>, Vec<_>) = wares.into_iter().partition(|ware| matches!(ware, Ware::Costume(_))); // a costume has its own window
    let mut gifts: Vec<What> = costumes.into_iter().filter_map(|ware| if let Ware::Costume(costume) = ware { Some(What::Costume { costume }) } else { None }).collect();
    if !present.is_empty() {
        gifts.push(What::Present { present });
    }
    (!gifts.is_empty()).then_some(gifts)
}

fn added(me: &Account, field: &str, value: &Value) -> Option<Vec<Ware>> {
    let more = |have: i64, want: &Value| want.as_i64().map(|want| want - have).filter(|more| *more >= 0);
    let one = |have: i64, ware: fn(i64) -> Ware| Some((more(have, value)?, ware));
    let single = match field {
        "gold" => one(me.gold, Ware::Gold)?,
        "orbs" => one(me.orbs, Ware::Orbs)?,
        "emeralds" => one(me.emeralds, Ware::Emeralds)?,
        "tears" => one(me.tears, Ware::Tears)?,
        "picks" => one(me.picks(), Ware::Picks)?,
        "glory" => one(me.glory, Ware::Glory)?,
        "potions" => return each(value, |id, want| {
            let more = more(me.potions.get(id).copied().unwrap_or(0), want)?;
            Some((more > 0).then(|| Ware::Potion(id.into(), more)))
        }),
        "artifacts" => return each(value, |id, want| {
            let kind = id.parse().ok()?;
            let more = more(me.artifacts.get(&kind).copied().unwrap_or(0), want)?;
            Some((more > 0).then_some(Ware::Artifact(kind, more)))
        }),
        // How many hours a temporary spell lasts
        "spells" => return each(value, |id, want| {
            spell(id).filter(|spell| !spell.lasting)?;
            longer(me, id, want)
        }),
        "boosts" => return each(value, |id, want| {
            me.spells.levels.get(id).filter(|level| **level == LEVELS)?;
            longer(me, id, want)
        }),
        "costumes" => {
            let list: Vec<&str> = value.as_array()?.iter().filter_map(Value::as_str).collect();
            let kept = me.costumes.iter().all(|own| list.contains(&own.as_str()));
            return kept.then(|| list.iter().filter(|id| !me.costumes.iter().any(|own| own == *id)).map(|id| Ware::Costume((*id).into())).collect());
        }
        "gems" => return gems(me, value),
        _ => return None,
    };
    let (count, ware) = single;
    Some((count > 0).then(|| ware(count)).into_iter().collect())
}

/// How many minutes the spell is short of that many hours.
fn longer(me: &Account, id: &str, want: &Value) -> Option<Option<Ware>> {
    let more = want.as_i64()? * 60 - (me.spells.left(id) / 60.0) as i64;
    (more >= 0).then(|| (more > 0).then(|| Ware::Spell(id.into(), more)))
}

/// Parses `{what: how many}`. `ware` returns None if it is not a gift, and Some(None) if there is nothing to add.
fn each(value: &Value, ware: impl Fn(&str, &Value) -> Option<Option<Ware>>) -> Option<Vec<Ware>> {
    let wares: Option<Vec<Option<Ware>>> = value.as_object()?.iter().map(|(id, want)| ware(id, want)).collect();
    Some(wares?.into_iter().flatten().collect())
}

/// Old gems stay in their places, and new ones go to storage.
fn gems(me: &Account, value: &Value) -> Option<Vec<Ware>> {
    let list: Option<Vec<[i64; 3]>> = value.as_array()?.iter().map(|gem| {
        let number = |name: &str| gem.get(name)?.as_i64();
        Some([number("slot")?, number("value")?, number("colour")?])
    }).collect();
    let (list, own): (_, Vec<[i64; 3]>) = (list?, me.gems.iter().map(|gem| [gem.slot, gem.value, gem.colour]).collect());
    let fresh: Vec<&[i64; 3]> = list.iter().filter(|gem| !own.contains(gem)).collect();
    let good = list.len() == own.len() + fresh.len() && fresh.iter().all(|gem| gem[0] < me.cell_count());
    good.then(|| fresh.into_iter().map(|[_, value, colour]| Ware::Gem { value: *value, colour: *colour }).collect())
}
