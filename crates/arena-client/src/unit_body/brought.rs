//! Bodies an aura brings along (a look's `brings`): Unleash the Starved is
//! damage over time and no unit, but its Ghoul is seen for as long as it
//! lasts. The body climbs out of the floor beside the aura's bearer, keeps
//! within reach of it, claws at it with each blow of the aura and falls and
//! sinks when the aura is over.
//!
//! It is drawn and nothing more: no place in the roster, so no name plate,
//! nothing to select and nothing to run into. It stands on the map's open
//! floor, out of its bearer and of any wall. Whoever does not see the bearer
//! sees none of it (ADR 0109, 0112), and where the caster is says nothing
//! here unless the viewer sees the caster too.
use std::f32::consts::{PI, TAU};

use arena_sim::{
    TICKS_PER_SECOND,
    arena::Position,
    auras::{Aura, AuraEffect, Auras},
    map::Layout,
    spells::{SpellId, SummonId},
};
use bevy::{prelude::*, world_serialization::WorldInstanceReady};

use super::{DEATH, Frame, Moves, SINKS, UnitModels, play};
use crate::{
    FighterVisual, MAX_ACTORS, Practice,
    spell_vfx::{Guest, Of, Spot, registry::Registry},
    world,
};

/// How far from its bearer it stands, middle to middle, and the nearest it
/// lets that come (m).
const REACH: f32 = 1.2;
const NEAR: f32 = 0.9;
/// How much farther its bearer gets before it goes after it (m).
const SLACK: f32 = 0.2;
/// How fast it goes after its bearer, and steps out of its way (m/s).
const RUNS: f32 = 10.0;
const STEPS: f32 = 3.0;
/// Left behind this far (m), or this long behind a wall (s), it comes up
/// anew beside its bearer.
const LOST: f32 = 8.0;
const STUCK: f32 = 0.5;
/// How much faster than a summoned one it climbs out, so that it stands by
/// the aura's first blow, and how long it stays in its hole (s).
const CLIMBS: f32 = 1.35;
const HOLE: f32 = 0.55;
/// Two beside one bearer stand at least this far apart (m).
const APART: f32 = 1.2;
/// How fast it turns (rad/s).
const TURNS: f32 = 9.0;
/// It finishes its last blow (s), then falls this much faster than a
/// summoned one.
const FINISHES: f32 = 0.3;
const HASTE: f32 = 1.5;
const DEPTH: f32 = 0.9;
/// A gap in the ticks longer than this is another round.
const SAME_ROUND: u64 = TICKS_PER_SECOND / 2;
/// How long (s) a body is drawn out of sight once its file is in, and how
/// large: what the first to come up would otherwise make the game wait for.
const WARMS: f32 = 3.0;
const TINY: f32 = 0.05;

/// The places round a bearer it may come up at, in degrees from the way to
/// the caster: to a side first, where neither hides it from the other.
const PLACES: [f32; 10] = [
    75.0, -75.0, 105.0, -105.0, 45.0, -45.0, 140.0, -140.0, 180.0, 0.0,
];

/// Whose aura, on whom, and which spell's.
type Who = (usize, usize, SpellId);

/// A body an aura brought along, or one being made ready out of sight.
#[derive(Component)]
pub(crate) struct Brought {
    kind: SummonId,
    role: Role,
}

enum Role {
    Warms(f32),
    Claws(Box<Claws>),
}

struct Claws {
    who: Who,
    player: Option<Entity>,
    moves: Moves,
    /// Where it stands, and which way it looks (its front +Z).
    at: Vec3,
    yaw: f32,
    /// How long it has stood (s).
    age: f32,
    chases: bool,
    stuck: f32,
    /// How long its aura has been over (s), below 0 while its last blow
    /// goes through.
    over: Option<f32>,
    tick: u64,
}

fn place_of(at: Vec3) -> Position {
    Position {
        x: (at.x * 1000.0).round() as i32,
        z: (at.z * 1000.0).round() as i32,
    }
}

fn feet_of(at: Vec3) -> i32 {
    (at.y * 1000.0).round() as i32
}

/// The bodies `auras` on `bearer` bring along.
fn brings(registry: &Registry, bearer: usize, auras: &Auras) -> Vec<(Who, SummonId, Aura)> {
    let mut found: Vec<(Who, SummonId, Aura)> = Vec::new();
    for aura in auras.iter() {
        let who = (aura.caster, bearer, aura.spell);
        if let Some(kind) = registry.look(aura.spell).brings
            && found.iter().all(|(other, ..)| *other != who)
        {
            found.push((who, kind, *aura));
        }
    }
    found
}

/// A free place beside a bearer standing at `bearer`, `toward` the way to
/// the caster, away from `others`; `side` chooses which side is tried first.
fn beside(layout: &Layout, bearer: Vec3, toward: Vec3, others: &[Vec3], side: f32) -> Option<Vec3> {
    let feet = feet_of(bearer);
    let from = toward.x.atan2(toward.z);
    let free = |reach: f32, apart: f32| {
        PLACES.iter().find_map(|degrees| {
            let way = from + side * degrees.to_radians();
            let at = bearer + Vec3::new(way.sin(), 0.0, way.cos()) * reach;
            let place = place_of(at);
            (layout.walkable_at(place, feet)
                && layout.line_of_sight(place_of(bearer), place)
                && others.iter().all(|other| (*other - at).length() > apart))
            .then_some(at)
        })
    };
    free(REACH, APART)
        .or_else(|| free(REACH, 0.6))
        .or_else(|| free(NEAR, 0.0))
}

/// The seconds until `aura`'s next blow, and those between two: none while
/// it waits.
fn next_blow(auras: &Auras, aura: &Aura, overstep: f32) -> Option<(f32, f32)> {
    let Some(AuraEffect::DamageOverTime { interval, .. }) = aura.spec().map(|spec| spec.effect)
    else {
        return None;
    };
    if interval == 0 || aura.remaining_ticks == 0 || auras.pauses(aura) {
        return None;
    }
    let left = match aura.remaining_ticks % interval {
        0 => interval,
        left => left,
    };
    let second = TICKS_PER_SECOND as f32;
    let left = (left as f32 - overstep.clamp(0.0, 1.0)).max(0.0) / second;
    Some((left, interval as f32 / second))
}

impl Claws {
    /// A step of its own toward its bearer, or out of its way: how far it
    /// went (m).
    fn follow(&mut self, layout: &Layout, bearer: Vec3, others: &[Vec3], dt: f32) -> f32 {
        let to = (bearer - self.at).with_y(0.0);
        let apart = to.length();
        let way = to.normalize_or(Vec3::Z);
        self.chases = apart > REACH + if self.chases { 0.0 } else { SLACK };
        let mut step = if self.chases {
            way * (apart - REACH).min(RUNS * dt)
        } else if apart < NEAR {
            -way * (NEAR - apart).min(STEPS * dt)
        } else {
            Vec3::ZERO
        };
        // Round its bearer, off another that claws at it too.
        for other in others {
            let off = (self.at - *other).with_y(0.0);
            if off.length() < APART {
                let round = way.cross(Vec3::Y);
                let side = if off.dot(round) < 0.0 { -1.0 } else { 1.0 };
                step += round * side * STEPS * 0.5 * dt;
            }
        }
        let before = self.at;
        if step != Vec3::ZERO {
            let (from, feet) = (place_of(self.at), feet_of(bearer.max(self.at)));
            let went = layout.slide_at(from, place_of(step), feet);
            self.at += world(went) - world(from);
        }
        let feet = feet_of(bearer).max(feet_of(self.at)) + 50;
        let floor = layout.ground(place_of(self.at), feet) as f32 / 1000.0;
        self.at.y += (floor - self.at.y) * (1.0 - (-14.0 * dt).exp());
        let went = (self.at - before).with_y(0.0).length();
        // Held up by what stands between them.
        if self.chases && went < 0.25 * step.length() {
            self.stuck += dt;
        } else {
            self.stuck = 0.0;
        }
        went
    }

    /// Turns to its bearer.
    fn face(&mut self, bearer: Vec3, dt: f32) {
        let to = bearer - self.at;
        let off = (to.x.atan2(to.z) - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw += off.clamp(-TURNS * dt, TURNS * dt);
    }

    fn transform(&self, scale: f32) -> Transform {
        Transform::from_translation(self.at)
            .with_rotation(Quat::from_rotation_y(self.yaw))
            .with_scale(Vec3::splat(scale))
    }

    /// Where it is for the effects on it, its front -Z.
    fn stands(&self) -> GlobalTransform {
        GlobalTransform::from(
            Transform::from_translation(self.at)
                .with_rotation(Quat::from_rotation_y(self.yaw + PI)),
        )
    }
}

/// Draws a small one of every kind whose file has just come in, under the
/// player's feet, for a moment: all it is drawn with is then ready before
/// the first spell.
pub(crate) fn warm(
    mut commands: Commands,
    time: Res<Time>,
    models: Res<UnitModels>,
    mut done: Local<Vec<SummonId>>,
    visuals: Query<(&FighterVisual, &Transform), Without<Brought>>,
    mut bodies: Query<(Entity, &mut Brought, &mut Transform)>,
) {
    let player = visuals.iter().find(|(visual, _)| visual.0 == 0);
    let Some((_, player)) = player else {
        return;
    };
    let under = player.translation - Vec3::Y * 0.2;
    for (entity, mut body, mut transform) in &mut bodies {
        let Role::Warms(left) = &mut body.role else {
            continue;
        };
        *left -= time.delta_secs();
        transform.translation = under;
        if *left <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
    for (&kind, model) in &models.kinds {
        let Some(scene) = model.scene.clone().filter(|_| !done.contains(&kind)) else {
            continue;
        };
        done.push(kind);
        commands.spawn((
            Name::new("A brought body, made ready"),
            WorldAssetRoot(scene),
            Transform::from_translation(under).with_scale(Vec3::splat(TINY)),
            Brought {
                kind,
                role: Role::Warms(WARMS),
            },
        ));
    }
}

/// Brings up, moves, animates and takes away the bodies auras bring along.
/// After the fighters have their places for this frame.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn follow(
    mut commands: Commands,
    mut practice: ResMut<Practice>,
    models: Res<UnitModels>,
    (time, fixed): (Res<Time>, Res<Time<Fixed>>),
    visuals: Query<(&FighterVisual, &Transform), Without<Brought>>,
    mut bodies: Query<(Entity, &mut Brought, &mut Transform, &mut Visibility)>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let registry = Registry::embedded();
    let practice = &mut *practice;
    let bites = std::mem::take(&mut practice.vfx.bites);
    practice.vfx.guests.clear();
    let (tick, dt) = (practice.arena.tick(), time.delta_secs());
    let overstep = fixed.overstep_fraction();
    let fighters = practice.arena.fighters();
    let mut wanted: Vec<(Who, SummonId, Aura)> = Vec::new();
    for (actor, fighter) in fighters.iter().enumerate() {
        if fighter.health > 0 && practice.shows(actor) {
            wanted.extend(brings(registry, actor, &fighter.auras));
        }
    }
    if wanted.is_empty() && bodies.is_empty() {
        return;
    }
    let mut places = [None; MAX_ACTORS];
    for (visual, transform) in &visuals {
        if let Some(place) = places.get_mut(visual.0) {
            *place = Some(transform.translation);
        }
    }
    let place = |actor: usize| places.get(actor).copied().flatten();
    // The way from the bearer to the caster, or the way the bearer looks
    // when the viewer is not shown the caster.
    let toward = |who: Who| {
        let caster = place(who.0).filter(|_| practice.shows(who.0));
        let bearer = place(who.1).unwrap_or_default();
        let ahead = Quat::from_rotation_y(crate::drawn_facing(practice, who.1)) * Vec3::NEG_Z;
        caster.map_or(ahead, |caster| {
            (caster - bearer).with_y(0.0).normalize_or(ahead)
        })
    };
    let side = |who: Who| if who.0 % 4 < 2 { 1.0 } else { -1.0 };
    let layout = practice.arena.layout();
    let mut stand: Vec<(Entity, usize, Vec3)> = bodies
        .iter()
        .filter_map(|(entity, body, ..)| match &body.role {
            Role::Claws(claws) if claws.over.is_none() => Some((entity, claws.who.1, claws.at)),
            _ => None,
        })
        .collect();
    let near = |stand: &[(Entity, usize, Vec3)], me: Option<Entity>, bearer: usize| {
        let others = stand.iter().filter(|(entity, of, _)| {
            // Each only makes way for those that were there before it.
            *of == bearer && me.is_none_or(|me| *entity < me)
        });
        others.map(|(.., at)| *at).collect::<Vec<Vec3>>()
    };
    let (mut guests, mut spots) = (Vec::new(), Vec::new());
    for (entity, mut body, mut transform, mut visibility) in &mut bodies {
        let kind = body.kind;
        let Role::Claws(claws) = &mut body.role else {
            continue;
        };
        let who = claws.who;
        let bearer = place(who.1).filter(|_| practice.shows(who.1));
        let same_round = (tick.checked_sub(claws.tick)).is_some_and(|gap| gap <= SAME_ROUND);
        let (Some(bearer), true) = (bearer, same_round) else {
            commands.entity(entity).despawn();
            continue;
        };
        claws.tick = tick;
        let (Some(model), Some(look)) = (models.kinds.get(&kind), registry.unit_model(kind)) else {
            continue;
        };
        let aura = wanted.iter().find(|(of, ..)| *of == who);
        let blow = bites.contains(&who);
        let mut frame = Frame {
            dt,
            blow,
            ..default()
        };
        match aura {
            Some((.., aura)) if claws.over.is_none() => {
                claws.age += dt;
                let others = near(&stand, Some(entity), who.1);
                let lost = (bearer - claws.at).with_y(0.0).length() > LOST || claws.stuck > STUCK;
                if lost && let Some(at) = beside(layout, bearer, toward(who), &others, side(who)) {
                    (claws.at, claws.age, claws.stuck) = (at, 0.0, 0.0);
                    claws.moves = Moves::new(who.0 + who.1);
                    claws.yaw = (bearer - at).x.atan2((bearer - at).z);
                    spots.push((who.1, kind, claws.stands()));
                }
                let went = if claws.age > HOLE {
                    claws.follow(layout, bearer, &others, dt)
                } else {
                    0.0
                };
                claws.face(bearer, dt);
                if let Some(own) = stand.iter_mut().find(|(of, ..)| *of == entity) {
                    own.2 = claws.at;
                }
                frame.speed = if dt > 0.0 { went / dt } else { 0.0 };
                frame.stood = claws.age * CLIMBS;
                let near_enough = (bearer - claws.at).with_y(0.0).length() < REACH * 2.0;
                frame.due = next_blow(&fighters[who.1].auras, aura, overstep)
                    .filter(|_| near_enough && claws.age * CLIMBS > HOLE);
                guests.push(Guest {
                    kind,
                    who,
                    at: claws.stands(),
                });
            }
            _ => {
                let over = claws.over.unwrap_or(-FINISHES) + dt;
                claws.over = Some(over);
                frame.stood = f32::MAX;
                let age = over * HASTE;
                let sunk = (age - model.lengths[DEATH] * 0.8).max(0.0) / SINKS;
                if sunk >= 1.0 {
                    commands.entity(entity).despawn();
                    continue;
                }
                frame.fallen = (over > 0.0).then_some(age);
                *transform = claws.transform(look.scale);
                transform.translation.y -= DEPTH * sunk * sunk;
            }
        }
        if claws.over.is_none() {
            *transform = claws.transform(look.scale);
        }
        let Some(mut player) = claws.player.and_then(|of| players.get_mut(of).ok()) else {
            continue;
        };
        let pose = claws.moves.step(look, &model.lengths, frame);
        play(&mut player, &model.nodes, pose);
        visibility.set_if_neq(Visibility::Inherited);
    }
    for (who, kind, _) in wanted {
        let here = bodies.iter().any(
            |(_, body, ..)| matches!(&body.role, Role::Claws(c) if c.who == who && c.over.is_none()),
        );
        let scene = models.kinds.get(&kind).and_then(|of| of.scene.clone());
        let (false, Some(scene), Some(bearer)) = (here, scene, place(who.1)) else {
            continue;
        };
        let others = near(&stand, None, who.1);
        let Some(at) = beside(layout, bearer, toward(who), &others, side(who)) else {
            continue;
        };
        let to = bearer - at;
        let claws = Claws {
            who,
            player: None,
            moves: Moves::new(who.0 + who.1),
            at,
            yaw: to.x.atan2(to.z),
            age: 0.0,
            chases: false,
            stuck: 0.0,
            over: None,
            tick,
        };
        spots.push((who.1, kind, claws.stands()));
        let body = commands
            .spawn((
                Name::new("A body an aura brought along"),
                WorldAssetRoot(scene),
                claws.transform(1.0),
                Visibility::Hidden,
                Brought {
                    kind,
                    role: Role::Claws(Box::new(claws)),
                },
            ))
            .observe(on_ready)
            .id();
        stand.push((body, who.1, at));
    }
    practice.vfx.guests = guests;
    for (unit, kind, at) in spots {
        practice.vfx.spots.push(Spot {
            unit,
            of: Of::Rise(kind),
            at,
            age: 0.0,
        });
    }
}

/// Wires a body's animation player to its kind's graph.
#[allow(clippy::too_many_arguments)]
fn on_ready(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    players: Query<(), With<AnimationPlayer>>,
    bones: Query<(&bevy::animation::AnimationTargetId, &Name)>,
    models: Res<UnitModels>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut bodies: Query<&mut Brought>,
) {
    let Ok(mut body) = bodies.get_mut(ready.entity) else {
        return;
    };
    let kind = body.kind;
    let Role::Claws(claws) = &mut body.role else {
        return;
    };
    let all = (&children, &players, &bones);
    let player = super::wire(ready.entity, kind, all, &models, &mut graphs);
    if let Some((player, graph)) = player {
        commands.entity(player).insert(graph);
        claws.player = Some(player);
    }
}

#[cfg(test)]
mod tests;
