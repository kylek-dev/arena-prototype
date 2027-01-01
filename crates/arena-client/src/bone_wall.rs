//! Ossuary's wall (ADR 0232): packed bones, grave earth and old iron, put
//! together over the box the rules stop bodies at, whatever its length.
//!
//! The model (scripts/vfx/build_bone_wall.py) is two segments, each whole
//! and with two steps of damage, the dozen pieces each breaks into, two
//! loose bones and a metre of broken earth for its foot. [`parts`] says what of it a wall draws, from the wall's
//! state ([`crate::spell_vfx::walls`]) and its seed alone: segments that
//! overlap, turned and mixed so no neighbours are alike, bones across every
//! join, over the top and about the ends. Presentation only.
use std::{f32::consts::PI, sync::LazyLock};

use bevy::{
    asset::LoadState,
    camera::visibility::NoFrustumCulling,
    gltf::GltfAssetLabel,
    image::ImageLoaderSettings,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};
use serde::Deserialize;

use crate::{
    Practice,
    arena_scene::ground::{self, Ground},
    palette,
    raised_walls::{self, Slab},
    spell_vfx::{fx::hash, registry::Registry, walls::Standing},
};

const MODEL: &str = "vfx/bone-wall.glb";
const COLOR: &str = "textures/scenery/bone-wall.jpg";
const NORMAL: &str = "textures/scenery/bone-wall-normal.jpg";

/// The pieces a segment breaks into.
const PIECES: usize = 12;
/// A segment's meshes in the file: whole, twice damaged, then its pieces.
const OF_SEGMENT: usize = 3 + PIECES;
const BONE_LONG: usize = 2 * OF_SEGMENT;
const BONE_RIB: usize = BONE_LONG + 1;
const EARTH: usize = BONE_RIB + 1;
const MESHES: usize = EARTH + 1;

/// A segment's full length with the bones at its sides (m).
const SEGMENT: f32 = 1.9;
/// How far segments reach into each other.
const OVERLAP: f32 = 0.22;
/// What makes each segment as thick as the rules' 0.6 m box, bones and all.
const THINNER: [f32; 2] = [0.79, 1.0];
/// How deep under the floor it starts.
const DEEP: f32 = 3.3;
/// Seconds between the first and the last segment to come up.
const STAGGER: f32 = 0.09;

#[derive(Deserialize)]
struct Segment {
    pieces: Vec<[f32; 3]>,
}

#[derive(Deserialize)]
struct Model {
    segments: [Segment; 2],
}

static PARTS: LazyLock<Model> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../assets/vfx/bone-wall.json"))
        .expect("bone-wall.json is written with the model")
});

/// One mesh of a wall, in the wall's own space: along it, up, across it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    mesh: usize,
    at: Transform,
}

/// `seed`'s number `k`, 0 to 1.
fn unit(seed: u32, k: u32) -> f32 {
    hash(seed, k) as f32 / u32::MAX as f32
}

fn between(seed: u32, k: u32, low: f32, high: f32) -> f32 {
    low + (high - low) * unit(seed, k)
}

/// A segment of a wall, as it stands.
#[derive(Clone, Copy, Debug)]
struct Section {
    kind: usize,
    at: Transform,
    seed: u32,
}

/// A loose bone of a wall: the segment it goes with and the step of damage
/// that knocks it off (3: none does).
#[derive(Clone, Copy, Debug)]
struct Bone {
    mesh: usize,
    at: Transform,
    with: usize,
    drops: usize,
    seed: u32,
}

fn sections(length: f32, seed: u32) -> Vec<Section> {
    let count = ((length - OVERLAP) / (SEGMENT - OVERLAP - 0.05))
        .round()
        .max(1.0);
    let wide = (length + (count - 1.0) * OVERLAP) / count;
    let count = count as usize;
    let first = hash(seed, 1) as usize % 4;
    (0..count)
        .map(|i| {
            let own = hash(seed, 100 + i as u32);
            // All four faces come round before one is seen again.
            let (kind, turned) = ((first + i) % 2, (first / 2 + i / 2) % 2 == 1);
            let last = i + 1 == count;
            // The outer ones lean in, so the wall is nowhere longer.
            let lean = match (i == 0, last) {
                (true, true) => 0.0,
                (true, _) => between(own, 1, -0.9, -0.1),
                (_, true) => between(own, 1, 0.1, 0.9),
                _ => between(own, 1, -0.8, 0.8),
            };
            let across = if i == 0 || last { 0.0 } else { 0.02 };
            let x = -length / 2.0 + wide / 2.0 + i as f32 * (wide - OVERLAP);
            let turn = Quat::from_rotation_y(if turned { PI } else { 0.0 });
            Section {
                kind,
                at: Transform {
                    translation: Vec3::new(x, 0.0, between(own, 2, -across, across)),
                    rotation: Quat::from_rotation_z(lean.to_radians()) * turn,
                    scale: Vec3::new(wide / SEGMENT, between(own, 3, 0.91, 1.01), THINNER[kind]),
                },
                seed: own,
            }
        })
        .collect()
}

fn bones(length: f32, sections: &[Section], seed: u32) -> Vec<Bone> {
    let mut out = Vec::new();
    let mut lay = |with: usize, k: u32, drops: usize, place: &dyn Fn(u32) -> (Vec3, Vec3, f32)| {
        let own = hash(seed, 1_000 + k);
        let (middle, way, long) = place(own);
        // None at the ends: it would stick out past the wall.
        let rib = k < 900 && unit(own, 50) < 0.3;
        // A rib bends in the wall's own plane.
        let roll = if rib { PI / 2.0 } else { unit(own, 51) * PI };
        let size = Vec3::new(long, long.min(0.8), long.min(0.8));
        out.push(Bone {
            mesh: if rib { BONE_RIB } else { BONE_LONG },
            at: Transform {
                translation: middle,
                rotation: Quat::from_rotation_arc(Vec3::X, way.normalize())
                    * Quat::from_rotation_x(roll),
                scale: size,
            },
            with,
            drops,
            seed: own,
        });
    };
    // Across every join, on both faces.
    for i in 1..sections.len() {
        let join = (sections[i - 1].at.translation.x + sections[i].at.translation.x) / 2.0;
        for k in 0..8u32 {
            let drops = if k % 4 == 3 { 2 } else { 3 };
            lay(i, i as u32 * 20 + k, drops, &|own| {
                let face = if k % 2 == 0 { 1.0 } else { -1.0 };
                let up = 0.35 + 0.65 * (k / 2) as f32 + between(own, 1, 0.0, 0.45);
                let middle = Vec3::new(join + between(own, 2, -0.14, 0.14), up, face * 0.245);
                let tilt = between(own, 3, -1.15, 1.15);
                let way = Vec3::new(tilt.cos(), tilt.sin(), between(own, 4, -0.06, 0.06));
                (middle, way, between(own, 5, 0.7, 1.05))
            });
        }
    }
    // Out of the top, this way and that.
    for (i, section) in sections.iter().enumerate() {
        for k in 0..5u32 {
            let drops = 1 + (k % 2) as usize;
            lay(i, 500 + i as u32 * 10 + k, drops, &|own| {
                let apart = (k as f32 - 2.0) * 0.36 + between(own, 1, -0.3, 0.3);
                let x = section.at.translation.x + apart;
                // Lying and leaning, never upright like a stake.
                let lean = between(own, 4, 0.1, 0.95);
                let tilt = if unit(own, 7) < 0.5 { lean } else { PI - lean };
                let way = Vec3::new(tilt.cos(), tilt.sin() * 0.8, between(own, 5, -0.1, 0.1));
                let long = between(own, 6, 0.55, 0.95);
                let most = length / 2.0 - 0.05 - long / 2.0;
                let middle = Vec3::new(
                    x.clamp(-most, most),
                    2.86 * section.at.scale.y + between(own, 2, -0.1, 0.1),
                    between(own, 3, -0.14, 0.14),
                );
                (middle, way, long)
            });
        }
    }
    // Both ends packed shut: shafts standing, and short ones across them.
    for (end, with) in [(-1.0, 0), (1.0, sections.len() - 1)] {
        for k in 0..12u32 {
            lay(with, 900 + k + if end > 0.0 { 50 } else { 0 }, 3, &|own| {
                let up = 0.3 + 2.4 * (k as f32 + unit(own, 1)) / 12.0;
                let stands = k % 3 != 0;
                let side = if stands {
                    between(own, 2, -0.2, 0.2)
                } else {
                    0.0
                };
                let middle = Vec3::new(end * (length / 2.0 - 0.06), up, side);
                let (way, long) = if stands {
                    let lean = between(own, 3, -0.25, 0.25).min((0.28 - side) / 0.45);
                    let lean = lean.max((-0.28 - side) / 0.45);
                    (Vec3::new(0.0, 1.0, lean), between(own, 4, 0.7, 0.95))
                } else {
                    (Vec3::new(0.0, between(own, 3, -0.5, 0.5), 1.0), 0.58)
                };
                (middle, way, long)
            });
        }
    }
    out
}

/// The earth broken up along both sides of its foot, `out` of the floor
/// (0 to 1).
fn heaps(length: f32, seed: u32, out: f32) -> impl Iterator<Item = Part> {
    let count = length.round() as u32;
    (0..2 * count).map(move |k| {
        let own = hash(seed, 2_000 + k);
        let (side, i) = (k % 2, k / 2);
        let x = length * ((i as f32 + 0.5) / count as f32 - 0.5);
        let size = Vec3::new(
            length / count as f32,
            between(own, 1, 0.6, 1.15) * out,
            between(own, 2, 0.7, 1.05),
        );
        Part {
            mesh: EARTH,
            at: Transform {
                translation: Vec3::new(x, 0.0, if side == 0 { 0.27 } else { -0.27 }),
                rotation: Quat::from_rotation_y(PI * side as f32),
                scale: size,
            },
        }
    })
}

/// How far a piece that stood with its middle at `from` has gone `age`
/// seconds after its wall gave way, and how it has turned; `None` once it
/// is gone. Broken, the wall bursts; its time over, it slumps.
fn fallen(from: Vec3, age: f32, seed: u32, broken: bool) -> Option<(Vec3, Quat)> {
    const PULL: f32 = 42.0;
    let sinks = between(seed, 1, 0.5, 0.75);
    let sunk = ((age - sinks) / 0.42).clamp(0.0, 1.0);
    if sunk >= 1.0 {
        return None;
    }
    let rest = between(seed, 2, 0.06, 0.2);
    let down = between(seed, 3, 1.0, 3.2);
    let drop = (from.y - rest).max(0.0);
    let lands = ((down * down + 2.0 * PULL * drop).sqrt() - down) / PULL;
    let falling = age.min(lands);
    // On the floor it slides out its last.
    let slid = 0.1 * (1.0 - (-(age - falling) / 0.1).exp());
    let side = if from.z.abs() > 0.08 {
        from.z.signum()
    } else {
        between(seed, 4, -1.0, 1.0).signum()
    };
    let (out, along) = if broken { (4.6, 1.6) } else { (1.9, 0.6) };
    let way = Vec3::new(
        between(seed, 5, -along, along),
        0.0,
        side * between(seed, 6, out * 0.25, out),
    );
    let fallen = (down * falling + 0.5 * PULL * falling * falling).min(drop);
    let moved = way * (falling + slid) - Vec3::Y * (fallen + sunk * 0.9);
    let axis = Vec3::new(
        between(seed, 7, -1.0, 1.0),
        between(seed, 8, -0.4, 0.4),
        between(seed, 9, -1.0, 1.0),
    )
    .normalize_or(Vec3::X);
    let fast = if broken { 9.0 } else { 5.0 };
    let turn = between(seed, 10, 0.4, 1.0) * fast * (falling + slid);
    Some((moved, Quat::from_axis_angle(axis, turn)))
}

/// What `standing`, `length` metres long, draws now.
fn parts(standing: &Standing, length: f32) -> Vec<Part> {
    let seed = standing.seed;
    let sections = sections(length, seed);
    let bones = bones(length, &sections, seed);
    let mut out = Vec::new();
    let gone = |mesh: usize, at: &Transform, middle: Vec3, age: f32, seed: u32, broken: bool| {
        let from = at.transform_point(middle);
        let (moved, spin) = fallen(from, age, seed, broken)?;
        let rotation = spin * at.rotation;
        Some(Part {
            mesh,
            at: Transform {
                translation: from + moved - rotation * (at.scale * middle),
                rotation,
                scale: at.scale,
            },
        })
    };
    if let Some(age) = standing.fell {
        let broken = standing.wall.is_broken();
        for section in &sections {
            for (i, &middle) in PARTS.segments[section.kind].pieces.iter().enumerate() {
                let mesh = section.kind * OF_SEGMENT + 3 + i;
                let seed = hash(section.seed, 200 + i as u32);
                // What it had already lost does not come back to fall.
                if unit(seed, 20) < 0.2 * standing.step() as f32 {
                    continue;
                }
                out.extend(gone(mesh, &section.at, middle.into(), age, seed, broken));
            }
        }
        // The floor closes.
        let left = 1.0 - (age - 0.4).max(0.0) / 0.4;
        if left > 0.0 {
            out.extend(heaps(length, seed, left));
        }
        for bone in bones.iter().filter(|bone| bone.drops > standing.step()) {
            out.extend(gone(
                bone.mesh,
                &bone.at,
                Vec3::ZERO,
                age,
                bone.seed,
                broken,
            ));
        }
        return out;
    }
    // Each comes up by itself; all are up as it turns solid.
    let risen = |i: usize| {
        let waits = STAGGER * unit(sections[i].seed, 9);
        let time = standing.rise() - STAGGER;
        let left = 1.0 - ((standing.up - waits) / time).clamp(0.0, 1.0);
        let sunk = left * left * left;
        let sway = between(sections[i].seed, 10, -5.0, 5.0).to_radians() * left;
        Transform {
            translation: Vec3::NEG_Y * DEEP * sunk,
            rotation: Quat::from_rotation_z(sway),
            scale: Vec3::ONE,
        }
    };
    let raised = |i: usize, at: &Transform| {
        let foot = Transform::from_translation(sections[i].at.translation);
        let back = Transform::from_translation(-sections[i].at.translation);
        foot * risen(i) * back * *at
    };
    let step = standing.step();
    let broken_up = (standing.up / 0.12).clamp(0.02, 1.0);
    for (i, section) in sections.iter().enumerate() {
        out.push(Part {
            mesh: section.kind * OF_SEGMENT + step,
            at: raised(i, &section.at),
        });
    }
    out.extend(heaps(length, seed, broken_up));
    for bone in &bones {
        if bone.drops > step {
            out.push(Part {
                mesh: bone.mesh,
                at: raised(bone.with, &bone.at),
            });
        } else if let Some(age) = standing.hurt[bone.drops - 1] {
            out.extend(gone(bone.mesh, &bone.at, Vec3::ZERO, age, bone.seed, true));
        }
    }
    out
}

/// The wall's model and textures, asked for when one may rise ([`wanted`]).
#[derive(Resource)]
pub(crate) struct BoneWall {
    meshes: Vec<Handle<Mesh>>,
    images: [Handle<Image>; 2],
    bone: Handle<StandardMaterial>,
    tint: (Handle<Mesh>, Handle<StandardMaterial>),
    drawn: [usize; 2],
    /// Whether it can be drawn; until then a wall is a plain slab
    /// (`raised_walls`), for one that blocks is never out of sight.
    ready: bool,
}

/// What an entity draws: part `n` of all walls, the red about the foot of
/// enemy wall `n`, or a mesh kept warm behind the loading screen.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BonePart {
    Part(usize),
    Tint(usize),
    Warm,
}

impl BoneWall {
    fn load(
        server: &AssetServer,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> Self {
        let image = |path: &'static str| {
            server
                .load_builder()
                .with_settings(move |settings: &mut ImageLoaderSettings| {
                    settings.is_srgb = path != NORMAL;
                })
                .load(path)
        };
        let images = [image(COLOR), image(NORMAL)];
        let red = palette::color(palette::EMBER_3).to_linear();
        Self {
            meshes: (0..MESHES)
                .map(|mesh| {
                    server.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset(MODEL))
                })
                .collect(),
            bone: materials.add(StandardMaterial {
                base_color_texture: Some(images[0].clone()),
                normal_map_texture: Some(images[1].clone()),
                perceptual_roughness: 0.9,
                reflectance: 0.3,
                ..default()
            }),
            images,
            tint: (
                meshes.add(strip()),
                materials.add(StandardMaterial {
                    base_color: Color::LinearRgba(LinearRgba { alpha: 0.2, ..red }),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    fog_enabled: false,
                    ..default()
                }),
            ),
            drawn: [0; 2],
            ready: false,
        }
    }

    /// How much of it is in, or never will be, of all.
    pub(crate) fn progress(&self, server: &AssetServer) -> (usize, usize) {
        let states = (self
            .meshes
            .iter()
            .map(|mesh| server.get_load_state(mesh.id())))
        .chain(
            self.images
                .iter()
                .map(|image| server.get_load_state(image.id())),
        );
        let done = states
            .filter(|state| matches!(state, Some(LoadState::Loaded | LoadState::Failed(_))))
            .count();
        (done, MESHES + self.images.len())
    }

    /// Whether all of it is in: a mesh without its textures draws nothing.
    fn whole(&self, server: &AssetServer) -> bool {
        self.meshes.iter().all(|mesh| server.is_loaded(mesh.id()))
            && (self.images.iter()).all(|image| server.is_loaded(image.id()))
    }

    /// Whether the walls of bone are drawn with it now.
    pub(crate) fn ready(&self) -> bool {
        self.ready
    }
}

/// Whether the wall `spell` raises is this one.
pub(crate) fn is_bone(spell: arena_sim::spells::SpellId) -> bool {
    let look = Registry::embedded().look(spell);
    (look.fx.as_ref()).is_some_and(|fx| !fx.wall_rise.emit.is_empty())
}

/// Whether somebody in `arena` can raise one: in a hub, where no map's
/// package is asked for, a wall rises as it does in a match.
fn wanted(arena: &arena_sim::arena::Arena) -> bool {
    let raises = |spell: &_| arena_sim::walls::rule_of(*spell).is_some() && is_bone(*spell);
    (arena.fighters().iter()).any(|unit| unit.kit().iter().any(raises))
}

/// A strip of floor 1 m each way, its vertex alpha fading out to its edges.
fn strip() -> Mesh {
    use bevy::{
        asset::RenderAssetUsages,
        mesh::{Indices, PrimitiveTopology},
    };
    const ALONG: [(f32, f32); 4] = [(-0.5, 0.0), (-0.43, 1.0), (0.43, 1.0), (0.5, 0.0)];
    const ACROSS: [(f32, f32); 6] = [
        (-0.5, 0.0),
        (-0.37, 0.4),
        (-0.24, 1.0),
        (0.24, 1.0),
        (0.37, 0.4),
        (0.5, 0.0),
    ];
    let corners = ALONG.iter().flat_map(|&(x, a)| {
        (ACROSS.iter()).map(move |&(z, b)| ([x, 0.0, z], [1.0, 1.0, 1.0, a * b]))
    });
    let (positions, colors): (Vec<[f32; 3]>, Vec<[f32; 4]>) = corners.unzip();
    let wide = ACROSS.len() as u32;
    let indices = (0..ALONG.len() as u32 - 1)
        .flat_map(|i| (0..wide - 1).map(move |k| i * wide + k))
        .flat_map(|at| [at, at + 1, at + wide, at + 1, at + wide + 1, at + wide])
        .collect();
    let count = positions.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; count])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// The red about the foot of an enemy's wall, its full size once it stands.
fn tint(standing: &Standing, slab: &Slab) -> Vec3 {
    let share = match standing.fell {
        Some(age) => 1.0 - age / 0.3,
        None => standing.up / standing.rise(),
    };
    let share = share.clamp(0.0, 1.0);
    Vec3::new(slab.size.x + 1.5, 1.0, (slab.size.z + 1.5) * share)
}

/// Asks for the model once a map or the Proving Ground is, or somebody about
/// can raise one, and draws every wall of bone with it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn place(
    practice: Res<Practice>,
    (ground, server): (Option<Res<Ground>>, Res<AssetServer>),
    package: Option<Res<crate::map_package::Package>>,
    startup: Option<Res<crate::startup::State>>,
    wall: Option<ResMut<BoneWall>>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut commands: Commands,
    mut entities: Query<(&BonePart, &mut Mesh3d, &mut Transform, &mut Visibility)>,
) {
    let Some(mut wall) = wall else {
        let fights = package.is_some_and(|package| package.wanted())
            || practice.zone.is_some()
            || wanted(&practice.arena);
        if fights {
            let wall = BoneWall::load(&server, &mut meshes, &mut materials);
            // Out of sight under the floor, so the loading screen waits
            // for what the first cast would otherwise hitch on.
            for mesh in &wall.meshes {
                commands.spawn((
                    Name::new("Bone wall, warming"),
                    BonePart::Warm,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(wall.bone.clone()),
                    Transform::from_xyz(0.0, -12.0, 0.0),
                    NoFrustumCulling,
                ));
            }
            commands.insert_resource(wall);
        }
        return;
    };
    let ground = ground::under(ground);
    let mut shown = Vec::new();
    let mut tints = Vec::new();
    if !wall.ready && wall.whole(&server) {
        wall.ready = true;
    }
    if wall.ready {
        let own = practice.arena.team(0);
        for standing in practice.vfx.walls.all() {
            if !is_bone(standing.wall.spell) {
                continue;
            }
            let slab = raised_walls::slab_of(standing.owner, &standing.wall);
            let floor = |at: Vec3| ground.height(at.x, at.z);
            let to_world = Transform {
                translation: slab.centre.with_y(floor(slab.centre)),
                rotation: slab.turn,
                scale: Vec3::ONE,
            };
            for part in parts(standing, slab.size.x) {
                shown.push((part.mesh, to_world * part.at));
            }
            if practice.arena.team(standing.owner) != own {
                let mark = ground.mark(slab.centre, 0.6) + 0.02;
                tints.push(Transform {
                    translation: slab.centre.with_y(mark),
                    rotation: slab.turn,
                    scale: tint(standing, &slab),
                });
            }
        }
    }
    let warming = startup.is_some_and(|startup| startup.watching());
    for (part, mut mesh, mut transform, mut visibility) in &mut entities {
        let at = match *part {
            BonePart::Part(n) => shown.get(n).map(|&(of, at)| {
                if mesh.0 != wall.meshes[of] {
                    mesh.0 = wall.meshes[of].clone();
                }
                at
            }),
            BonePart::Tint(n) => tints.get(n).copied(),
            BonePart::Warm => warming.then_some(*transform),
        };
        visibility.set_if_neq(match at {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        });
        if let Some(at) = at {
            transform.set_if_neq(at);
        }
    }
    for (n, (mesh, at)) in shown.iter().enumerate().skip(wall.drawn[0]) {
        commands.spawn((
            Name::new("Bone wall"),
            BonePart::Part(n),
            Mesh3d(wall.meshes[*mesh].clone()),
            MeshMaterial3d(wall.bone.clone()),
            *at,
        ));
    }
    for (n, at) in tints.iter().enumerate().skip(wall.drawn[1]) {
        commands.spawn((
            Name::new("Enemy wall's foot"),
            BonePart::Tint(n),
            Mesh3d(wall.tint.0.clone()),
            MeshMaterial3d(wall.tint.1.clone()),
            *at,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
    wall.drawn[0] = wall.drawn[0].max(shown.len());
    wall.drawn[1] = wall.drawn[1].max(tints.len());
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::{arena::Position, spells::SpellId, walls::Wall};

    /// The model as it ships: each mesh's name and corners.
    fn model() -> Vec<(String, Vec<Vec3>)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let file = std::fs::read(root.join(MODEL)).unwrap();
        let long = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let json: serde_json::Value = serde_json::from_slice(&file[20..20 + long(12)]).unwrap();
        let binary = &file[28 + long(12)..];
        let number = |value: &serde_json::Value| value.as_u64().unwrap_or(0) as usize;
        (json["meshes"].as_array().unwrap().iter())
            .map(|mesh| {
                assert_eq!(mesh["primitives"].as_array().unwrap().len(), 1);
                let at = number(&mesh["primitives"][0]["attributes"]["POSITION"]);
                let of = &json["accessors"][at];
                let view = &json["bufferViews"][number(&of["bufferView"])];
                let from = number(&view["byteOffset"]) + number(&of["byteOffset"]);
                let corners = binary[from..from + 12 * number(&of["count"])]
                    .as_chunks::<12>()
                    .0
                    .iter()
                    .map(|corner| {
                        let axis =
                            |at: usize| f32::from_le_bytes(corner[at..at + 4].try_into().unwrap());
                        Vec3::new(axis(0), axis(4), axis(8))
                    })
                    .collect();
                (mesh["name"].as_str().unwrap().to_owned(), corners)
            })
            .collect()
    }

    fn standing(seed: u32, half_length: u32) -> Standing {
        let wall = Wall {
            spell: SpellId::named("ossuary"),
            centre: Position { x: 0, z: 0 },
            aim: 0,
            half_length,
            solid_at: 15,
            ends_at: 165,
            health: 6_000,
        };
        Standing::for_tests(wall, seed)
    }

    #[test]
    fn the_model_is_what_the_code_takes_it_for() {
        let model = model();
        assert_eq!(model.len(), MESHES);
        for (kind, letter) in ["a", "b"].iter().enumerate() {
            let name = |i: usize| model[kind * OF_SEGMENT + i].0.clone();
            for step in 0..3 {
                assert_eq!(name(step), format!("{letter}-{step}"));
            }
            for piece in 0..PIECES {
                assert_eq!(name(3 + piece), format!("{letter}-p{piece:02}"));
            }
            assert_eq!(PARTS.segments[kind].pieces.len(), PIECES);
        }
        assert_eq!(model[BONE_LONG].0, "bone-long");
        assert_eq!(model[BONE_RIB].0, "bone-rib");
        assert_eq!(model[EARTH].0, "earth");
        // Six walls may stand at once.
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        assert!(std::fs::metadata(file.join(MODEL)).unwrap().len() < 6_000_000);
    }

    /// Whatever its length, it fills the rules' box end to end and no
    /// corner of it lies more than a hand outside.
    #[test]
    fn it_fills_the_box_and_no_more() {
        let model = model();
        for length in [3.0, 3.7, 4.5, 5.2, 6.1, 7.0, 8.0f32] {
            for seed in 0..12 {
                let mut wall = standing(seed, (length * 500.0) as u32);
                wall.up = 1.0;
                let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
                // But for the low heaps at its foot, which stop nobody.
                let solid = |part: &Part| part.mesh != EARTH;
                for part in parts(&wall, length).into_iter().filter(solid) {
                    for &corner in &model[part.mesh].1 {
                        let at = part.at.transform_point(corner);
                        (low, high) = (low.min(at), high.max(at));
                    }
                }
                let half = length / 2.0;
                let says = format!("{length} m, {seed}: {low} {high}");
                assert!(low.x > -half - 0.05 && high.x < half + 0.05, "{says}");
                assert!(low.x < -half + 0.05 && high.x > half - 0.05, "{says}");
                assert!(low.z > -0.36 && high.z < 0.36, "{says}");
                assert!(high.y > 2.9 && high.y < 3.5, "{says}");
            }
        }
    }

    /// No way through between two segments, and no two alike side by side.
    #[test]
    fn its_segments_close_up_and_differ() {
        for length in [3.0, 4.2, 5.5, 6.6, 8.0f32] {
            for seed in 0..40 {
                let all = sections(length, seed);
                for pair in all.windows(2) {
                    assert_ne!(pair[0].kind, pair[1].kind);
                    // The packed matter is 0.89 m to each side of 0.95.
                    let side = |of: &Section, x: f32, y: f32| {
                        // A half turn swaps its sides.
                        let turned = (of.at.rotation * Vec3::X).x < 0.0;
                        let x = if turned { -x } else { x };
                        of.at.transform_point(Vec3::new(x, y, 0.0)).x
                    };
                    for y in [0.0, 1.5, 2.9] {
                        let apart = side(&pair[1], -0.89, y) - side(&pair[0], 0.89, y);
                        assert!(apart < 0.0, "{length} m, {seed}: {apart} at {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn it_rises_loses_bones_and_is_gone_in_time() {
        let mut wall = standing(7, 4_000);
        let top = |wall: &Standing| {
            (parts(wall, 8.0).iter().take(5))
                .map(|part| part.at.transform_point(Vec3::Y * 3.0).y)
                .fold(f32::MIN, f32::max)
        };
        wall.up = 0.0;
        assert!(top(&wall) < 0.0, "nothing is out yet");
        let mut last = top(&wall);
        for step in 1..=10 {
            wall.up = wall.rise() * step as f32 / 10.0;
            assert!(top(&wall) >= last - 1e-4);
            last = top(&wall);
        }
        let full = parts(&wall, 8.0).len();
        wall.hurt = [Some(9.0), None];
        let less = parts(&wall, 8.0);
        assert!(less.len() < full && less[0].mesh % OF_SEGMENT == 1);
        wall.hurt = [Some(9.0); 2];
        assert!(parts(&wall, 8.0).len() < less.len());
        // Half down in a fifth of a second, which is when it stops blocking.
        for health in [0, 6_000] {
            wall.wall.health = health;
            wall.fell = Some(0.2);
            let high = parts(&wall, 8.0);
            let high = (high.iter().filter(|part| part.mesh < BONE_LONG)).map(|part| {
                let (kind, piece) = (part.mesh / OF_SEGMENT, part.mesh % OF_SEGMENT - 3);
                let middle = PARTS.segments[kind].pieces[piece];
                part.at.transform_point(middle.into()).y
            });
            let high = high.fold(f32::MIN, f32::max);
            assert!(high < 1.7, "{high}");
            wall.fell = Some(crate::spell_vfx::walls::FALLS);
            assert!(parts(&wall, 8.0).is_empty());
        }
    }

    #[test]
    fn only_ossuary_is_a_wall_of_bone() {
        assert!(is_bone(SpellId::named("ossuary")));
        assert!(!is_bone(SpellId::named("test_wall")));
    }

    /// A hub asks for no map, and a Soultaker there raises walls all the same.
    #[test]
    fn it_is_asked_for_wherever_somebody_can_raise_it() {
        use arena_sim::{arena::Arena, classes::Class};
        let layout = arena_map::colosseum().layout;
        let with = |classes: [&str; 2]| {
            let classes = classes.map(|id| Class::from_id(id).unwrap());
            wanted(&Arena::seated(layout.clone(), &classes).unwrap())
        };
        assert!(with(["gladiator", "necromancer"]));
        assert!(!with(["gladiator", "riftcaller"]));
    }
}
