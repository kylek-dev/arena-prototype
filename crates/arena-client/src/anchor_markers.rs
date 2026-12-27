//! Ground anchor markers (ADR 0117, 0136): each anchor a fighter holds
//! stands just above the floor as a wound torn in the air, a little taller
//! than a fighter: a jagged rim of black glass about an opening onto another
//! place, a few splinters of glass hanging round it and a soft glow with a
//! few cracks on the floor below. Its razor edge, its halo and the floor's
//! glow are teal for an anchor of the player's team, ember for the other's
//! (as the ground decals), and nothing else of it wears either. What shows
//! through it takes its colours from the look the spell visuals registry
//! names for its kind (`[anchors]` in assets/data/visuals.toml: the
//! Riftcaller's Tear, violet); a kind without one opens onto black.
//!
//! It is cut from the top down and springs open, waits, narrows over its
//! last second and a half, swells while it flares, and snaps shut when it
//! goes. [`Rifts`] follows that from the anchors in the state alone: the
//! rules show every anchor to both teams, a hidden owner's included, and
//! why one went is not told apart (only whether it was flaring), so its
//! going says no more than its absence does. The dust round it and its
//! bursts are drawn with the spell visuals.
use arena_sim::{anchors::AnchorKind, arena::Arena, spells::SpellId};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};

use crate::{
    Practice,
    arena_scene::ground::{self, Ground},
    audio::{AnchorEdge, Moment, note},
    palette,
    spell_vfx::registry::{AnchorBurst, Look, Registry},
    world,
};

/// The wound's height and the half width of its glass (m), and its gap
/// above the floor. It stands on its own, on no unit, so it keeps its size
/// whoever is near: a little taller than the tallest body drawn
/// (`[body.heights]` in assets/data/visuals.toml, 1.83 m), as a test holds.
const HEIGHT: f32 = 1.95;
const HALF_WIDTH: f32 = 0.26;
const LIFT: f32 = 0.14;
/// The floor glow's height (m): over the ground decals, under the reticle.
const FLOOR_LIFT: f32 = 0.021;
/// Half the side of the floor's glow (m), and the margin round the wound
/// its halo fades in.
const FLOOR_REACH: f32 = 1.1;
const MARGIN: f32 = 0.45;
/// Over-bright, so the thresholded bloom gives the edge a soft glow.
const GLOW: f32 = 1.6;

/// Seconds its cut takes to run from its top to its bottom, and until it
/// stands open.
const CUT: f32 = 0.09;
const OPENED: f32 = 0.42;
/// Seconds it takes to shut, and to be crushed while it flares.
const SHUT: f32 = 0.24;
const CRUSHED: f32 = 0.12;
/// Seconds of flaring (Seam Collapse's delay) until its flare is full.
const FLARED: f32 = 0.4;
/// It narrows over its last seconds, to this share of its width.
const FAILING: f32 = 1.5;
const FAILED: f32 = 0.55;
/// One first seen later than this (s) was open before: no opening.
const FRESH: f32 = 0.5;
/// What a body goes through where it stood (s): it snaps open, holds, and
/// has shut by the last; this much of an anchor's width.
const PASSING: [f32; 3] = [0.09, 0.16, 0.46];
const PASSED: f32 = 0.85;
/// A body comes out of an anchor within this (m) of where it lands.
const CLOSE_BY: f32 = 1.5;
/// Rifts followed at once; more than the rules let stand.
const RIFTS: usize = 32;

/// One marker to draw: where, which kind, whose, and whether it flares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Marker {
    pub(crate) at: Vec3,
    pub(crate) kind: AnchorKind,
    pub(crate) hostile: bool,
    pub(crate) flaring: Option<SpellId>,
    owner: usize,
    /// Ticks it has stood, and ticks it has left.
    age: u32,
    left: u32,
}

/// Every anchor in `arena`, owner by owner, hostile when its owner is on
/// the other side from the player (actor 0).
pub(crate) fn markers(arena: &Arena) -> Vec<Marker> {
    let own = arena.team(0);
    arena
        .fighters()
        .iter()
        .enumerate()
        .flat_map(|(owner, fighter)| {
            let hostile = arena.team(owner) != own;
            fighter.anchors.iter().map(move |anchor| Marker {
                at: world(anchor.centre),
                kind: anchor.kind,
                hostile,
                flaring: anchor.flare.map(|flare| flare.spell),
                owner,
                age: anchor
                    .kind
                    .kit()
                    .lifetime_ticks
                    .saturating_sub(anchor.remaining_ticks),
                left: anchor.remaining_ticks,
            })
        })
        .collect()
}

/// An anchor as it is drawn, for a moment longer than it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rift {
    pub(crate) at: Vec3,
    kind: AnchorKind,
    hostile: bool,
    /// Seconds since it opened, until it runs out, and it has flared.
    age: f32,
    left: f32,
    flare: f32,
    flaring: Option<SpellId>,
    /// Seconds since it went, once it has.
    gone: Option<f32>,
    /// No anchor: only what a body went through ([`Rifts::pass`]).
    passing: bool,
    /// Whose it is; a passing one is no one's.
    owner: Option<usize>,
}

/// A burst at an anchor's place ([`AnchorBurst`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Burst {
    pub(crate) at: Vec3,
    pub(crate) kind: AnchorKind,
    pub(crate) which: AnchorBurst,
    /// The spell it flared with, for a crush.
    pub(crate) spell: Option<SpellId>,
    pub(crate) age: f32,
}

/// The anchors drawn, followed from frame to frame, and the bursts their
/// opening and going started.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rifts {
    rifts: Vec<Rift>,
    pub(crate) bursts: Vec<Burst>,
    /// What the last [`Rifts::follow`] saw happen to them, for the sounds.
    heard: Vec<(AnchorEdge, Rift)>,
}

/// How a rift stands: all 0 to 1 but `width`, which overshoots.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stance {
    width: f32,
    /// How far down its cut has run.
    cut: f32,
    flare: f32,
}

impl Rift {
    fn stance(&self) -> Stance {
        if self.passing {
            let [open, hold, shut] = PASSING;
            let opening = (self.age / open).clamp(0.0, 1.0);
            let left = ((shut - self.age) / (shut - hold)).clamp(0.0, 1.0);
            return Stance {
                width: PASSED * opening * left * left,
                cut: 1.0,
                flare: (1.0 - self.age / shut).clamp(0.0, 1.0),
            };
        }
        let opening = ((self.age - CUT * 0.5) / (OPENED - CUT * 0.5)).clamp(0.0, 1.0);
        // Out fast, a little too far, and back.
        let back = opening - 1.0;
        let sprung = 1.0 + back * back * (2.7 * back + 1.7);
        let failing = (self.left / FAILING).clamp(0.0, 1.0);
        let mut stance = Stance {
            width: sprung * (FAILED + (1.0 - FAILED) * failing),
            cut: (self.age / CUT).clamp(0.0, 1.0),
            flare: (1.0 - self.age / OPENED).clamp(0.0, 1.0).powi(2),
        };
        if self.flaring.is_some() {
            let full = (self.flare / FLARED).clamp(0.0, 1.0);
            stance.flare = stance.flare.max(0.35 + 0.65 * full);
            stance.width *= 1.0 + 0.45 * full;
        }
        if let Some(gone) = self.gone {
            let shut = (gone / self.closing()).clamp(0.0, 1.0);
            stance.width *= (1.0 - shut) * (1.0 - shut);
            stance.flare = stance.flare.max((1.0 - shut).sqrt());
        }
        stance
    }

    fn closing(&self) -> f32 {
        if self.flaring.is_some() {
            CRUSHED
        } else {
            SHUT
        }
    }
}

impl Rifts {
    /// Follows `markers` over a frame of `dt` seconds.
    fn follow(&mut self, markers: &[Marker], dt: f32) {
        const TICK: f32 = 1.0 / arena_sim::TICKS_PER_SECOND as f32;
        self.heard.clear();
        for rift in &mut self.rifts {
            rift.age += dt;
            if rift.flaring.is_some() {
                rift.flare += dt;
            }
            if let Some(gone) = &mut rift.gone {
                *gone += dt;
            }
        }
        self.rifts.retain(|rift| match rift.passing {
            true => rift.age < PASSING[2],
            false => rift.gone.is_none_or(|gone| gone < rift.closing()),
        });
        let mut standing = vec![false; self.rifts.len()];
        for marker in markers {
            let left = marker.left as f32 * TICK;
            let held = (0..standing.len()).find(|&i| {
                let rift = &self.rifts[i];
                // One opened later at the same spot has more time left.
                !standing[i]
                    && !rift.passing
                    && rift.gone.is_none()
                    && (rift.at, rift.kind, rift.hostile)
                        == (marker.at, marker.kind, marker.hostile)
                    && left <= rift.left + TICK * 0.5
            });
            if let Some(i) = held {
                standing[i] = true;
                let rift = &mut self.rifts[i];
                rift.left = left;
                if let (None, Some(spell)) = (rift.flaring, marker.flaring) {
                    self.heard.push((AnchorEdge::Flare(spell), *rift));
                }
                rift.flaring = marker.flaring.or(rift.flaring);
                continue;
            }
            let age = marker.age as f32 * TICK;
            let fresh = age < FRESH;
            let rift = Rift {
                at: marker.at,
                kind: marker.kind,
                hostile: marker.hostile,
                age: if fresh { 0.0 } else { age },
                left,
                flare: 0.0,
                flaring: marker.flaring,
                gone: None,
                passing: false,
                owner: Some(marker.owner),
            };
            if self.rifts.len() < RIFTS {
                self.rifts.push(rift);
            }
            if fresh {
                self.heard.push((AnchorEdge::Open, rift));
                self.burst(marker.at, marker.kind, AnchorBurst::Open, None);
            }
        }
        for (i, stands) in standing.into_iter().enumerate() {
            let rift = &mut self.rifts[i];
            if stands || rift.passing || rift.gone.is_some() {
                continue;
            }
            rift.gone = Some(0.0);
            let (at, kind, spell) = (rift.at, rift.kind, rift.flaring);
            let (which, edge) = match spell {
                Some(spell) => (AnchorBurst::Crush, AnchorEdge::Crush(spell)),
                None => (AnchorBurst::Close, AnchorEdge::Close),
            };
            self.heard.push((edge, *rift));
            self.burst(at, kind, which, spell);
        }
    }

    /// Tells the sounds (ADR 0135) what the last frame saw. The anchors
    /// themselves are everyone's to see and hear; whose one is goes along
    /// only for an owner the viewer is `shown`.
    fn hear(&self, moments: &mut Vec<Moment>, shown: impl Fn(usize) -> bool) {
        for &(edge, rift) in &self.heard {
            let moment = Moment::Anchor {
                edge,
                by: rift.owner.filter(|&owner| shown(owner)),
                kind: rift.kind,
                at: rift.at,
            };
            note(moments, moment);
        }
    }

    /// A body went through: from `from`, out at `to`. One opens on it where
    /// it stood, and where it comes out too, unless an anchor is there to
    /// shut behind it.
    pub(crate) fn pass(&mut self, kind: AnchorKind, hostile: bool, (from, to): (Vec3, Vec3)) {
        let out = self
            .rifts
            .iter()
            .any(|rift| rift.kind == kind && rift.at.distance(to) < CLOSE_BY);
        for at in [Some(from), (!out).then_some(to)].into_iter().flatten() {
            if self.rifts.len() < RIFTS {
                self.rifts.push(Rift {
                    at: at.with_y(0.0),
                    kind,
                    hostile,
                    age: 0.0,
                    left: f32::MAX,
                    flare: 0.0,
                    flaring: None,
                    gone: None,
                    passing: true,
                    owner: None,
                });
            }
        }
    }

    fn burst(&mut self, at: Vec3, kind: AnchorKind, which: AnchorBurst, spell: Option<SpellId>) {
        if self.bursts.len() >= RIFTS {
            self.bursts.remove(0);
        }
        self.bursts.push(Burst {
            at,
            kind,
            which,
            spell,
            age: 0.0,
        });
    }
}

/// What `rift.wesl` draws every wound of a kind with. Colours are linear.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct RiftUniform {
    /// The edge's colour, over-bright, by [ally, hostile] x [idle,
    /// flaring].
    edges: [Vec4; 4],
    /// The fine line where the glass ends, and the night behind it: the
    /// kind's look's colours.
    heart: Vec4,
    deep: Vec4,
    /// Its height, its glass's half width and its gap above the floor (m).
    size: Vec4,
}

/// How one wound stands goes to the shader as its mesh tag, so standing
/// and moving alike change no material: its width in steps of 1/256 (10
/// bits), its cut (5), its flare (8), whether it is hostile and whether it
/// flares for a spell (1 each), and a seed (7).
fn tag(rift: &Rift) -> u32 {
    let stance = rift.stance();
    let steps = |value: f32, most: u32| ((value * most as f32).round() as u32).min(most);
    let width = ((stance.width * 256.0).round() as u32).min(1023);
    let seed = (rift.at.x * 7.31 + rift.at.z * 3.77).rem_euclid(127.0) as u32;
    width
        | steps(stance.cut, 31) << 10
        | steps(stance.flare, 255) << 15
        | u32::from(rift.hostile) << 23
        | u32::from(rift.flaring.is_some()) << 24
        | seed << 25
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct RiftMaterial {
    #[uniform(0)]
    look: RiftUniform,
}

const SHADER: &str = "embedded://arena_client/rift.wesl";

impl Material for RiftMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        // The glass and what is behind it cover; the edge's halo adds.
        AlphaMode::Premultiplied
    }

    /// Drawn before the other see-through things: the effects' mesh sorts
    /// by the world's origin, so the two would change places with the view.
    fn depth_bias(&self) -> f32 {
        -1.0e4
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex = layout
            .0
            .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?;
        descriptor.vertex.buffers = vec![vertex];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub(crate) struct RiftPlugin;

impl Plugin for RiftPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "rift.wesl");
        app.add_plugins(MaterialPlugin::<RiftMaterial>::default())
            .add_systems(Startup, load);
    }
}

/// Which marker an entity draws (by order), and whether it is the wound or
/// the splinters round it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MarkerPart {
    pub(crate) index: usize,
    pub(crate) shards: bool,
}

/// The two meshes, the splinters' glass, the wounds' material by anchor
/// kind, and how many are spawned.
#[derive(Resource)]
pub(crate) struct MarkerAssets {
    wound: Handle<Mesh>,
    shards: Handle<Mesh>,
    glass: Handle<StandardMaterial>,
    wounds: Vec<Handle<RiftMaterial>>,
    spawned: usize,
}

/// The swatch for a side, idle or flaring.
fn edge(hostile: bool, flaring: bool) -> palette::Swatch {
    use palette::{EMBER_4, EMBER_5, TEAL_4, TEAL_5};
    match (hostile, flaring) {
        (false, false) => TEAL_4,
        (false, true) => TEAL_5,
        (true, false) => EMBER_4,
        (true, true) => EMBER_5,
    }
}

/// What wounds opening onto `look`'s colours are drawn with: black for a
/// kind without one.
fn uniform(look: Option<&Look>) -> RiftUniform {
    let edges = [(false, false), (false, true), (true, false), (true, true)];
    let (heart, deep) = look.map_or((Vec3::splat(0.4), Vec3::ZERO), |look| {
        (look.core, look.glow)
    });
    RiftUniform {
        edges: edges.map(|(hostile, flaring)| {
            let c = palette::color(edge(hostile, flaring)).to_linear();
            (Vec3::new(c.red, c.green, c.blue) * GLOW).extend(1.0)
        }),
        heart: heart.extend(1.0),
        deep: deep.extend(1.0),
        size: Vec4::new(HEIGHT, HALF_WIDTH, LIFT, 0.0),
    }
}

/// The wound's two quads: the upright one the shader turns to the viewer
/// (x across, y up from its foot) and the floor's (x and y on it, with z
/// told apart by z, its height).
fn wound() -> Mesh {
    let (across, floor) = (HALF_WIDTH * 1.5 + MARGIN, FLOOR_REACH);
    let (foot, top) = (-LIFT, HEIGHT * 1.02 + MARGIN);
    let positions = vec![
        [-floor, -floor, FLOOR_LIFT],
        [floor, -floor, FLOOR_LIFT],
        [floor, floor, FLOOR_LIFT],
        [-floor, floor, FLOOR_LIFT],
        [-across, foot, 0.0],
        [across, foot, 0.0],
        [across, top, 0.0],
        [-across, top, 0.0],
    ];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]))
}

/// Splinters of glass hanging round a wound: centre (degrees round it,
/// metres out, height), length, thickness and lean.
const SPLINTERS: [([f32; 3], f32, f32, f32); 7] = [
    ([15.0, 0.62, 1.62], 0.30, 0.085, 0.35),
    ([80.0, 0.50, 0.62], 0.17, 0.055, -0.6),
    ([135.0, 0.72, 1.12], 0.24, 0.075, 0.2),
    ([190.0, 0.55, 1.86], 0.15, 0.05, -0.3),
    ([235.0, 0.66, 0.78], 0.27, 0.08, 0.5),
    ([290.0, 0.52, 1.34], 0.13, 0.045, 0.9),
    ([330.0, 0.74, 0.40], 0.16, 0.06, -0.2),
];

/// Rings of corners along a splinter, and corners to a ring.
const RINGS: usize = 4;
const CORNERS: usize = 5;

/// Each splinter a lump struck off like flint: rings of corners, every one
/// pushed in or out by its own amount, all faces flat and each its own
/// shade, some scuffed pale.
fn splinters() -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut shades: Vec<[f32; 4]> = Vec::new();
    // -1 to 1, the same every time.
    let chance = |i: usize, j: usize, k: usize| {
        let n = (i * 73 + j * 19 + k * 7) as f32;
        ((n * 12.9898).sin() * 43_758.547).fract()
    };
    for (i, ([turn, out, height], length, thick, lean)) in SPLINTERS.into_iter().enumerate() {
        let turn = turn.to_radians();
        let centre = Vec3::new(turn.cos() * out, height, turn.sin() * out);
        let axes = Quat::from_euler(EulerRot::YXZ, turn * 2.3, lean, lean * 0.7);
        let corner = |ring: usize, at: usize| {
            let at = at % CORNERS;
            // Widest a third of the way up; a flat, broken blade.
            let up = (ring as f32 + 0.5 + 0.35 * chance(i, ring * 8 + at, 1)) / RINGS as f32;
            let reach = thick
                * (1.0 - (up - 0.36).abs() * 1.35)
                * (1.0 + 0.38 * chance(i, ring * 8 + at, 2));
            let angle = (at as f32 + 0.3 * chance(i, ring * 8 + at, 3)) / CORNERS as f32
                * std::f32::consts::TAU;
            let offset = Vec3::new(
                angle.cos() * reach,
                (up - 0.38) * length,
                angle.sin() * reach * 0.55,
            );
            centre + axes * offset
        };
        let tip = |up: f32, side: f32| centre + axes * Vec3::new(thick * side, up * length, 0.0);
        let mut face = |corners: [Vec3; 3]| {
            let n = shades.len() / 3;
            // Mostly black; one face in five scuffed.
            let scuffed = chance(i, n, 5) > 0.6;
            let shade = if scuffed {
                4.2
            } else {
                0.7 + 0.5 * chance(i, n, 4)
            };
            for corner in corners {
                positions.push(corner.to_array());
                shades.push([shade, shade, shade, 1.0]);
            }
        };
        for at in 0..CORNERS {
            for ring in 0..RINGS - 1 {
                let (a, b) = (corner(ring, at), corner(ring, at + 1));
                let (c, d) = (corner(ring + 1, at), corner(ring + 1, at + 1));
                face([a, c, b]);
                face([b, c, d]);
            }
            face([tip(-0.46, 0.2), corner(0, at), corner(0, at + 1)]);
            face([
                tip(0.64, -0.15),
                corner(RINGS - 1, at + 1),
                corner(RINGS - 1, at),
            ]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, shades)
    .with_computed_flat_normals()
}

fn load(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut wounds: ResMut<Assets<RiftMaterial>>,
) {
    let registry = Registry::embedded();
    let kinds = (0..AnchorKind::count()).filter_map(|i| AnchorKind::from_index(i as u8));
    let c = palette::color(palette::NIGHT_2).to_linear();
    commands.insert_resource(MarkerAssets {
        wound: meshes.add(wound()),
        shards: meshes.add(splinters()),
        // Black glass, broken: hardly any colour of its own, each face
        // its own shade.
        glass: materials.add(StandardMaterial {
            base_color: Color::linear_rgb(c.red * 0.4, c.green * 0.4, c.blue * 0.45),
            perceptual_roughness: 0.38,
            reflectance: 0.45,
            ..default()
        }),
        wounds: kinds
            .map(|kind| {
                wounds.add(RiftMaterial {
                    look: uniform(registry.anchor(kind)),
                })
            })
            .collect(),
        spawned: 0,
    });
}

/// Follows every anchor of the arena and draws each, spawning markers as
/// more are needed and hiding those not in use. Behind the loading screen a
/// tiny one is drawn, so its pipelines are ready before the first.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn place(
    mut practice: ResMut<Practice>,
    (time, ground): (Res<Time>, Option<Res<Ground>>),
    startup: Option<Res<crate::startup::State>>,
    cameras: Query<&Transform, (With<Camera3d>, Without<MarkerPart>)>,
    assets: Option<ResMut<MarkerAssets>>,
    mut commands: Commands,
    mut parts: Query<(&MarkerPart, &mut Transform, &mut Visibility)>,
    mut wounds: Query<(&MarkerPart, &mut MeshTag, &mut MeshMaterial3d<RiftMaterial>)>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    let ground = ground::under(ground);
    let markers = markers(&practice.arena);
    if !markers.is_empty() || !practice.vfx.rifts.rifts.is_empty() {
        let practice = &mut *practice;
        practice.vfx.rifts.follow(&markers, time.delta_secs());
        // Not what differs only because the world does, or time jumped.
        if practice.vfx.edges.continues(&practice.arena) {
            let mut moments = std::mem::take(&mut practice.vfx.moments);
            let shown = |owner| practice.shows(owner);
            practice.vfx.rifts.hear(&mut moments, shown);
            practice.vfx.moments = moments;
        }
    }
    let rifts = &practice.vfx.rifts.rifts;
    let sample = startup
        .filter(|startup| startup.sweep().is_some())
        .and_then(|_| cameras.iter().next())
        .map(|camera| camera.translation + camera.forward() * 4.0);
    for (part, mut transform, mut visibility) in &mut parts {
        let Some(rift) = rifts.get(part.index) else {
            match sample.filter(|_| part.index == 0) {
                Some(at) => {
                    *transform = Transform::from_translation(at).with_scale(Vec3::splat(0.01));
                    visibility.set_if_neq(Visibility::Inherited);
                }
                None => {
                    visibility.set_if_neq(Visibility::Hidden);
                }
            }
            continue;
        };
        let floor = ground.mark(rift.at, FLOOR_REACH);
        if part.shards {
            // Thrown out as it opens, then drifting round it; drawn in as
            // it shuts.
            let spread = rift.stance().width.clamp(0.01, 1.25);
            *transform = Transform::from_translation(
                rift.at + Vec3::Y * (floor + LIFT + 0.03 * (rift.age * 0.9).sin()),
            )
            .with_rotation(Quat::from_rotation_y(rift.age * 0.14))
            .with_scale(Vec3::new(spread, 0.4 + 0.6 * spread.min(1.0), spread));
        } else {
            transform.set_if_neq(Transform::from_translation(rift.at + Vec3::Y * floor));
        }
        visibility.set_if_neq(Visibility::Inherited);
    }
    for (part, mut held, mut material) in &mut wounds {
        let Some(rift) = rifts.get(part.index) else {
            continue;
        };
        held.set_if_neq(MeshTag::new(tag(rift)));
        if let Some(wanted) = assets.wounds.get(rift.kind.index())
            && material.0 != *wanted
        {
            material.0 = wanted.clone();
        }
    }
    // More anchors than markers: spawn the rest, placed next frame.
    let wanted = rifts.len().max(usize::from(sample.is_some()));
    let Some(first) = assets.wounds.first().cloned() else {
        return;
    };
    while assets.spawned < wanted {
        let index = assets.spawned;
        let common = |shards| {
            (
                MarkerPart { index, shards },
                Transform::default(),
                NotShadowCaster,
                NotShadowReceiver,
                Visibility::Hidden,
            )
        };
        commands.spawn((
            Name::new("Ground anchor"),
            common(false),
            Mesh3d(assets.wound.clone()),
            MeshMaterial3d(first.clone()),
            MeshTag::new(0),
            // The shader turns it, so its box is not where it is drawn.
            NoFrustumCulling,
        ));
        commands.spawn((
            Name::new("Ground anchor splinters"),
            common(true),
            Mesh3d(assets.shards.clone()),
            MeshMaterial3d(assets.glass.clone()),
        ));
        assets.spawned += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::anchors::{Anchor, AnchorKind, Flare};
    use arena_sim::arena::Position;
    use arena_sim::classes::Class;

    const TICK: f32 = 1.0 / arena_sim::TICKS_PER_SECOND as f32;

    fn tear() -> AnchorKind {
        AnchorKind::named("tear").unwrap()
    }

    /// The player's Tear with `left` ticks to go and the enemy's, flaring.
    fn arena_with_anchors(left: u32) -> Arena {
        let seated = Arena::seated(
            arena_map::colosseum().layout,
            &[Class::Riftcaller, Class::Riftcaller],
        )
        .unwrap();
        let mut fighters = seated.fighters().to_vec();
        let anchor = |x, z, left, flare| Anchor {
            kind: tear(),
            centre: Position { x, z },
            remaining_ticks: left,
            flare,
        };
        let flare = Flare {
            spell: SpellId::named("seam_collapse"),
            remaining_ticks: 6,
        };
        fighters[0].anchors = vec![anchor(3_000, -2_000, left, None)];
        fighters[1].anchors = vec![anchor(-1_000, 4_000, 300, Some(flare))];
        Arena::restore(seated.layout().clone(), 0, fighters, None).unwrap()
    }

    fn marker(left: u32) -> Marker {
        let kind = tear();
        Marker {
            at: Vec3::new(3.0, 0.0, -2.0),
            kind,
            hostile: false,
            flaring: None,
            owner: 0,
            age: kind.kit().lifetime_ticks - left,
            left,
        }
    }

    fn lifetime() -> u32 {
        tear().kit().lifetime_ticks
    }

    fn bursts(rifts: &Rifts) -> Vec<AnchorBurst> {
        rifts.bursts.iter().map(|burst| burst.which).collect()
    }

    #[test]
    fn each_anchor_is_a_marker_by_side_and_flare() {
        let found: Vec<_> = markers(&arena_with_anchors(200))
            .iter()
            .map(|m| (m.at, m.hostile, m.flaring.is_some(), m.left))
            .collect();
        assert_eq!(
            found,
            [
                (Vec3::new(3.0, 0.0, -2.0), false, false, 200),
                (Vec3::new(-1.0, 0.0, 4.0), true, true, 300),
            ]
        );
    }

    /// Its edge alone tells whose it is: teal or ember, idle or flaring;
    /// the night inside and the line about it are the kind's look's, the
    /// same for both sides, and violet is in the night alone.
    #[test]
    fn the_edge_is_its_sides_colour_and_the_inside_its_looks() {
        let mut rifts = Rifts::default();
        rifts.follow(&markers(&arena_with_anchors(300)), 0.1);
        let registry = Registry::embedded();
        let [own, theirs] = rifts.rifts[..] else {
            panic!("two rifts");
        };
        // The side and the spell go in the tag, which picks the edge.
        let picked = |rift: &Rift| (tag(rift) >> 23 & 3) as usize;
        let look = uniform(registry.anchor(tear()));
        let at = |bits: usize| look.edges[(bits & 1) * 2 + (bits >> 1)];
        let (o, t) = (at(picked(&own)), at(picked(&theirs)));
        assert!(o.y > o.x && o.z > o.x, "teal: {o}");
        assert!(t.x > t.y * 1.5 && t.x > t.z * 1.5, "ember: {t}");
        assert!(
            look.deep.z > look.deep.y && look.deep.x > look.deep.y,
            "violet"
        );
        let swatches = [(false, false), (false, true), (true, false), (true, true)]
            .map(|(hostile, flaring)| edge(hostile, flaring));
        for (i, swatch) in swatches.iter().enumerate() {
            assert!(!swatches[..i].contains(swatch));
        }
        // A kind with no look opens onto black.
        let plain = registry.anchor(AnchorKind::named("test_tear").unwrap());
        assert_eq!(uniform(plain).deep.truncate(), Vec3::ZERO);
    }

    /// Going through one opens another on the body where it stood, and one
    /// where it comes out only when no anchor is there to shut behind it.
    #[test]
    fn a_body_passes_through_a_wound_at_each_end() {
        let (from, at) = (Vec3::new(9.0, 0.0, 1.0), marker(lifetime()).at);
        let mut rifts = Rifts::default();
        rifts.follow(&[marker(200)], TICK);
        rifts.pass(tear(), true, (from, at));
        assert_eq!(rifts.rifts.len(), 2);
        assert_eq!((rifts.rifts[1].at, rifts.rifts[1].hostile), (from, true));
        // It opens wide and shuts, and is never taken for an anchor.
        let mut widest: f32 = 0.0;
        for _ in 0..40 {
            rifts.follow(&[], 1.0 / 60.0);
            let passing = rifts.rifts.iter().find(|rift| rift.passing);
            widest = widest.max(passing.map_or(0.0, |rift| rift.stance().width));
        }
        assert!(widest > 0.6, "{widest}");
        assert!(rifts.rifts.is_empty());
        assert_eq!(bursts(&rifts), [AnchorBurst::Close]);
        // A step forward, with no anchor near: one at each end.
        rifts.pass(tear(), false, (from, at));
        assert_eq!(rifts.rifts.len(), 2);
    }

    #[test]
    fn it_is_cut_springs_open_and_then_stands_still() {
        let mut rifts = Rifts::default();
        rifts.follow(&[marker(lifetime())], 0.01);
        assert_eq!(bursts(&rifts), [AnchorBurst::Open]);
        assert!(rifts.rifts[0].stance().width < 0.05);
        assert!(rifts.rifts[0].stance().cut < 0.5);
        let mut widest: f32 = 0.0;
        let mut left = lifetime();
        while left > lifetime() - 30 {
            left -= 1;
            rifts.follow(&[marker(left)], TICK);
            widest = widest.max(rifts.rifts[0].stance().width);
        }
        assert!(widest > 1.02 && widest < 1.3, "{widest}");
        // Nothing to upload while it waits.
        let still = rifts.rifts[0].stance();
        assert_eq!(
            still,
            Stance {
                width: 1.0,
                cut: 1.0,
                flare: 0.0
            }
        );
        rifts.follow(&[marker(left - 1)], TICK);
        assert_eq!(rifts.rifts[0].stance(), still);
        assert_eq!(bursts(&rifts), [AnchorBurst::Open], "opened once");
        // It narrows as its time runs out.
        rifts.follow(&[marker(8)], TICK);
        assert!(rifts.rifts[0].stance().width < 0.8);
    }

    #[test]
    fn one_already_standing_when_first_seen_does_not_open_again() {
        let mut rifts = Rifts::default();
        rifts.follow(&[marker(200)], 0.1);
        assert!(rifts.bursts.is_empty());
        assert_eq!(rifts.rifts[0].stance().width, 1.0);
    }

    /// Why it went is not told apart: spent, replaced and run out all shut
    /// the same; only one that flared is crushed, over its spell's reach.
    #[test]
    fn one_that_goes_shuts_and_one_that_flared_is_crushed() {
        for flaring in [None, Some(SpellId::named("seam_collapse"))] {
            let mut rifts = Rifts::default();
            let stood = Marker {
                flaring,
                ..marker(200)
            };
            rifts.follow(&[stood], 0.1);
            let before = rifts.rifts[0].stance();
            rifts.follow(&[], 0.01);
            let wanted = match flaring {
                Some(_) => AnchorBurst::Crush,
                None => AnchorBurst::Close,
            };
            assert_eq!(bursts(&rifts), [wanted]);
            assert_eq!(rifts.bursts[0].spell, flaring);
            rifts.follow(&[], 0.08);
            assert!(rifts.rifts[0].stance().width < before.width * 0.6);
            rifts.follow(&[], SHUT);
            assert!(rifts.rifts.is_empty());
            assert_eq!(rifts.bursts.len(), 1);
        }
    }

    /// The sounds hear it open, flare once, and go; whose it is only of an
    /// owner the viewer is shown. A body's own wounds say nothing here.
    #[test]
    fn what_happens_to_one_is_told_to_the_sounds_once() {
        let seam = SpellId::named("seam_collapse");
        let flaring = Marker {
            flaring: Some(seam),
            ..marker(200)
        };
        let told = |rifts: &Rifts, shown: bool| {
            let mut moments = Vec::new();
            rifts.hear(&mut moments, |_| shown);
            moments
        };
        let anchor = |edge, by| Moment::Anchor {
            edge,
            by,
            kind: tear(),
            at: marker(200).at,
        };
        let mut rifts = Rifts::default();
        rifts.follow(&[marker(lifetime())], TICK);
        assert_eq!(told(&rifts, true), [anchor(AnchorEdge::Open, Some(0))]);
        assert_eq!(told(&rifts, false), [anchor(AnchorEdge::Open, None)]);
        rifts.follow(&[marker(200)], TICK);
        assert!(told(&rifts, true).is_empty());
        rifts.follow(&[flaring], TICK);
        let flare = anchor(AnchorEdge::Flare(seam), Some(0));
        assert_eq!(told(&rifts, true), [flare]);
        rifts.follow(&[flaring], TICK);
        assert!(told(&rifts, true).is_empty());
        rifts.follow(&[], TICK);
        let crush = anchor(AnchorEdge::Crush(seam), Some(0));
        assert_eq!(told(&rifts, true), [crush]);
        rifts.pass(tear(), false, (Vec3::X * 9.0, Vec3::Z * 9.0));
        for _ in 0..40 {
            rifts.follow(&[], TICK);
            assert!(told(&rifts, true).is_empty());
        }
        // One that stood before it was first seen did not open.
        let mut rifts = Rifts::default();
        rifts.follow(&[marker(200)], TICK);
        assert!(told(&rifts, true).is_empty());
        rifts.follow(&[], TICK);
        assert_eq!(told(&rifts, true), [anchor(AnchorEdge::Close, Some(0))]);
    }

    #[test]
    fn one_flaring_swells_and_burns_brighter() {
        let mut rifts = Rifts::default();
        rifts.follow(&[marker(200)], 0.1);
        let idle = rifts.rifts[0].stance();
        let mut last = idle;
        for _ in 0..4 {
            let flaring = Some(SpellId::named("seam_collapse"));
            rifts.follow(
                &[Marker {
                    flaring,
                    ..marker(200)
                }],
                0.1,
            );
            let now = rifts.rifts[0].stance();
            assert!(now.flare > last.flare && now.width >= last.width);
            last = now;
        }
        assert!(last.flare > 0.8 && last.width > idle.width * 1.2);
    }

    /// A new one at the very spot and tick an old one went is another: the
    /// old shuts as the new opens.
    #[test]
    fn one_opened_on_anothers_spot_is_not_taken_for_it() {
        let mut rifts = Rifts::default();
        rifts.follow(&[marker(100)], 0.1);
        rifts.follow(&[marker(lifetime())], 0.01);
        assert_eq!(rifts.rifts.len(), 2);
        assert!(rifts.rifts[0].gone.is_some() && rifts.rifts[1].gone.is_none());
        assert_eq!(bursts(&rifts), [AnchorBurst::Open, AnchorBurst::Close]);
    }

    #[test]
    fn markers_are_spawned_as_needed_placed_and_hidden_when_gone() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<RiftMaterial>>()
            .init_resource::<Time>()
            .insert_resource(Practice {
                arena: arena_with_anchors(300),
                ..default()
            })
            .add_systems(Startup, load)
            .add_systems(Update, place);
        let parts = |app: &mut App| {
            let mut parts: Vec<_> = app
                .world_mut()
                .query::<(&MarkerPart, &Transform, &Visibility)>()
                .iter(app.world())
                .map(|(part, t, v)| (part.index, part.shards, t.translation, *v))
                .collect();
            parts.sort_by_key(|&(index, shards, ..)| (index, shards));
            parts
        };
        // The first frame spawns two, each a wound and its splinters; the
        // next places them.
        app.update();
        app.update();
        let shown = parts(&mut app);
        assert_eq!(shown.len(), 4);
        assert!(shown.iter().all(|(.., v)| *v == Visibility::Inherited));
        assert_eq!(shown[0].2, Vec3::new(3.0, 0.0, -2.0));
        assert_eq!(shown[2].2, Vec3::new(-1.0, 0.0, 4.0));
        let tags: std::collections::HashSet<u32> = app
            .world_mut()
            .query::<&MeshTag>()
            .iter(app.world())
            .map(|tag| tag.value >> 23 & 3)
            .collect();
        assert_eq!(tags, [0b00, 0b11].into(), "theirs is hostile and flares");
        // They close: drawn while they shut, then hidden, not despawned.
        let mut fighters = app.world().resource::<Practice>().arena.fighters().to_vec();
        for fighter in &mut fighters {
            fighter.anchors.clear();
        }
        let layout = app.world().resource::<Practice>().arena.layout().clone();
        app.world_mut().resource_mut::<Practice>().arena =
            Arena::restore(layout, 0, fighters, None).unwrap();
        app.update();
        assert!(
            parts(&mut app)
                .iter()
                .all(|(.., v)| *v == Visibility::Inherited)
        );
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(500));
        app.update();
        let gone = parts(&mut app);
        assert_eq!(gone.len(), 4);
        assert!(gone.iter().all(|(.., v)| *v == Visibility::Hidden));
    }

    #[test]
    fn its_splinters_hang_round_it_clear_of_the_glass() {
        let mesh = splinters();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        assert_eq!(points.len(), SPLINTERS.len() * CORNERS * RINGS * 6);
        for [x, y, z] in points {
            let out = x.hypot(*z);
            assert!(out > HALF_WIDTH * 0.9 && out < FLOOR_REACH, "{out}");
            assert!((0.1..HEIGHT + 0.3).contains(y), "{y}");
        }
    }

    #[test]
    fn the_wound_stands_a_little_taller_than_any_fighter() {
        let tallest = Registry::embedded().tallest();
        assert!(HEIGHT > tallest && HEIGHT < tallest + 0.25, "{tallest}");
    }
}
