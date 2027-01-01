//! What the admin panel shows of the engine (ADR 0194), sent to the page
//! ten times a second while the panel is open and never otherwise; the
//! lists that never change go once, with the first.
use arena_sim::{
    TICKS_PER_SECOND,
    arena::{Combatant, Occupant, Rejection, sandbox},
    auras::AuraEffect,
    spells::{Control, Polarity, SpellId},
};
use bevy::prelude::*;
use serde_json::{Value, json};

use super::{
    Ground, Panel, marks,
    overlays::{self, Layer},
};
use crate::{Net, Practice, aiming, platform};

/// Between two reports (s).
const EVERY: f64 = 0.1;

#[derive(Resource, Default)]
pub(crate) struct Report {
    next: f64,
    listed: bool,
}

impl Report {
    /// Something was asked: the next frame answers.
    pub(super) fn stale(&mut self) {
        self.next = 0.0;
    }
}

fn seconds(ticks: u32) -> f64 {
    (f64::from(ticks) * 100.0 / TICKS_PER_SECOND as f64).round() / 100.0
}

pub(super) fn send(
    mut report: ResMut<Report>,
    panel: Res<Panel>,
    practice: Res<Practice>,
    net: Res<Net>,
    time: Res<Time<Real>>,
    cameras: Query<(&Camera, &GlobalTransform)>,
) {
    if !panel.watched {
        report.listed = false;
        return;
    }
    let now = time.elapsed_secs_f64();
    if now < report.next {
        return;
    }
    report.next = now + EVERY;
    let cursor = cameras.single().ok().and_then(|(camera, view)| {
        let ray = camera
            .viewport_to_world(view, platform::read_hover()?)
            .ok()?;
        aiming::floor_point(ray)
    });
    let networked = net.session.is_some();
    let mut value = state(&practice, &panel, networked);
    if overlays::allowed(&practice, networked) {
        value["cursor"] = cursor.map_or(Value::Null, |at| json!([at.x, at.z]));
        value["spell"] = spell(&practice, &panel, cursor);
    }
    if !report.listed {
        report.listed = true;
        value["lists"] = lists();
    }
    platform::admin_state(&value.to_string());
}

/// The lists the panel offers: places to stand and auras to put on a unit.
pub(super) fn lists() -> Value {
    let spots: Vec<Value> = Ground::get()
        .spots
        .iter()
        .map(|spot| json!({ "id": spot.id, "name": spot.name }))
        .collect();
    let auras: Vec<Value> = super::offered()
        .flat_map(|class| {
            sandbox::aura_choices(class).into_iter().map(move |choice| {
                json!({
                    "class": class.id(),
                    "spell": choice.spell.key(),
                    "effect": choice.effect,
                    "name": choice.spell.spell().name,
                    "kind": effect_name(choice.spec.effect),
                    "harmful": choice.spec.polarity == Polarity::Debuff,
                    "seconds": seconds(choice.spec.duration_ticks),
                })
            })
        })
        .collect();
    json!({ "name": Ground::get().name, "spots": spots, "auras": auras })
}

pub(super) fn state(practice: &Practice, panel: &Panel, networked: bool) -> Value {
    let arena = &practice.arena;
    let player = &arena.fighters()[0];
    let layers: serde_json::Map<String, Value> = Layer::ALL
        .into_iter()
        .map(|(layer, name)| (name.to_owned(), panel.overlays.shows(layer).into()))
        .collect();
    let units: Vec<Value> = practice
        .zone
        .iter()
        .flat_map(|zone| &zone.units)
        .map(|unit| {
            let held = arena.cheats(unit.actor).is_some_and(|cheats| cheats.held);
            json!({ "actor": unit.actor, "name": unit.name, "does": unit.does.id(), "held": held })
        })
        .collect();
    json!({
        "zone": practice.zone.is_some(),
        "networked": networked,
        "allowed": overlays::allowed(practice, networked),
        "cursor": null,
        "spell": null,
        "paused": panel.paused,
        "speed": panel.speed,
        "placing": panel.placing.map(super::Placing::id),
        "layers": layers,
        "floor": panel.overlays.floor.id(),
        "shape": panel.overlays.spell.map(SpellId::key),
        "tick": arena.tick(),
        "player": {
            "x": player.position.x,
            "z": player.position.z,
            "height": player.height,
            "facing": bearing(player.facing),
            "speed": overlays::velocity(practice, 0).map_or(0.0, |speed| f64::from(speed.length())),
            "combat": seconds(player.tempo.combat),
            "switches": switches(practice, 0),
            "health": player.health,
            "maxHealth": player.max_health(),
            "resources": resources(player),
        },
        "unit": practice
            .selected
            .filter(|&actor| {
                actor < arena.fighters().len() && overlays::allowed(practice, networked)
            })
            .map_or(Value::Null, |actor| unit(practice, actor)),
        "units": units,
    })
}

/// A rules facing as a compass bearing: 0 north, 90 east.
pub(super) fn bearing(facing: u16) -> f64 {
    let degrees = 360.0 - f64::from(facing) / 65_536.0 * 360.0;
    (degrees.rem_euclid(360.0) * 10.0).round() / 10.0 % 360.0
}

fn switches(practice: &Practice, actor: usize) -> Value {
    practice.arena.cheats(actor).map_or(Value::Null, |cheats| {
        json!({
            "held": cheats.held,
            "unhurt": cheats.unhurt,
            "endless": cheats.endless,
            "ready": cheats.ready,
            "pace": cheats.pace_percent,
            "combat": cheats.combat,
        })
    })
}

fn resources(fighter: &Combatant) -> Vec<Value> {
    let kits = &fighter.class_kit().resources;
    kits.iter()
        .zip(fighter.resources.as_slice())
        .map(|(kit, value)| {
            json!({ "name": format!("{:?}", kit.resource), "value": value, "max": kit.max })
        })
        .collect()
}

/// Everything live about one unit, as this client knows it.
fn unit(practice: &Practice, actor: usize) -> Value {
    let arena = &practice.arena;
    let fighter = &arena.fighters()[actor];
    let player = &arena.fighters()[0];
    let class = fighter.class_kit();
    let cooldowns: Vec<Value> = class
        .spells
        .iter()
        .filter(|spell| fighter.cooldowns[spell.index()] > 0)
        .map(|spell| {
            json!({
                "name": spell.spell().name,
                "seconds": seconds(fighter.cooldowns[spell.index()]),
            })
        })
        .collect();
    let auras: Vec<Value> = fighter
        .auras
        .iter()
        .map(|aura| {
            json!({
                "name": aura.spell.spell().name,
                "kind": aura.spec().map(|spec| effect_name(spec.effect)),
                "harmful": aura.spec().is_some_and(|spec| spec.polarity == Polarity::Debuff),
                "seconds": seconds(aura.remaining_ticks),
                "amount": if aura.is_shield() { aura.amount } else { 0 },
            })
        })
        .collect();
    let from = marks::metres(player.position);
    let to = marks::metres(fighter.position);
    let post = arena.slots().get(actor).is_some_and(|slot| {
        matches!(
            slot.occupant,
            Occupant::TrainingEnemy | Occupant::HealingDummy
        )
    });
    json!({
        "actor": actor,
        "name": practice.zone.as_ref().and_then(|zone| zone.name(actor)),
        "class": fighter.class.id(),
        "does": practice
            .zone
            .as_ref()
            .and_then(|zone| zone.unit(actor))
            .map(|unit| unit.does.id()),
        "look": practice
            .zone
            .as_ref()
            .and_then(|zone| zone.unit(actor))
            .map(|unit| unit.look.id()),
        "practice": post,
        "health": fighter.health,
        "maxHealth": fighter.max_health(),
        "resources": resources(fighter),
        "x": fighter.position.x,
        "z": fighter.position.z,
        "facing": bearing(fighter.facing),
        "distance": from.distance(to),
        "sight": arena.layout().line_of_sight(player.position, fighter.position),
        "faced": actor == 0 || arena_sim::arena::faces(player, fighter.position),
        "combat": seconds(fighter.tempo.combat),
        "gcd": seconds(fighter.gcd_remaining),
        "swing": seconds(fighter.swing_remaining),
        "cast": fighter.active_cast.map(|cast| json!({
            "name": cast.spell.spell().name,
            "seconds": seconds(cast.remaining_ticks),
        })),
        "cooldowns": cooldowns,
        "auras": auras,
        "switches": switches(practice, actor),
    })
}

/// The shown spell: its sizes from the data, who it would reach, and what
/// the rules say of casting it now.
fn spell(practice: &Practice, panel: &Panel, cursor: Option<arena_sim::arena::Position>) -> Value {
    let Some(spell) = overlays::shown_spell(practice, &panel.overlays) else {
        return Value::Null;
    };
    let (target, point) = overlays::aimed(practice, spell, cursor);
    let Some(preview) = practice.arena.preview(0, spell, target, point) else {
        return Value::Null;
    };
    let checked = match point {
        Some(point) => {
            let turn = practice.aim.turn(spell);
            practice.arena.can_cast_turned(0, spell, point, turn)
        }
        None => practice.arena.can_cast(0, spell, target),
    };
    json!({
        "name": spell.spell().name,
        "range": preview.range,
        "minRange": preview.min_range,
        "shape": preview.shape.map(shape_text),
        "reaches": preview.units.iter().filter(|&&unit| practice.shows(unit)).count(),
        "refused": checked.err().map(refusal),
    })
}

fn shape_text(shape: arena_sim::area::Shape) -> String {
    use super::length_text as text;
    use arena_sim::area::Shape;
    match shape {
        Shape::Circle { radius, .. } => format!("Circle, {}", text(radius)),
        Shape::Cone {
            radius, half_angle, ..
        } => format!(
            "Cone, {} {}°",
            text(radius),
            (f64::from(half_angle) / 65_536.0 * 720.0).round()
        ),
        Shape::Line { length, width, .. } => format!("Lane, {} × {}", text(length), text(width)),
        Shape::Chain { jump_radius } => format!("Chain, {} jumps", text(jump_radius)),
    }
}

fn refusal(reason: Rejection) -> String {
    spaced(&format!("{reason:?}"))
}

/// `OutOfRange` as "Out of range".
fn spaced(name: &str) -> String {
    let mut text = String::new();
    for (index, letter) in name.chars().enumerate() {
        if letter.is_uppercase() && index > 0 {
            text.push(' ');
            text.extend(letter.to_lowercase());
        } else {
            text.push(letter);
        }
    }
    text
}

fn effect_name(effect: AuraEffect) -> String {
    let changed = |what: &str, percent: i16| format!("{what} {percent:+}%");
    match effect {
        AuraEffect::DamageOverTime { .. } => "Damage over time".into(),
        AuraEffect::HealOverTime { .. } => "Healing over time".into(),
        AuraEffect::Control(control) => match control {
            Control::Stun => "Stun",
            Control::Incapacitate => "Incapacitate",
            Control::Fear => "Fear",
            Control::Silence => "Silence",
            Control::Root => "Root",
            Control::Disarm => "Disarm",
        }
        .into(),
        AuraEffect::MovementSpeed(percent) => changed("Speed", percent),
        AuraEffect::DamageDone(percent, _) => changed("Damage done", percent),
        AuraEffect::DamageTaken(percent, _) => changed("Damage taken", percent),
        AuraEffect::HealingDone(percent, _) => changed("Healing done", percent),
        AuraEffect::HealingTaken(percent) => changed("Healing taken", percent),
        AuraEffect::Shield => "Shield".into(),
        AuraEffect::Immunity(_) => "Immunity".into(),
        AuraEffect::Parry { .. } => "Parry".into(),
        AuraEffect::ResourceRates(_) => "Resource rates".into(),
        AuraEffect::Stealth(_) => "Stealth".into(),
        AuraEffect::Link(_) => "Link".into(),
        AuraEffect::Proc => "Proc".into(),
        AuraEffect::Modify => "Changes abilities".into(),
        AuraEffect::Stance => "Stance".into(),
        AuraEffect::Levels => "Levels".into(),
        AuraEffect::Mark { .. } => "Mark".into(),
        AuraEffect::Guarded => "Guarded".into(),
    }
}
