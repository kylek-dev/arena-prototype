//! The stealth shimmer (ADR 0112, M47): a stealthed unit this player sees
//! (itself, a teammate, or an enemy within its detection radius) is wrapped
//! in a faint translucent shell whose opacity pulses. A placeholder until
//! bodies have a translucent material of their own; presentation only,
//! read from the server's state. An enemy hidden in stealth is not drawn at
//! all (the server sends nothing of where it is).
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};

use crate::{FighterVisual, Practice, palette};

/// The shell's radius and height (m): a little wider and taller than a
/// fighter.
const RADIUS: f32 = 0.55;
const HEIGHT: f32 = 1.1;
/// The pulse: opacity between these, a cycle every `PERIOD` seconds.
const ALPHA: (f32, f32) = (0.12, 0.32);
const PERIOD: f32 = 1.6;

/// The shell's mesh and material, and how many shells exist.
#[derive(Resource)]
pub(crate) struct ShimmerAssets {
    shell: Handle<Mesh>,
    look: Handle<StandardMaterial>,
    spawned: usize,
}

/// Which shimmer shell an entity is.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShimmerPart(usize);

pub(crate) fn spawn(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> ShimmerAssets {
    let c = palette::color(palette::NIGHT_11).to_linear();
    ShimmerAssets {
        shell: meshes.add(Capsule3d::new(RADIUS, HEIGHT)),
        look: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba {
                alpha: ALPHA.0,
                ..c
            }),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            ..default()
        }),
        spawned: 0,
    }
}

/// The actors to wrap: stealthed, present and not hidden from this player.
pub(crate) fn shimmering(practice: &Practice) -> Vec<usize> {
    practice
        .arena
        .fighters()
        .iter()
        .enumerate()
        .filter(|&(actor, fighter)| {
            fighter.health > 0
                && arena_sim::stealth::is_stealthed(&fighter.auras)
                && practice.shows(actor)
        })
        .map(|(actor, _)| actor)
        .collect()
}

/// Places a shell on each shimmering unit's drawn body and pulses the
/// shared material.
pub(crate) fn place(
    practice: Res<Practice>,
    time: Res<Time>,
    assets: Option<ResMut<ShimmerAssets>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    visuals: Query<(&FighterVisual, &GlobalTransform)>,
    mut parts: Query<(&ShimmerPart, &mut Transform, &mut Visibility)>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    let units = shimmering(&practice);
    let at = |actor: usize| {
        visuals
            .iter()
            .find(|(visual, _)| visual.0 == actor)
            .map(|(_, transform)| transform.translation())
    };
    for (part, mut transform, mut visibility) in &mut parts {
        match units.get(part.0).and_then(|&actor| at(actor)) {
            Some(feet) => {
                *transform = Transform::from_translation(feet + Vec3::Y * (HEIGHT / 2.0 + RADIUS));
                *visibility = Visibility::Inherited;
            }
            None => *visibility = Visibility::Hidden,
        }
    }
    if !units.is_empty()
        && let Some(mut material) = materials.get_mut(&assets.look)
    {
        let phase = (time.elapsed_secs() / PERIOD * std::f32::consts::TAU).sin() * 0.5 + 0.5;
        material
            .base_color
            .set_alpha(ALPHA.0 + (ALPHA.1 - ALPHA.0) * phase);
    }
    while assets.spawned < units.len() {
        commands.spawn((
            Name::new("Stealth shimmer"),
            ShimmerPart(assets.spawned),
            Mesh3d(assets.shell.clone()),
            MeshMaterial3d(assets.look.clone()),
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
            Visibility::Hidden,
        ));
        assets.spawned += 1;
    }
}
