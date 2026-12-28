//! Link tethers (ADR 0113, M49): a line from each unit bearing a link to
//! the link's caster while both stand. By default a thin line, teal for the
//! player's team and ember for the other (as the relay thread and the
//! ground decals), every link's placeholder. A link spell's look may ask
//! otherwise (`tether` in its `[fx.*]`, assets/data/visuals/): `hidden` draws
//! nothing, since its own aura shows the bond, faintly edged in the side's
//! colour (and the plain line when other auras crowd that look off either end, so
//! a bond is never invisible), `blood` a strand of blood: dark, wet and
//! crimson-cored, sagging and wavering, uneven in width, with slow pulses
//! running from the caster to the bearer and drops gathering under it and
//! falling, and a faint edge of the side's colour behind it.
//! Presentation only, read from the server's state. A tether
//! needs both ends shown: the server never sends a link cast by a unit
//! hidden from this player, and a hidden bearer carries no auras, so a
//! tether never tells where a hidden unit is.
//!
//! A strand is a camera-facing ribbon rebuilt every frame into its own
//! mesh, five vertices across (a crimson core in a dark body, a feathered
//! rim) over the six of its edge, unlit and alpha blended with vertex colours: the same on WebGPU and
//! WebGL2, a few hundred vertices a link.
use arena_sim::arena::Arena;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};

use crate::{
    Practice,
    arena_scene::ground::{self, Ground},
    palette,
    spell_vfx::{fx_data::TetherStyle, registry::Registry},
    world,
};

/// The line's thickness (m) and its height above the floor (waist height,
/// under the relay thread) on a body of the visuals file's `stature`: an
/// end on a unit drawn shorter or taller is lower or higher by its
/// `Statures::factor`.
const WIDTH: f32 = 0.035;
const HEIGHT: f32 = 1.1;

/// The blood strand (`tether = "blood"`), in metres and seconds. Tune it
/// here: the look of every link spell that asks for it.
///
/// Its full width at rest; a neck narrows to `NECK` of it, a pulse's crest
/// swells it by `SWELL`.
const BLOOD_WIDTH: f32 = 0.1;
const NECK: f32 = 0.28;
const SWELL: f32 = 0.75;
/// The edge in the side's colour, a soft band behind the strand: how far it
/// reaches past the strand's own feather (m), at least so much a metre from
/// the eye (about a pixel, or it breaks into dashes from afar), and its
/// opacity next to the blood at a `side_edge` of 1 (assets/data/visuals/).
const RIM: f32 = 0.008;
const RIM_FAR: f32 = 0.0011;
const RIM_ALPHA: f32 = 0.9;
/// How far an edge's colour is drawn towards its own grey.
const RIM_GREY: f32 = 0.4;
/// Vertices across a strand, and across the edge behind it.
const LANES: usize = 5;
const RIM_LANES: usize = 6;
const ACROSS: usize = RIM_LANES + LANES;
/// The length of a segment, and the most segments a strand has.
const SEGMENT: f32 = 0.16;
const MAX_SEGMENTS: usize = 160;
/// How far it hangs at its middle, a share of its span and at most
/// `MAX_SAG`; it breathes by `BREATH` of that.
const SAG: f32 = 0.05;
const MAX_SAG: f32 = 0.55;
const BREATH: f32 = 0.12;
/// How far it strays from its hang, slow waves running along it.
const WAVER: f32 = 0.05;
/// Pulses: their speed from the caster to the bearer, the space between
/// them and how long each is (half its length, a Gaussian).
const PULSE_SPEED: f32 = 2.2;
const PULSE_SPACING: f32 = 3.6;
const PULSE_LENGTH: f32 = 0.5;
/// Drops: one for each this many metres of strand (at most `MAX_DROPS`),
/// each gathering under it for `GATHER` of its cycle, then falling.
const DROP_SPACING: f32 = 2.4;
const MAX_DROPS: usize = 12;
const GATHER: f32 = 0.6;
const GRAVITY: f32 = 9.8;
/// Colours, from the palette, linear: a near-black garnet edge, the crimson
/// core at rest and at a pulse's crest (above 1 feeds the bloom on the
/// strand itself; nothing lights the floor).
const EDGE_SCALE: f32 = 0.5;
const CORE_REST: f32 = 0.85;
const CORE_CREST: f32 = 2.4;

/// One tether: from the link's bearer to its caster, whose link it is and
/// how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tether {
    pub(crate) bearer: usize,
    pub(crate) caster: usize,
    pub(crate) hostile: bool,
    pub(crate) style: TetherStyle,
}

/// Every tether `arena` holds between units `shows` lets through: each
/// standing unit bearing a link another standing unit cast, once per pair,
/// drawn as the most visible of the pair's links' styles (a strand over a
/// line over none). Hidden ones are listed too.
pub(crate) fn tethers(arena: &Arena, shows: impl Fn(usize) -> bool) -> Vec<Tether> {
    let fighters = arena.fighters();
    let own = arena.team(0);
    let standing = |unit: usize| shows(unit) && fighters.get(unit).is_some_and(|f| f.health > 0);
    let mut out: Vec<Tether> = Vec::new();
    for (bearer, fighter) in fighters.iter().enumerate() {
        if !standing(bearer) {
            continue;
        }
        for aura in fighter.auras.iter() {
            let caster = aura.caster;
            if caster == bearer || arena_sim::links::link_of(aura).is_none() || !standing(caster) {
                continue;
            }
            let style = Registry::embedded().look(aura.spell).tether;
            if let Some(tether) = out
                .iter_mut()
                .find(|tether| tether.bearer == bearer && tether.caster == caster)
            {
                tether.style = tether.style.max(style);
                continue;
            }
            out.push(Tether {
                bearer,
                caster,
                hostile: arena.team(caster) != own,
                style,
            });
        }
    }
    out
}

/// The colour a link shows its side in: the plain line, and (as
/// [`edge_color`]) the faint edge of a bond with a look of its own.
const fn side(hostile: bool) -> palette::Swatch {
    if hostile {
        palette::EMBER_4
    } else {
        palette::TEAL_4
    }
}

/// The colour of a bond's faint edge in its own look: [`side`], linear and
/// less saturated.
pub(crate) fn edge_color(hostile: bool) -> Vec3 {
    let color = linear(side(hostile));
    let grey = color.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    color.lerp(Vec3::splat(grey), RIM_GREY)
}

/// The tethers to draw: [`tethers`], but none for a bond its own look shows
/// at both ends that bear it, and the plain line for one it does not.
fn drawn(practice: &Practice) -> Vec<Tether> {
    let fighters = practice.arena.fighters();
    let unseen = |tether: &Tether| {
        fighters[tether.bearer]
            .auras
            .iter()
            .filter(|aura| {
                aura.caster == tether.caster && arena_sim::links::link_of(aura).is_some()
            })
            .any(|aura| {
                [tether.bearer, tether.caster]
                    .into_iter()
                    .any(|end| practice.vfx.edges.crowded_out(end, aura.spell))
            })
    };
    tethers(&practice.arena, |unit| practice.shows(unit))
        .into_iter()
        .filter_map(|tether| match tether.style {
            TetherStyle::Hidden => unseen(&tether).then_some(Tether {
                style: TetherStyle::Line,
                ..tether
            }),
            _ => Some(tether),
        })
        .collect()
}

/// The line's mesh and its [ally, hostile] materials, and the strands'
/// material.
#[derive(Resource)]
pub(crate) struct TetherAssets {
    line: Handle<Mesh>,
    looks: [Handle<StandardMaterial>; 2],
    blood: Handle<StandardMaterial>,
    spawned: usize,
}

/// Which drawn tether an entity draws, and its own strand mesh.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub(crate) struct TetherPart {
    index: usize,
    strand: Handle<Mesh>,
}

pub(crate) fn spawn(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> TetherAssets {
    let mut look = |swatch| {
        let c = palette::color(swatch).to_linear();
        materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba { alpha: 0.6, ..c }),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            ..default()
        })
    };
    let looks = [false, true].map(|hostile| look(side(hostile)));
    TetherAssets {
        line: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        looks,
        // Vertex colours carry the strand's colour and coverage.
        blood: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            fog_enabled: false,
            ..default()
        }),
        spawned: 0,
    }
}

/// Stretches a line, or lays a strand, along each drawn tether, spawning
/// parts as more are needed and hiding those not in use.
#[allow(clippy::type_complexity)]
pub(crate) fn place(
    (practice, statures, time): (Res<Practice>, Res<crate::stature::Statures>, Res<Time>),
    ground: Option<Res<Ground>>,
    assets: Option<ResMut<TetherAssets>>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    mut parts: Query<(
        &TetherPart,
        &mut Transform,
        &mut Visibility,
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let Some(mut assets) = assets else {
        return;
    };
    let arena = &practice.arena;
    let drawn = drawn(&practice);
    let ground = ground::under(ground);
    let at = |unit: usize| {
        let at = world(arena.fighters()[unit].position);
        at + Vec3::Y * (ground.height(at.x, at.z) + HEIGHT * statures.factor(unit))
    };
    let eye = cameras.iter().next().map(GlobalTransform::translation);
    let clock = time.elapsed_secs_wrapped();
    for (part, mut transform, mut visibility, mut mesh, mut material) in &mut parts {
        let Some(tether) = drawn.get(part.index) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let (from, to) = (at(tether.bearer), at(tether.caster));
        let length = from.distance(to);
        if length < 0.01 {
            *visibility = Visibility::Hidden;
            continue;
        }
        let (wanted_mesh, wanted_material) = match tether.style {
            TetherStyle::Blood => {
                // Seen from the camera, or from above beside the middle
                // when there is none (a test).
                let middle = (from + to) / 2.0;
                let eye = eye.unwrap_or(middle + Vec3::new(0.0, 6.0, 8.0));
                if let Some(mut strand) = meshes.get_mut(&part.strand) {
                    let seed = (tether.caster as u32) << 8 | tether.bearer as u32;
                    // Written about the middle, so the strand sorts among
                    // other blended effects by where it is.
                    let rim = edge_color(tether.hostile)
                        .extend(RIM_ALPHA * Registry::embedded().side_edge);
                    Strand::take(&mut strand).blood((to, from), middle, eye, (clock, seed), rim);
                }
                *transform = Transform::from_translation(middle);
                (part.strand.clone(), assets.blood.clone())
            }
            _ => {
                *transform = Transform::from_translation((from + to) / 2.0)
                    .looking_at(to, Vec3::Y)
                    .with_scale(Vec3::new(WIDTH, WIDTH, length));
                (
                    assets.line.clone(),
                    assets.looks[usize::from(tether.hostile)].clone(),
                )
            }
        };
        if mesh.0 != wanted_mesh {
            mesh.0 = wanted_mesh;
        }
        if material.0 != wanted_material {
            material.0 = wanted_material;
        }
        *visibility = Visibility::Inherited;
    }
    while assets.spawned < drawn.len() {
        // Starts as a real strand, so its vertex layout is every later
        // frame's.
        let mut sample = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        Strand::take(&mut sample).blood(
            (Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0)),
            Vec3::ZERO,
            Vec3::new(0.0, 4.0, 8.0),
            (0.0, 0),
            Vec4::ONE,
        );
        commands.spawn((
            Name::new("Link tether"),
            TetherPart {
                index: assets.spawned,
                strand: meshes.add(sample),
            },
            Mesh3d(assets.line.clone()),
            MeshMaterial3d(assets.looks[0].clone()),
            Transform::default(),
            // A strand's vertices move every frame, so its spawn-time
            // bounds would be stale.
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
            Visibility::Hidden,
        ));
        assets.spawned += 1;
    }
}

/// A strand's geometry, relative to its mesh's place, written into the
/// mesh it was taken from (its buffers reused frame to frame).
struct Strand<'a> {
    mesh: Option<&'a mut Mesh>,
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl<'a> Strand<'a> {
    /// The buffers of `mesh`, emptied, to be written back by [`Self::blood`].
    fn take(mesh: &'a mut Mesh) -> Self {
        let mut three = |id| match mesh.remove_attribute(id) {
            Some(VertexAttributeValues::Float32x3(mut v)) => {
                v.clear();
                v
            }
            _ => Vec::new(),
        };
        let positions = three(Mesh::ATTRIBUTE_POSITION);
        let normals = three(Mesh::ATTRIBUTE_NORMAL);
        let colors = match mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(VertexAttributeValues::Float32x4(mut v)) => {
                v.clear();
                v
            }
            _ => Vec::new(),
        };
        let indices = match mesh.remove_indices() {
            Some(Indices::U32(mut v)) => {
                v.clear();
                v
            }
            _ => Vec::new(),
        };
        Self {
            mesh: Some(mesh),
            positions,
            colors,
            normals,
            indices,
        }
    }

    /// A strand of blood from `from` (the caster) to `to` (the bearer) at
    /// `clock` seconds, seen from `eye`, its vertices about `origin`,
    /// edged in `rim` (its colour and its opacity next to the blood).
    fn blood(mut self, ends: (Vec3, Vec3), origin: Vec3, eye: Vec3, when: (f32, u32), rim: Vec4) {
        self.lay(ends, origin, eye, when, rim);
        let count = self.positions.len();
        self.normals.resize(count, [0.0, 1.0, 0.0]);
        if let Some(mesh) = self.mesh.take() {
            mesh.insert_attribute(
                Mesh::ATTRIBUTE_POSITION,
                std::mem::take(&mut self.positions),
            );
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, std::mem::take(&mut self.normals));
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, std::mem::take(&mut self.colors));
            mesh.insert_indices(Indices::U32(std::mem::take(&mut self.indices)));
        }
    }

    fn lay(
        &mut self,
        (from, to): (Vec3, Vec3),
        origin: Vec3,
        eye: Vec3,
        (clock, seed): (f32, u32),
        rim: Vec4,
    ) {
        let span = to - from;
        let length = span.length();
        if length < 0.01 {
            return;
        }
        let along = span / length;
        let across = along.cross(Vec3::Y).normalize_or(Vec3::X);
        let phase = unit(seed, 0) * std::f32::consts::TAU;
        let sag = (SAG * length).min(MAX_SAG) * (1.0 + BREATH * (clock * 1.1 + phase).sin());
        let segments = ((length / SEGMENT).ceil() as usize).clamp(8, MAX_SEGMENTS);
        let edge = linear(palette::EMBER_1) * EDGE_SCALE;
        let body = linear(palette::EMBER_2);
        let core = linear(palette::EMBER_3);
        // The strand's centre line at `t` (0 at the caster, 1 at the bearer).
        let point = |t: f32| {
            let s = t * length;
            let hang = (t * std::f32::consts::PI).sin();
            from + span * t - Vec3::Y * sag * 4.0 * t * (1.0 - t)
                + across
                    * WAVER
                    * hang
                    * ((s * 1.3 - clock * 1.9 + phase).sin() + 0.5 * (s * 2.9 + clock * 1.2).sin())
                + Vec3::Y * WAVER * 0.6 * hang * (s * 0.8 + clock * 1.4 + phase).sin()
        };
        let base = self.positions.len() as u32;
        for k in 0..=segments {
            let t = k as f32 / segments as f32;
            let s = t * length;
            let centre = point(t);
            let tangent =
                (point((t + 0.01).min(1.0)) - point((t - 0.01).max(0.0))).normalize_or(along);
            let side = tangent
                .cross(eye - centre)
                .normalize_or(tangent.any_orthonormal_vector());
            let crest = pulse(s, clock);
            // Uneven: two slow noises make necks and swellings, the ends
            // thin into the bodies.
            let lumps = 0.6 * noise(s * 0.9 - clock * 0.12, seed)
                + 0.4 * noise(s * 2.6 + clock * 0.2, seed ^ 0x51);
            let ends = smooth(s / 0.5).min(smooth((length - s) / 0.5)).max(0.4);
            let half = 0.5
                * BLOOD_WIDTH
                * (NECK + (1.0 - NECK) * smooth(lumps * 1.25))
                * ends
                * (1.0 + SWELL * crest);
            let hot = core * (CORE_REST + (CORE_CREST - CORE_REST) * crest);
            // A ragged rim: the feather's reach wanders along each side
            // (smoothly, so it never stripes like a twisted cord).
            let fray = |lane: u32| (0.8 + 0.5 * noise(s * 3.2 + clock * 0.3, seed ^ lane)) * half;
            let (left, right) = (fray(1), fray(2));
            // The side's edge lies behind the blood, never on it, and falls
            // off softly past it.
            let thin = RIM.max(RIM_FAR * eye.distance(centre));
            let lanes: [(f32, Vec3, f32); ACROSS] = [
                (-left - thin, rim.truncate(), 0.0),
                (-left - 0.3 * thin, rim.truncate(), 0.4 * rim.w),
                (-0.5 * half, rim.truncate(), rim.w),
                (0.5 * half, rim.truncate(), rim.w),
                (right + 0.3 * thin, rim.truncate(), 0.4 * rim.w),
                (right + thin, rim.truncate(), 0.0),
                (-left, edge, 0.0),
                (-0.5 * half, edge.lerp(body, 0.3), 0.95),
                (0.0, hot, 1.0),
                (0.5 * half, edge.lerp(body, 0.3), 0.95),
                (right, edge, 0.0),
            ];
            for (offset, color, alpha) in lanes {
                self.positions
                    .push((centre + side * offset - origin).to_array());
                self.colors.push(color.extend(alpha).to_array());
            }
        }
        // The edge's triangles come first, so the blood is drawn over it.
        for lanes in [0..RIM_LANES as u32, RIM_LANES as u32..ACROSS as u32] {
            for k in 0..segments as u32 {
                let [a, b] = [k, k + 1].map(|k| base + ACROSS as u32 * k);
                for lane in lanes.start..lanes.end - 1 {
                    let [a, b] = [a + lane, b + lane];
                    self.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
                }
            }
        }
        // Drops gather under the strand and fall, each on its own cycle.
        let drops = ((length / DROP_SPACING) as usize).min(MAX_DROPS);
        for drop in 0..drops as u32 {
            let t = (drop as f32 + 0.25 + 0.5 * unit(seed, drop + 7)) / drops as f32;
            let period = 1.5 + unit(seed, drop + 31);
            let cycle = (clock / period + unit(seed, drop + 53)).fract();
            let hang = point(t);
            let (radius, fall) = if cycle < GATHER {
                (0.008 + 0.018 * cycle / GATHER, 0.0)
            } else {
                let falling = (cycle - GATHER) * period;
                (0.026, 0.5 * GRAVITY * falling * falling)
            };
            let at = hang - Vec3::Y * (radius + fall);
            if at.y < 0.05 {
                continue;
            }
            self.drop(at, radius, fall, eye, origin, (edge, body, core));
        }
    }

    /// A camera-facing drop: a diamond stretched by its fall, a dark rim
    /// round a crimson heart.
    fn drop(
        &mut self,
        at: Vec3,
        radius: f32,
        fall: f32,
        eye: Vec3,
        origin: Vec3,
        (edge, body, core): (Vec3, Vec3, Vec3),
    ) {
        let right = Vec3::Y.cross(eye - at).normalize_or(Vec3::X) * radius;
        let stretch = 1.0 + (fall * 6.0).min(3.0);
        let base = self.positions.len() as u32;
        let corners = [
            (at + Vec3::Y * radius * stretch, edge, 0.9),
            (at - right, edge.lerp(body, 0.5), 0.95),
            (at, core * CORE_REST, 1.0),
            (at + right, edge.lerp(body, 0.5), 0.95),
            (at - Vec3::Y * radius * 1.2, edge, 0.95),
        ];
        for (point, color, alpha) in corners {
            self.positions.push((point - origin).to_array());
            self.colors.push(color.extend(alpha).to_array());
        }
        self.indices.extend([
            base,
            base + 1,
            base + 2,
            base,
            base + 2,
            base + 3,
            base + 4,
            base + 2,
            base + 1,
            base + 4,
            base + 3,
            base + 2,
        ]);
    }
}

/// A pulse's strength (0 to 1) at `s` metres from the caster at `clock`:
/// crests `PULSE_SPACING` apart running toward the bearer.
fn pulse(s: f32, clock: f32) -> f32 {
    let x = (s - clock * PULSE_SPEED).rem_euclid(PULSE_SPACING);
    let near = x.min(PULSE_SPACING - x) / PULSE_LENGTH;
    (-near * near).exp()
}

fn linear(swatch: palette::Swatch) -> Vec3 {
    let c = palette::color(swatch).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

/// Smoothstep of `x` clamped to 0 to 1.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Smooth value noise in 0 to 1.
fn noise(x: f32, seed: u32) -> f32 {
    let cell = x.floor();
    let i = cell as i32 as u32;
    let f = smooth(x - cell);
    unit(seed, i) * (1.0 - f) + unit(seed, i.wrapping_add(1)) * f
}

/// A hash of two words in 0 to 1.
fn unit(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0xc2b2_ae35).rotate_left(16);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::{ArenaCommand, Position};
    use arena_sim::classes::Class;
    use arena_sim::spells::SpellId;

    fn match_of(count: usize) -> Arena {
        let layout = arena_map::colosseum().layout;
        let arena = Arena::seated(layout.clone(), &vec![Class::TestMelee; count]).unwrap();
        let mut fighters = arena.fighters().to_vec();
        for (actor, fighter) in fighters.iter_mut().enumerate() {
            fighter.position = Position {
                x: 0,
                z: -15_000 + actor as i32 * 1_200,
            };
        }
        let mut arena = Arena::restore(layout, 0, fighters, None).unwrap();
        arena.set_auto_attacks(false);
        arena
    }

    fn cast(arena: &mut Arena, actor: usize, spell: &str, target: usize) {
        let events = arena.step(&[ArenaCommand::Cast {
            actor,
            spell: SpellId::named(spell),
            target: Some(target),
        }]);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, arena_sim::arena::ArenaEvent::Rejected { .. })),
            "{events:?}"
        );
    }

    #[test]
    fn a_bond_draws_one_tether_and_none_to_a_hidden_or_fallen_end() {
        let mut arena = match_of(4);
        assert!(tethers(&arena, |_| true).is_empty());
        cast(&mut arena, 0, "test_kinbond", 2);
        assert_eq!(
            tethers(&arena, |_| true),
            vec![Tether {
                bearer: 2,
                caster: 0,
                hostile: false,
                style: TetherStyle::Line,
            }]
        );
        // An enemy's link is ember.
        cast(&mut arena, 1, "test_kinbond", 3);
        assert!(
            tethers(&arena, |_| true)
                .iter()
                .any(|tether| tether.caster == 1 && tether.bearer == 3 && tether.hostile)
        );
        // Either end hidden from this player: no tether to it.
        assert!(
            tethers(&arena, |unit| unit != 0)
                .iter()
                .all(|tether| tether.caster != 0)
        );
        assert!(
            tethers(&arena, |unit| unit != 2)
                .iter()
                .all(|tether| tether.bearer != 2)
        );
        // Its caster fallen: none.
        let mut fighters = arena.fighters().to_vec();
        fighters[0].health = 1;
        fighters[1].gcd_remaining = 0;
        let mut arena =
            Arena::restore(arena_map::colosseum().layout, arena.tick(), fighters, None).unwrap();
        arena.set_auto_attacks(false);
        cast(&mut arena, 1, "pulse", 0);
        assert_eq!(arena.fighters()[0].health, 0);
        assert!(
            tethers(&arena, |_| true)
                .iter()
                .all(|tether| tether.caster != 0)
        );
    }

    #[test]
    fn a_group_link_draws_each_member_to_its_caster_once() {
        let mut arena = match_of(6);
        cast(&mut arena, 0, "test_communion", 0);
        let mut drawn: Vec<(usize, usize)> = tethers(&arena, |_| true)
            .iter()
            .map(|tether| (tether.bearer, tether.caster))
            .collect();
        drawn.sort_unstable();
        assert_eq!(drawn, vec![(2, 0), (4, 0)]);
    }

    /// `count` Bloodbinders in a row, 1.2 m apart.
    fn bloodbinders(count: usize) -> Arena {
        let layout = arena_map::colosseum().layout;
        let arena = Arena::seated(layout.clone(), &vec![Class::Bloodbinder; count]).unwrap();
        let mut fighters = arena.fighters().to_vec();
        for (actor, fighter) in fighters.iter_mut().enumerate() {
            fighter.position = Position {
                x: 0,
                z: -15_000 + actor as i32 * 1_200,
            };
        }
        let mut arena = Arena::restore(layout, 0, fighters, None).unwrap();
        arena.set_auto_attacks(false);
        arena
    }

    /// `arena` again, its global cooldowns over.
    fn rested(arena: &Arena) -> Arena {
        let mut fighters = arena.fighters().to_vec();
        for fighter in &mut fighters {
            fighter.gcd_remaining = 0;
        }
        let mut arena =
            Arena::restore(arena_map::colosseum().layout, arena.tick(), fighters, None).unwrap();
        arena.set_auto_attacks(false);
        arena
    }

    #[test]
    fn a_link_is_drawn_as_its_looks_tether_asks() {
        let styles = |arena: &Arena| -> Vec<(usize, usize, TetherStyle)> {
            let mut drawn: Vec<_> = tethers(arena, |_| true)
                .iter()
                .map(|t| (t.bearer, t.caster, t.style))
                .collect();
            drawn.sort_unstable_by_key(|&(bearer, caster, _)| (bearer, caster));
            drawn
        };
        // Kinbond's look asks for blood.
        let mut bond = bloodbinders(4);
        cast(&mut bond, 0, "kinbond", 2);
        assert_eq!(styles(&bond), vec![(2, 0, TetherStyle::Blood)]);
        // Communion of Blood's for none: listed, never drawn.
        let mut communion = bloodbinders(4);
        cast(&mut communion, 0, "communion_of_blood", 0);
        assert_eq!(styles(&communion), vec![(2, 0, TetherStyle::Hidden)]);
        // Both on one pair: the strand shows.
        let mut both = rested(&bond);
        cast(&mut both, 0, "communion_of_blood", 0);
        assert_eq!(styles(&both), vec![(2, 0, TetherStyle::Blood)]);
        // A look that says nothing keeps the placeholder line.
        let mut plain = match_of(4);
        cast(&mut plain, 0, "test_kinbond", 2);
        assert_eq!(styles(&plain), vec![(2, 0, TetherStyle::Line)]);
    }

    fn strand_at(from: Vec3, to: Vec3, eye: Vec3, clock: f32) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        let rim = edge_color(false).extend(0.3);
        Strand::take(&mut mesh).blood((from, to), Vec3::ZERO, eye, (clock, 0x0102), rim);
        mesh
    }

    fn lanes(mesh: &Mesh) -> (Vec<Vec3>, Vec<[f32; 4]>) {
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        let positions = positions.as_float3().unwrap().iter();
        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("no colours");
        };
        (
            positions.map(|p| Vec3::from_array(*p)).collect(),
            colors.clone(),
        )
    }

    #[test]
    fn a_blood_strand_hangs_wavers_is_uneven_and_valid() {
        let (from, to) = (Vec3::new(0.0, 1.1, 0.0), Vec3::new(8.0, 1.1, 0.0));
        let eye = Vec3::new(4.0, 7.0, 10.0);
        let mesh = strand_at(from, to, eye, 3.0);
        let (positions, colors) = lanes(&mesh);
        let segments = ((8.0 / SEGMENT).ceil() as usize).clamp(8, MAX_SEGMENTS);
        let ribbon = ACROSS * (segments + 1);
        assert!(positions.len() >= ribbon && positions.len() <= ribbon + 5 * MAX_DROPS);
        assert_eq!(positions.len(), colors.len());
        assert_eq!(
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().len(),
            positions.len()
        );
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("no indices");
        };
        assert_eq!(indices.len() % 3, 0);
        assert!(indices.iter().all(|&i| (i as usize) < positions.len()));
        assert!(positions.iter().all(|p| p.is_finite()));
        assert!(colors.iter().flatten().all(|c| c.is_finite() && *c >= 0.0));
        // Its ends are at the two units, and it hangs between them.
        let core: Vec<Vec3> = (0..=segments)
            .map(|k| positions[ACROSS * k + RIM_LANES + 2])
            .collect();
        assert!(core[0].distance(from) < 1e-3 && core[segments].distance(to) < 1e-3);
        let middle = core[segments / 2];
        assert!(middle.y < 1.1 - 0.5 * (SAG * 8.0), "{middle}");
        assert!(middle.y > 1.1 - 2.0 * MAX_SAG);
        // A crimson core inside a dark body, feathered away; the side's edge
        // is drawn before it, so behind the blood, no stronger than asked,
        // reaching little past it and fading out.
        assert!((indices[0] as usize) < RIM_LANES);
        for k in 0..=segments {
            let across = &colors[ACROSS * k..][..ACROSS];
            let (rim, blood) = across.split_at(RIM_LANES);
            let [edge, inner, heart] = [blood[0], blood[1], blood[2]];
            assert_eq!((edge[3], blood[LANES - 1][3]), (0.0, 0.0));
            assert!(inner[3] > 0.9 && heart[3] == 1.0);
            assert!(
                heart[0] > inner[0] && heart[0] > heart[1] * 3.0,
                "red, not pink"
            );
            for c in rim {
                assert_eq!(Vec3::new(c[0], c[1], c[2]), edge_color(false));
                assert!(c[3] <= 0.3);
            }
            assert_eq!((rim[0][3], rim[RIM_LANES - 1][3]), (0.0, 0.0));
            let wide = positions[ACROSS * k].distance(positions[ACROSS * k + RIM_LANES]);
            assert!(wide < 0.02, "thin: {wide}");
        }
        // Uneven: necks and swellings, never a clean even line.
        let widths: Vec<f32> = (0..=segments)
            .map(|k| ACROSS * k + RIM_LANES)
            .map(|at| positions[at + 1].distance(positions[at + 3]))
            .collect();
        let (thin, thick) = widths
            .iter()
            .fold((f32::MAX, 0.0f32), |(a, b), &w| (a.min(w), b.max(w)));
        assert!(thick > 1.6 * thin, "{thin} {thick}");
        assert!(thick < 2.0 * BLOOD_WIDTH);
        // It moves: another moment draws it elsewhere.
        assert_ne!(lanes(&strand_at(from, to, eye, 3.4)).0, positions);
    }

    #[test]
    fn pulses_run_from_the_caster_to_the_bearer() {
        let crest = |clock: f32| {
            (0..360)
                .map(|step| step as f32 * 0.01)
                .max_by(|a, b| pulse(*a, clock).total_cmp(&pulse(*b, clock)))
                .unwrap()
        };
        let (early, late) = (crest(0.2), crest(0.6));
        assert!(late > early, "{early} {late}");
        assert!((late - early - 0.4 * PULSE_SPEED).abs() < 0.05);
        // A low steady line between the crests, never gone.
        assert!(pulse(PULSE_SPACING / 2.0, 0.0) < 0.01);
        assert!((pulse(0.0, 0.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn each_tether_is_placed_as_its_style_and_hidden_when_gone() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<crate::stature::Statures>()
            .add_systems(Update, place);
        let mut bond = bloodbinders(4);
        cast(&mut bond, 0, "kinbond", 2);
        app.insert_resource(Practice {
            arena: bond,
            ..default()
        });
        let world = app.world_mut();
        let assets = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            world.resource_scope(|_, mut materials: Mut<Assets<StandardMaterial>>| {
                spawn(&mut meshes, &mut materials)
            })
        });
        let (line, blood) = (assets.line.clone(), assets.blood.clone());
        app.world_mut().insert_resource(assets);
        let parts = |app: &mut App| {
            let world = app.world_mut();
            world
                .query::<(
                    &TetherPart,
                    &Transform,
                    &Visibility,
                    &Mesh3d,
                    &MeshMaterial3d<StandardMaterial>,
                )>()
                .iter(world)
                .map(|(part, t, v, m, s)| (part.clone(), *t, *v, m.0.clone(), s.0.clone()))
                .collect::<Vec<_>>()
        };
        // Spawned on the first frame, laid on the next.
        app.update();
        app.update();
        let [(part, transform, visibility, mesh, material)] = &parts(&mut app)[..] else {
            panic!("one tether");
        };
        assert_eq!(*visibility, Visibility::Inherited);
        assert_eq!(*material, blood);
        assert_eq!(*mesh, part.strand);
        assert_ne!(*mesh, line);
        // Placed at its middle, its vertices about it.
        assert!((transform.translation.z - (-15.0 + 1.2)).abs() < 1e-3);
        let vertices = app
            .world()
            .resource::<Assets<Mesh>>()
            .get(&part.strand)
            .unwrap()
            .count_vertices();
        assert!(vertices > LANES * 8, "{vertices}");
        // A Communion alone draws nothing.
        let mut communion = bloodbinders(4);
        cast(&mut communion, 0, "communion_of_blood", 0);
        app.world_mut().resource_mut::<Practice>().arena = communion;
        app.update();
        assert!(
            parts(&mut app)
                .iter()
                .all(|(.., visibility, _, _)| *visibility == Visibility::Hidden)
        );
        // The placeholder line, in its side's colour.
        let mut plain = match_of(4);
        cast(&mut plain, 0, "test_kinbond", 2);
        app.world_mut().resource_mut::<Practice>().arena = plain;
        app.update();
        let shown = parts(&mut app);
        let (_, transform, visibility, mesh, _) = &shown[0];
        assert_eq!(*visibility, Visibility::Inherited);
        assert_eq!(*mesh, line);
        assert!((transform.scale.x - WIDTH).abs() < 1e-6);
    }

    /// A Communion whose look other auras keep off either end that bears it
    /// falls back to the plain line in its side's colour.
    #[test]
    fn a_bond_whose_look_is_crowded_out_draws_the_plain_line() {
        let mut arena = bloodbinders(4);
        cast(&mut arena, 0, "communion_of_blood", 0);
        cast(&mut arena, 1, "communion_of_blood", 1);
        let mut practice = Practice { arena, ..default() };
        let communion = SpellId::named("communion_of_blood");
        // Just laid, not drawn yet: no line flashes up before its look.
        assert!(drawn(&practice).is_empty());
        let edges = |practice: &mut Practice, bare: Option<usize>| {
            let fighters = practice.arena.fighters().to_vec();
            practice.vfx.edges.show_for_tests(&fighters, |actor| {
                (Some(actor) != bare).then_some(communion)
            });
        };
        edges(&mut practice, None);
        assert!(drawn(&practice).is_empty(), "its look shows it");
        for (bare, hostile) in [(2, false), (3, true)] {
            edges(&mut practice, Some(bare));
            assert_eq!(
                drawn(&practice),
                vec![Tether {
                    bearer: bare,
                    caster: bare - 2,
                    hostile,
                    style: TetherStyle::Line,
                }]
            );
        }
    }
}
