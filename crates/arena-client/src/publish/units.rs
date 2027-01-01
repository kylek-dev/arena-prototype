//! The units' part of the page's state: resources, casts, auras,
//! diminishing returns and summons.

#[cfg(test)]
mod tests;

use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{ActiveCastState, Arena, BufferedCast, Combatant};
use bevy::prelude::*;

use crate::combat_log;

/// A fighter's resources for the page (ADR 0094): one value per resource of
/// its class, in the order of [`resource_kinds_json`].
/// The school of a unit's longest lockout as a JSON string, `null` when
/// none is locked: unit frames and nameplates name it (ADR 0107).
pub(crate) fn lockout_school_json(fighter: &arena_sim::arena::Combatant) -> String {
    fighter.lockouts.longest_school().map_or_else(
        || "null".to_owned(),
        |school| format!(r#""{}""#, school.key()),
    )
}

pub(crate) fn write_resources_json(json: &mut String, fighter: &arena_sim::arena::Combatant) {
    use std::fmt::Write;
    json.push('[');
    for (index, value) in fighter.resources.as_slice().iter().enumerate() {
        if index > 0 {
            json.push(',');
        }
        let _ = write!(json, "{value}");
    }
    json.push(']');
}

/// A fighter's primary resource, the one its unit frame's bar shows: the
/// first its class file lists (ADR 0121; none is assumed by name). 0 for a
/// class without resources.
pub(crate) fn primary_resource(fighter: &arena_sim::arena::Combatant) -> u32 {
    fighter.resources.as_slice().first().copied().unwrap_or(0)
}

/// The maximum of a class's primary resource (see [`primary_resource`]).
pub(crate) fn primary_resource_max(class: arena_sim::classes::Class) -> u32 {
    arena_sim::spells::class_kit(class)
        .resources
        .first()
        .map_or(0, |kit| kit.max)
}

/// `class`'s resources for the page, in a fighter's order: each resource's
/// data id and maximum (`[{"id":"Mana","max":100},...]`). Made once per
/// class.
pub(crate) fn resource_kinds_json(class: arena_sim::classes::Class) -> &'static str {
    static JSON: [std::sync::OnceLock<String>; arena_sim::classes::Class::ALL.len()] =
        [const { std::sync::OnceLock::new() }; arena_sim::classes::Class::ALL.len()];
    JSON[usize::from(class.index())].get_or_init(|| {
        let kinds: Vec<String> = arena_sim::spells::class_kit(class)
            .resources
            .iter()
            .map(|kit| format!(r#"{{"id":"{}","max":{}}}"#, kit.resource.name(), kit.max))
            .collect();
        format!("[{}]", kinds.join(","))
    })
}

/// A unit's cast under way, or `null`. `"guarded":true` while an immunity on
/// the caster refuses interrupts (Sealed Phylactery), for its cast bar.
pub(crate) fn write_active_cast_json(json: &mut String, fighter: &arena_sim::arena::Combatant) {
    use std::fmt::Write;
    match fighter.active_cast {
        None => json.push_str("null"),
        Some(cast) => {
            let _ = write!(
                json,
                r#"{{"spell":"{}","remainingTicks":{},"totalTicks":{}"#,
                cast.spell.key(),
                cast.remaining_ticks,
                cast.total_ticks,
            );
            if fighter.auras.immunity().refuses_interrupts() {
                json.push_str(r#","guarded":true"#);
            }
            json.push('}');
        }
    }
}

/// Who a unit's cast is aimed at, for the arena frames' cast bar (the
/// user's request of 2026-12-21): `,"castTarget":<actor>`, -1 with no cast
/// or a cast with no unit target (a ground spell, a self cast with none).
pub(crate) fn write_cast_target_json(json: &mut String, cast: Option<ActiveCastState>) {
    use std::fmt::Write;
    match cast.and_then(|cast| cast.target) {
        Some(actor) => {
            let _ = write!(json, r#","castTarget":{actor}"#);
        }
        None => json.push_str(r#","castTarget":-1"#),
    }
}

/// The page's name for a diminishing-returns kind (ADR 0098).
fn dr_kind_json(kind: arena_sim::diminishing::DrKind) -> &'static str {
    use arena_sim::diminishing::DrKind;
    match kind {
        DrKind::Stun => "stun",
        DrKind::Incapacitate => "incapacitate",
        DrKind::Fear => "fear",
        DrKind::Silence => "silence",
        DrKind::Root => "root",
        DrKind::Disarm => "disarm",
        DrKind::Displacement => "displacement",
    }
}

/// A unit's diminished kinds for its arena frame (ADR 0098; the user's
/// request of 2026-12-21), in kind order, only kinds with a running window:
/// `[{"category":"stun","next":50,"ms":12345,"windowMs":20000}]`. `next` is
/// the percentage of its full duration the next one would last (0: immune),
/// `ms` the real time until the window resets at `rate` ticks a second, and
/// `windowMs` the whole window's.
pub(crate) fn write_dr_json(
    json: &mut String,
    dr: &arena_sim::diminishing::Diminishing,
    rate: f64,
) {
    use arena_sim::diminishing::DrOutcome;
    use std::fmt::Write;
    let rules = &arena_sim::data::CombatData::embedded()
        .rules()
        .diminishing_returns;
    json.push('[');
    for (index, (kind, entry)) in dr.active().enumerate() {
        if index > 0 {
            json.push(',');
        }
        let next = match dr.outcome(kind, rules) {
            DrOutcome::Lands(percent) => percent,
            DrOutcome::Immune => 0,
        };
        let ms = if rate > 0.0 {
            (f64::from(entry.ticks_left) * 1000.0 / rate).round() as u64
        } else {
            0
        };
        // The whole window, for the frame's sweep: every landing restarts it.
        let window = if rate > 0.0 {
            (f64::from(arena_sim::data::ticks(rules.of(kind).1)) * 1000.0 / rate).round() as u64
        } else {
            0
        };
        let _ = write!(
            json,
            r#"{{"category":"{}","next":{next},"ms":{ms},"windowMs":{window}}}"#,
            dr_kind_json(kind),
        );
    }
    json.push(']');
}

/// A unit's buffs and debuffs for the page (ADR 0064), in the order they
/// landed: the spell, what kind of effect it is (and which crowd control),
/// whether it is a debuff, the ticks it has left (it acts this many ticks
/// more after the current one) and its full duration, who cast it (their
/// unit tag, `null` when nobody holds that slot now), and its dispel type
/// from the data (ADR 0105; `null` if the data names none).
///
/// The page's contract is strict (`web/src/domain/units/auras.ts`): only a
/// shield publishes its `amount` (what it still absorbs); every other aura
/// publishes 0, whatever the rules keep there (a scaled or ambush damage
/// over time's pulse, a leashed link's ticks apart, a threshold control's
/// grace mark or damage count). An aura never has more time left than its
/// published duration: one lengthened past its data duration (a finisher's
/// stepped control, ADR 0108; a control held through a move, ADR 0106)
/// publishes its time left as its duration.
pub(crate) fn write_auras_json(
    json: &mut String,
    auras: &arena_sim::auras::Auras,
    tags: &[String],
) {
    use arena_sim::spells::Polarity;
    use std::fmt::Write;
    json.push('[');
    let mut first = true;
    for aura in auras.iter() {
        let Some(spec) = aura.spec() else {
            continue;
        };
        let (kind, control) = combat_log::aura_kind(spec.effect);
        if !first {
            json.push(',');
        }
        first = false;
        let _ = write!(
            json,
            r#"{{"spell":"{}","kind":"{}","control":"#,
            aura.spell.key(),
            kind
        );
        match control {
            Some(control) => {
                let _ = write!(json, r#""{control}""#);
            }
            None => json.push_str("null"),
        }
        let _ = write!(
            json,
            r#","debuff":{},"remainingTicks":{},"durationTicks":{},"amount":{},"caster":"#,
            spec.polarity == Polarity::Debuff,
            aura.remaining_ticks,
            // A stealth holds the duration it was put on with (ADR 0112):
            // its own time, not the amount a shield holds.
            if kind == "stealth" {
                aura.amount.max(aura.remaining_ticks).max(1)
            } else {
                spec.duration_ticks.max(aura.remaining_ticks)
            },
            if kind == "shield" { aura.amount } else { 0 },
        );
        match tags.get(aura.caster).filter(|tag| !tag.is_empty()) {
            Some(tag) => {
                let _ = write!(json, r#""{tag}""#);
            }
            None => json.push_str("null"),
        }
        json.push_str(r#","dispel":"#);
        match arena_sim::dispel::dispel_type(aura) {
            Some(kind) => {
                let _ = write!(json, r#""{}""#, kind.name());
            }
            None => json.push_str("null"),
        }
        // A link lasting until broken (ADR 0113) or a stance (ADR 0231) has
        // no clock worth showing.
        if kind != "stealth" && spec.duration_ticks >= arena_sim::links::UNTIL_BROKEN_TICKS {
            json.push_str(r#","untimed":true"#);
        }
        // A counter's level, from 1, and what it has toward the next where
        // a level takes more than one point (ADR 0231).
        if let Some((rules, points)) = arena_sim::levels::of(aura) {
            let level = rules.level(points);
            if level > 0 {
                let _ = write!(json, r#","level":{level}"#);
            }
            if rules.per_level > 1 {
                let _ = write!(json, r#","count":{}"#, points % rules.per_level);
            }
        }
        json.push('}');
    }
    json.push(']');
}

/// A fighter's auras, and the stance it is in while the one it can take is
/// off (`Stance { rest }`, ADR 0231): one of the two always shows.
pub(crate) fn write_fighter_auras_json(
    json: &mut String,
    fighter: &Combatant,
    actor: usize,
    tags: &[String],
) {
    use std::fmt::Write;
    write_auras_json(json, &fighter.auras, tags);
    let Some(rest) = resting_stance(fighter) else {
        return;
    };
    json.pop();
    if !json.ends_with('[') {
        json.push(',');
    }
    let _ = write!(
        json,
        r#"{{"spell":"{}","kind":"modifier","control":null,"debuff":false,"remainingTicks":1,"durationTicks":1,"amount":0,"caster":"#,
        rest.key()
    );
    match tags.get(actor).filter(|tag| !tag.is_empty()) {
        Some(tag) => {
            let _ = write!(json, r#""{tag}""#);
        }
        None => json.push_str("null"),
    }
    json.push_str(r#","dispel":"None","untimed":true}]"#);
}

/// The ability that names the stance `fighter` rests in, unless it is in
/// the other one, down, or bears as many auras as the page takes.
fn resting_stance(fighter: &Combatant) -> Option<arena_sim::spells::SpellId> {
    use arena_sim::spells::SpellEffect;
    if fighter.health == 0 || fighter.auras.iter().count() >= arena_sim::auras::MAX_AURAS {
        return None;
    }
    fighter.class_kit().spells.iter().find_map(|&spell| {
        let rest = spell.spell().leaves().into_iter().find_map(|effect| {
            if let SpellEffect::Stance { rest } = effect {
                *rest
            } else {
                None
            }
        })?;
        let taken = fighter.auras.iter().any(|aura| aura.spell == spell);
        (!taken).then_some(rest)
    })
}

pub(crate) fn write_buffered_cast_json(json: &mut String, buffered: Option<BufferedCast>) {
    match buffered {
        None => json.push_str("null"),
        Some(buffered) => {
            json.push('"');
            json.push_str(buffered.spell.key());
            json.push('"');
        }
    }
}

/// A match's or hub world's summons for the page (ADR 0110, ADR 0111),
/// after the roster:
/// each standing one (and each companion waiting to regrow, with the time
/// left) with its tag, kind, owner, place, health, order and auras, so the
/// page can plate, list and target it.
pub(crate) fn write_summons_json(json: &mut String, arena: &Arena, tags: &[String]) {
    use arena_sim::summons::Order;
    use std::fmt::Write;
    json.push_str(r#","summons":["#);
    let mut first = true;
    for (actor, fighter) in arena.fighters().iter().enumerate() {
        let Some(unit) = fighter.unit else {
            continue;
        };
        let waiting = unit.awaits_regrowth(fighter.health);
        if fighter.health == 0 && !waiting {
            continue;
        }
        let def = unit.kind.unit();
        let companion = def.is_companion();
        // A companion's free order is Heel and its attack Harry (ADR 0111).
        let order = match (unit.order_at(arena.tick()), companion) {
            (Order::Free, true) => "Heel",
            (Order::Free, false) => "Free",
            (Order::Attack { .. }, true) => "Harry",
            (Order::Attack { .. }, false) => "Attack",
            (Order::Guard { .. }, _) => "Guard",
            (Order::Hold { .. }, _) => "Hold",
        };
        let regrow_ms = if waiting {
            unit.expires.saturating_sub(arena.tick()) * 1000 / TICKS_PER_SECOND
        } else {
            0
        };
        if !first {
            json.push(',');
        }
        first = false;
        let _ = write!(
            json,
            r#"{{"actor":{actor},"tag":"Summon{actor}","kind":"{}","name":"{}","owner":{},"x":{},"z":{},"health":{},"maxHealth":{},"order":"{order}","companion":{companion},"regrowMs":{regrow_ms},"untargetable":{},"auras":"#,
            arena_sim::data::CombatData::embedded().units()[unit.kind.index()].id,
            arena_sim::data::CombatData::embedded().units()[unit.kind.index()].name,
            unit.owner,
            fighter.position.x,
            fighter.position.z,
            fighter.health,
            def.max_health,
            def.untargetable,
        );
        write_auras_json(json, &fighter.auras, tags);
        json.push('}');
    }
    json.push(']');
}
