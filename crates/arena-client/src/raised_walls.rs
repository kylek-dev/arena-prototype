//! Walls that rise in a fight (ADR 0232), drawn plainly: a dark bone-grey
//! slab the size of the box the rules stop bodies at, coming up out of the
//! floor while it rises and sinking back as it crumbles. It is for a spell
//! whose look has no wall of its own, or whose model is not in yet; Ossuary's
//! is drawn by `bone_wall`. While a spell that raises one is aimed, its outline lies on the floor where it would stand, as trimmed by what it
//! meets; where it does not fit there is none, and the reticle is ember.
//! Presentation only: the walls are the server's state.
use arena_sim::{
    arena::{Arena, Position},
    map::Barrier,
    spells::SpellId,
    walls,
};
use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};

use crate::{
    Practice,
    arena_scene::ground::{self, Ground},
    palette, world,
};

/// The outline's thickness (m), flat on the floor over the ground decals.
const OUTLINE: f32 = 0.03;

/// A slab to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slab {
    pub(crate) centre: Vec3,
    /// Its turn about the upright axis.
    pub(crate) turn: Quat,
    /// Its length, full height and thickness (m).
    pub(crate) size: Vec3,
    /// How much of its height is out of the floor, 0 to 1.
    pub(crate) out: f32,
}

fn slab(barrier: &Barrier, height: u32, out: f32) -> Slab {
    let [a, b, _, d] = barrier.corners.map(world);
    let (along, across) = (d - a, b - a);
    Slab {
        centre: (b + d) / 2.0,
        turn: Quat::from_rotation_y((-along.z).atan2(along.x)),
        size: Vec3::new(along.length(), height as f32 / 1000.0, across.length()),
        out,
    }
}

/// The whole of `owner`'s `wall`.
pub(crate) fn slab_of(owner: usize, wall: &walls::Wall) -> Slab {
    slab(&wall.barrier(owner), wall.rule().height, 1.0)
}

/// Every wall of `arena` without a look of its own, rising, standing or
/// crumbling. One of bone is among them until its model is in (`bone`).
pub(crate) fn slabs(arena: &Arena, bone: bool) -> Vec<Slab> {
    let now = arena.tick();
    walls::all(arena.fighters())
        .filter(|(_, wall)| !(bone && crate::bone_wall::is_bone(wall.spell)))
        .map(|(owner, wall)| {
            let rule = wall.rule();
            let share = |left: u64, of: u32| (left as f32 / of.max(1) as f32).clamp(0.0, 1.0);
            let out = if now < wall.solid_at {
                // Most of the way up early: what stops a body shows first.
                1.0 - share(wall.solid_at - now, rule.rise_ticks + 1).powi(2)
            } else if wall.is_broken() {
                share(wall.ends_at.saturating_sub(now), rule.crumble_ticks)
            } else {
                1.0
            };
            slab(&wall.barrier(owner), rule.height, out)
        })
        .collect()
}

/// The box's mesh and its [slab, outline] materials.
#[derive(Resource)]
pub(crate) struct WallAssets {
    cube: Handle<Mesh>,
    stone: Handle<StandardMaterial>,
    spawned: usize,
}

/// What an entity draws: the wall of this place in [`slabs`], or the aimed
/// one's outline.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WallPart {
    Slab(usize),
    Outline,
}

pub(crate) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let stone = materials.add(StandardMaterial {
        base_color: palette::color(palette::SAND_3),
        perceptual_roughness: 0.95,
        ..default()
    });
    let gold = palette::color(palette::GOLD_4).to_linear();
    let outline = materials.add(StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba { alpha: 0.5, ..gold }),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        Name::new("Aimed wall"),
        WallPart::Outline,
        Mesh3d(cube.clone()),
        MeshMaterial3d(outline),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
        Visibility::Hidden,
    ));
    commands.insert_resource(WallAssets {
        cube,
        stone,
        spawned: 0,
    });
}

/// The tick, the spell, the point and turn, and where the caster stands and
/// faces.
type AimedFrom = (u64, SpellId, (Position, u16), (Position, u16));

/// The aimed wall as last worked out, and what it was worked out from: the
/// tick, the spell, the point, the wall's turn, and where the caster stands and faces. Looking
/// for room reads the floor all round the place, so it is asked again only
/// when one of these changed, not every frame.
#[derive(Default)]
pub(crate) struct Aimed {
    of: Option<AimedFrom>,
    slab: Option<Slab>,
}

impl Aimed {
    fn at(&mut self, arena: &Arena, spell: SpellId, place: (Position, u16)) -> Option<Slab> {
        let rule = walls::rule_of(spell)?;
        let caster = &arena.fighters()[0];
        let of = Some((arena.tick(), spell, place, (caster.position, caster.facing)));
        if self.of != of {
            self.of = of;
            self.slab = arena
                .wall_at(0, spell, place.0, place.1)
                .map(|barrier| slab(&barrier, rule.height, 1.0));
        }
        self.slab
    }
}

/// Puts a slab at each wall and the outline where the aimed one would
/// stand, spawning slabs as more are needed and hiding those not in use.
pub(crate) fn place(
    practice: Res<Practice>,
    ground: Option<Res<Ground>>,
    assets: Option<ResMut<WallAssets>>,
    bone: Option<Res<crate::bone_wall::BoneWall>>,
    mut last: Local<Aimed>,
    mut commands: Commands,
    mut parts: Query<(&WallPart, &mut Transform, &mut Visibility)>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    let ground = ground::under(ground);
    let bone = bone.is_some_and(|wall| wall.ready());
    let slabs = slabs(&practice.arena, bone);
    let aimed = practice.aim.spell().and_then(|spell| {
        let (point, _) = practice.aim_point.filter(|&(_, placeable)| placeable)?;
        last.at(&practice.arena, spell, (point, practice.aim.turn(spell)))
    });
    for (part, mut transform, mut visibility) in &mut parts {
        let (shown, height) = match part {
            WallPart::Slab(index) => {
                let slab = slabs.get(*index);
                (slab, slab.map_or(0.0, |slab| slab.size.y))
            }
            WallPart::Outline => (aimed.as_ref(), OUTLINE),
        };
        let Some(slab) = shown else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let floor = ground.height(slab.centre.x, slab.centre.z);
        // Sunk by what is not out yet; its full size always, so its faces
        // never stretch.
        let middle = floor + height * (slab.out - 0.5);
        *transform = Transform {
            translation: slab.centre.with_y(middle),
            rotation: slab.turn,
            scale: slab.size.with_y(height),
        };
        *visibility = Visibility::Inherited;
    }
    while assets.spawned < slabs.len() {
        commands.spawn((
            Name::new("Raised wall"),
            WallPart::Slab(assets.spawned),
            Mesh3d(assets.cube.clone()),
            MeshMaterial3d(assets.stone.clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
        assets.spawned += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::ArenaCommand;
    use arena_sim::classes::Class;
    use std::f32::consts::FRAC_PI_2;

    fn raised(from: Position, point: Position) -> Arena {
        raised_by(Class::TestMelee, "test_wall", from, point)
    }

    fn raised_by(class: Class, spell: &str, from: Position, point: Position) -> Arena {
        let layout = arena_map::colosseum().layout;
        let mut arena = Arena::seated(layout, &[class; 2]).unwrap();
        let mut fighters = arena.fighters().to_vec();
        fighters[0].position = from;
        assert!(arena.restore_in_place(0, &fighters, None));
        arena.step(&[ArenaCommand::CastAt {
            actor: 0,
            spell: SpellId::named(spell),
            point,
        }]);
        assert!(arena.fighters()[0].wall.is_some());
        arena
    }

    /// The slab covers the box the rules use, corner for corner, whichever
    /// way the wall is turned.
    #[test]
    fn the_slab_is_the_box_bodies_stop_at() {
        for from in [(0, 9_000), (7_000, 6_000), (-8_000, 1_000)] {
            let point = Position { x: 0, z: 1_000 };
            let arena = raised(
                Position {
                    x: from.0,
                    z: from.1,
                },
                point,
            );
            let drawn = slabs(&arena, true)[0];
            let barrier = arena.fighters()[0].wall.unwrap().barrier(0);
            for corner in barrier.corners.map(world) {
                let near = [(-0.5, -0.5), (-0.5, 0.5), (0.5, -0.5), (0.5, 0.5)]
                    .map(|(x, z)| {
                        let local = Vec3::new(x * drawn.size.x, 0.0, z * drawn.size.z);
                        (drawn.centre + drawn.turn * local).distance(corner)
                    })
                    .into_iter()
                    .fold(f32::INFINITY, f32::min);
                assert!(near < 0.01, "{from:?}: {near} m off at {corner}");
            }
        }
    }

    #[test]
    fn the_outline_follows_the_aim_and_the_arena() {
        let layout = arena_map::colosseum().layout;
        let mut arena = Arena::seated(layout, &[Class::TestMelee; 2]).unwrap();
        let mut fighters = arena.fighters().to_vec();
        fighters[0].position = Position { x: 0, z: 9_000 };
        assert!(arena.restore_in_place(0, &fighters, None));
        let spell = SpellId::named("test_wall");
        let mut last = Aimed::default();
        let fresh = |arena: &Arena, point| Aimed::default().at(arena, spell, point);
        let (near, far) = (Position { x: 0, z: 4_000 }, Position { x: 0, z: 1_000 });
        for place in [(near, 0), (near, 0), (far, 0), (near, 0)] {
            let shown = last.at(&arena, spell, place);
            assert!(shown.is_some());
            assert_eq!(shown, fresh(&arena, place));
        }
        // Turned on the same tick at the same point, it turns at once.
        let across = last.at(&arena, spell, (near, 0)).unwrap();
        let along = last.at(&arena, spell, (near, 16_384)).unwrap();
        assert_eq!(Some(along), fresh(&arena, (near, 16_384)));
        assert!((across.turn.angle_between(along.turn) - FRAC_PI_2).abs() < 0.01);
        // Its own wall raised: no second one.
        arena.step(&[ArenaCommand::CastAt {
            actor: 0,
            spell,
            point: far,
        }]);
        assert_eq!(last.at(&arena, spell, (near, 0)), None);
    }

    #[test]
    fn it_comes_up_stands_and_is_gone() {
        let mut arena = raised(Position { x: 0, z: 9_000 }, Position { x: 0, z: 1_000 });
        let wall = arena.fighters()[0].wall.unwrap();
        let mut last = 0.0;
        while arena.tick() < wall.ends_at {
            let out = slabs(&arena, true)[0].out;
            assert!(out >= last, "it only rises");
            assert_eq!(out >= 1.0, arena.tick() >= wall.solid_at);
            last = out;
            arena.step(&[]);
        }
        assert!(slabs(&arena, true).is_empty());
    }

    /// A wall that blocks is never out of sight: without its model, one of
    /// bone is the plain slab.
    #[test]
    fn a_wall_of_bone_is_a_slab_until_its_model_is_in() {
        let (from, point) = (Position { x: 0, z: 9_000 }, Position { x: 0, z: 1_000 });
        let arena = raised_by(Class::Necromancer, "ossuary", from, point);
        assert_eq!(slabs(&arena, false).len(), 1);
        assert!(slabs(&arena, true).is_empty());
    }
}
