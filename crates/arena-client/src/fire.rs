//! Live fire in the hub ([ADR 0086](../../../docs/decisions/0086-live-fire.md)):
//! real flames where a building's model marks one. Presentation only.
//!
//! A procedural building's GLB carries an empty node named `fx-fire` (a
//! hearth, the forge, a brazier), `fx-candle`, `fx-cold`, `fx-lamp` or `fx-smoke`, scaled
//! to its size: a fire's bed width or a candle flame's height in metres, or
//! a cold light's or a lamp's strength. The first two each get a mesh of
//! soft additive blobs rebuilt every frame, the way the Pulse lightning is
//! drawn. Flames rise from the bed, sway, narrow to a tip and cool from
//! yellow-white through orange to deep red; a few sparks drift up over a
//! fire; a candle burns as one steady, flickering teardrop. A fire also gets
//! a warm light that flickers on the walls round it. A cold light and a lamp
//! are light alone, pale or warm and steady (ADR 0195). Fires, candles and
//! chimneys (`fx-smoke`) smoke, and the air glows round a light
//! (`vapour.rs`). Every particle is a
//! pure function of the time and its index, so nothing is simulated or kept.
use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

/// What a marked node burns as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Fire,
    Candle,
    /// A pale light with no flame.
    Cold,
    /// A warm light with no flame: a lamp's, or a lit room's at its door.
    Lamp,
    /// Smoke with no fire to be seen: a chimney's.
    Smoke,
}

impl Kind {
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        if name.starts_with("fx-fire") {
            Some(Self::Fire)
        } else if name.starts_with("fx-candle") {
            Some(Self::Candle)
        } else if name.starts_with("fx-cold") {
            Some(Self::Cold)
        } else if name.starts_with("fx-lamp") {
            Some(Self::Lamp)
        } else if name.starts_with("fx-smoke") {
            Some(Self::Smoke)
        } else {
            None
        }
    }

    /// Beyond this many metres from the camera the effect isn't drawn.
    fn reach(self) -> f32 {
        match self {
            Self::Fire => 90.0,
            Self::Candle => 30.0,
            Self::Cold | Self::Lamp | Self::Smoke => 0.0,
        }
    }
}

/// Flame blobs a fire draws at once.
const FLAMES: u32 = 26;
/// Sparks over a fire.
const SPARKS: u32 = 9;
/// A fire's flames reach this many times its bed's width.
const FLAME_HEIGHT: f32 = 1.2;
/// Each blob is a fan of this many triangles, opaque at its centre and clear
/// at its rim, so it needs no texture.
const RIM: u32 = 8;
/// A lick of flame's outline has this many corners.
const TONGUE: u32 = 12;
/// A fire's light: lumens per metre of bed, and its reach.
const LIGHT_LUMENS: f32 = 1_150_000.0;
const LIGHT_RANGE: f32 = 16.0;
/// A lamp's, per unit of its size.
const LAMP_LUMENS: f32 = 360_000.0;
const LAMP_RANGE: f32 = 15.0;
/// A cold light's lumens per metre, its reach and its colour.
const COLD_LUMENS: f32 = 70_000.0;
const COLD_RANGE: f32 = 15.0;
const COLD: crate::palette::Swatch = crate::palette::SKY_6;
/// Lights farther than this from the camera are off. An arena map's own
/// fires, like its flames, are never too far: there are few, all of it is in
/// view at once, and one that came on in a fight would be seen to.
const LIGHT_REACH: f32 = 75.0;

/// The particle mesh drawn for a marked node, its child.
#[derive(Component)]
pub(crate) struct Flames {
    kind: Kind,
    seed: u32,
    mesh: Handle<Mesh>,
}

/// A fire's light, a child of its node.
#[derive(Component)]
pub(crate) struct Firelight {
    kind: Kind,
    seed: u32,
}

/// Gives each marked node its flames (and a fire its light) as its model
/// spawns.
pub(crate) fn tag(
    mut commands: Commands,
    named: Query<(Entity, &Name), Added<Name>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut material: Local<Option<Handle<StandardMaterial>>>,
    vapours: Option<Res<crate::vapour::Vapours>>,
) {
    for (entity, name) in &named {
        let Some(kind) = Kind::from_name(name.as_str()) else {
            continue;
        };
        if let Some(vapours) = &vapours {
            if matches!(kind, Kind::Fire | Kind::Candle | Kind::Smoke) {
                commands
                    .entity(entity)
                    .with_child(vapours.smoke(kind == Kind::Candle));
            }
            if matches!(kind, Kind::Fire | Kind::Cold | Kind::Lamp) {
                commands
                    .entity(entity)
                    .with_child(vapours.glow(kind == Kind::Cold));
            }
        }
        if kind == Kind::Smoke {
            continue;
        }
        if matches!(kind, Kind::Cold | Kind::Lamp) {
            let light = if kind == Kind::Cold {
                light(kind, 0, COLD, COLD_RANGE, 0.0)
            } else {
                light(kind, 0, crate::palette::GOLD_3, LAMP_RANGE, 0.0)
            };
            commands.entity(entity).with_child(light);
            continue;
        }
        let material = material
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    // Vertex colours carry the HDR colour; additive blending
                    // premultiplies by their alpha.
                    base_color: Color::WHITE,
                    alpha_mode: AlphaMode::Add,
                    unlit: true,
                    double_sided: true,
                    cull_mode: None,
                    fog_enabled: false,
                    ..default()
                })
            })
            .clone();
        let seed = hash(entity.index_u32(), 0x00f1_4e5d);
        // A real blob, so the mesh's vertex layout is the one every frame writes.
        let mut sample = Blobs::default();
        sample.blob(Vec3::ZERO, Vec3::X, Vec3::Y, 0.1, 0.1, Vec3::ONE, 0.0);
        let mesh = meshes.add(sample.into_mesh());
        commands.entity(entity).with_children(|node| {
            node.spawn((
                Name::new("Hub fire"),
                Flames {
                    kind,
                    seed,
                    mesh: mesh.clone(),
                },
                Mesh3d(mesh),
                MeshMaterial3d(material),
                // Vertices are rewritten every frame, so spawn-time bounds
                // would be stale.
                Transform::default(),
                NoFrustumCulling,
                NotShadowCaster,
                NotShadowReceiver,
                Visibility::Hidden,
            ));
            if kind == Kind::Fire {
                // Well over the flames, so the floor round the bowl lies in its
                // light and the bowl's own stone does not burn out (the node
                // is scaled to the bed's width).
                node.spawn(light(kind, seed, crate::palette::GOLD_3, LIGHT_RANGE, 3.4));
            }
        });
    }
}

/// A marked node's light, dark until [`draw`] lights it.
fn light(
    kind: Kind,
    seed: u32,
    colour: crate::palette::Swatch,
    range: f32,
    up: f32,
) -> impl Bundle {
    (
        Name::new("Hub firelight"),
        Firelight { kind, seed },
        PointLight {
            color: crate::palette::color(colour),
            intensity: 0.0,
            range,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, up, 0.0),
        Visibility::Hidden,
    )
}

/// Redraws every fire near the camera and flickers its light. Runs after
/// transform propagation, so the flames face this frame's camera.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn draw(
    time: Res<Time>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    nodes: Query<&GlobalTransform, Without<Flames>>,
    parents: Query<&ChildOf>,
    venue: Query<(), With<crate::venue::VenueEntity>>,
    mut flames: Query<(&Flames, &ChildOf, &mut Visibility)>,
    mut lights: Query<(&Firelight, &ChildOf, &mut PointLight, &mut Visibility), Without<Flames>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Ok(eye) = cameras.single().map(GlobalTransform::translation) else {
        return;
    };
    let t = time.elapsed_secs_wrapped();
    let of_a_map = |node: Entity| parents.iter_ancestors(node).any(|at| venue.contains(at));
    for (flame, child_of, mut visibility) in &mut flames {
        let Ok(node) = nodes.get(child_of.parent()) else {
            continue;
        };
        let origin = node.translation();
        let near = origin.distance(eye) < flame.kind.reach() || of_a_map(child_of.parent());
        let next = if near {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
        if !near {
            continue;
        }
        let size = node.scale().x.abs().max(0.01);
        let mut blobs = Blobs::default();
        match flame.kind {
            Kind::Fire => blobs.fire(origin, eye, size, flame.seed, t),
            Kind::Candle => blobs.candle(origin, eye, size, flame.seed, t),
            Kind::Cold | Kind::Lamp | Kind::Smoke => {}
        }
        // Written in the node's own space (the mesh is its child at rest).
        let to_local = node.affine().inverse();
        for position in &mut blobs.positions {
            *position = to_local.transform_point3(Vec3::from(*position)).to_array();
        }
        if let Some(mut mesh) = meshes.get_mut(&flame.mesh) {
            blobs.write(&mut mesh);
        }
    }
    for (light, child_of, mut point, mut visibility) in &mut lights {
        let Ok(node) = nodes.get(child_of.parent()) else {
            continue;
        };
        let near = node.translation().distance(eye) < LIGHT_REACH || of_a_map(child_of.parent());
        let next = if near {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
        if near {
            let size = node.scale().x.abs();
            point.intensity = size
                * match light.kind {
                    Kind::Cold => COLD_LUMENS,
                    Kind::Lamp => LAMP_LUMENS,
                    _ => LIGHT_LUMENS * flicker(light.seed, t),
                };
        }
    }
}

/// A fire's brightness, 0.7 to 1.05: a slow breath with faster licks on it.
pub(crate) fn flicker(seed: u32, t: f32) -> f32 {
    let phase = (seed % 997) as f32;
    0.88 + 0.09 * (t * 2.3 + phase).sin()
        + 0.05 * (t * 9.7 + phase * 1.7).sin()
        + 0.03 * (t * 23.1 + phase * 0.3).sin()
}

/// The colour of flame `age` (0 at its birth, 1 as it dies): linear HDR,
/// yellow-white, orange, deep red.
pub(crate) fn flame_colour(age: f32) -> Vec3 {
    let stops = [
        (0.0, Vec3::new(2.2, 1.0, 0.24)),
        (0.3, Vec3::new(2.0, 0.55, 0.08)),
        (0.65, Vec3::new(1.15, 0.22, 0.03)),
        (1.0, Vec3::new(0.35, 0.06, 0.01)),
    ];
    let age = age.clamp(0.0, 1.0);
    for pair in stops.windows(2) {
        let ((a, from), (b, to)) = (pair[0], pair[1]);
        if age <= b {
            return from.lerp(to, (age - a) / (b - a));
        }
    }
    stops[stops.len() - 1].1
}

#[derive(Default)]
pub(crate) struct Blobs {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Blobs {
    /// A fire `size` metres across at `origin`, seen from `eye` at time `t`.
    pub fn fire(&mut self, origin: Vec3, eye: Vec3, size: f32, seed: u32, t: f32) {
        let right = Vec3::Y.cross(eye - origin).normalize_or(Vec3::X);
        let height = FLAME_HEIGHT * size;
        // A dim glow filling the base, breathing with the light.
        self.blob(
            origin + Vec3::Y * 0.2 * height,
            right,
            Vec3::Y,
            0.55 * size,
            0.3 * height,
            Vec3::new(1.2, 0.45, 0.1),
            0.22 * flicker(seed, t),
        );
        for i in 0..FLAMES {
            let mut first = Rng::new(hash(seed, i));
            let life = (0.5 + 0.35 * first.unit()) * (0.8 + 0.2 * size.sqrt());
            let clock = t / life + first.unit();
            let age = clock.fract();
            // Each rebirth starts somewhere new on the bed.
            let mut born = Rng::new(hash(seed ^ i.rotate_left(9), clock.floor() as u32));
            let angle = born.unit() * TAU;
            let radius = born.unit().sqrt() * 0.42 * size;
            let start = Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius);
            let reach = height * (0.65 + 0.5 * born.unit());
            let i = i as f32;
            let sway = Vec3::new((t * 6.1 + i * 1.7).sin(), 0.0, (t * 4.9 + i * 2.3).cos())
                * 0.08
                * size
                * age;
            let centre =
                origin + start * (1.0 - 0.7 * age) + Vec3::Y * reach * age.powf(0.85) + sway;
            let width = 0.15 * size * (1.0 - 0.6 * age) * (0.7 + 0.6 * born.unit());
            let fade = 0.46 * (age / 0.12).min(1.0) * (1.0 - age).powf(1.1);
            let lean = right * (t * 5.3 + i * 2.1).sin() * 0.7 * width;
            self.tongue(centre, right, lean, width, flame_colour(age), fade);
        }
        for i in 0..SPARKS {
            let mut first = Rng::new(hash(seed ^ 0x5a5a, i));
            let life = 1.3 + 0.9 * first.unit();
            let clock = t / life + first.unit();
            let age = clock.fract();
            let mut born = Rng::new(hash(seed ^ 0xa5a5 ^ i, clock.floor() as u32));
            // Not every rebirth throws a spark.
            if born.unit() > 0.6 {
                continue;
            }
            let angle = born.unit() * TAU;
            let start = Vec3::new(angle.cos(), 0.0, angle.sin()) * born.unit() * 0.3 * size;
            let drift = Vec3::new(born.signed(), 0.0, born.signed()) * 0.4 * size;
            let rise = (1.4 + 1.4 * born.unit()) * size.max(0.5);
            let i = i as f32;
            let wander = Vec3::new((t * 3.1 + i).sin(), 0.0, (t * 2.7 + i * 1.3).cos()) * 0.06;
            let centre = origin + start + drift * age + Vec3::Y * rise * age + wander * age;
            let twinkle = 0.55 + 0.45 * (t * 21.0 + i * 3.7).sin();
            self.blob(
                centre,
                right,
                Vec3::Y,
                0.022,
                0.03,
                Vec3::new(5.0, 2.1, 0.45),
                twinkle * (1.0 - age),
            );
        }
    }

    /// A candle flame `size` metres high standing on `origin`.
    pub fn candle(&mut self, origin: Vec3, eye: Vec3, size: f32, seed: u32, t: f32) {
        let right = Vec3::Y.cross(eye - origin).normalize_or(Vec3::X);
        let phase = (seed % 101) as f32;
        let stretch = 1.0 + 0.08 * (t * 13.0 + phase).sin() + 0.05 * (t * 31.0 + phase).sin();
        let lean = right * 0.04 * size * (t * 2.1 + phase).sin();
        let height = size * stretch;
        self.blob(
            origin + Vec3::Y * 0.5 * height + lean,
            right,
            Vec3::Y,
            0.32 * size,
            0.6 * height,
            Vec3::new(2.2, 0.8, 0.18),
            0.55,
        );
        self.blob(
            origin + Vec3::Y * 0.42 * height + lean * 0.6,
            right,
            Vec3::Y,
            0.16 * size,
            0.4 * height,
            Vec3::new(4.0, 3.0, 1.5),
            0.9,
        );
    }

    /// A lick of flame at `centre`: round below, drawn out to a point above
    /// that leans by `lean`; bright inside, its edge soft but close.
    fn tongue(
        &mut self,
        centre: Vec3,
        right: Vec3,
        lean: Vec3,
        half_width: f32,
        colour: Vec3,
        alpha: f32,
    ) {
        if alpha <= 0.0 {
            return;
        }
        let base = self.positions.len() as u32;
        self.positions
            .push((centre - Vec3::Y * 0.3 * half_width).to_array());
        self.colors.push(colour.extend(alpha).to_array());
        for (scale, share, tint) in [(0.68, 0.75, 0.9), (1.0, 0.0, 0.5)] {
            for k in 0..TONGUE {
                let (sin, cos) = (k as f32 * TAU / TONGUE as f32).sin_cos();
                let over = sin.max(0.0);
                let across = cos * half_width * (1.0 - 0.6 * over);
                let up = half_width
                    * if sin > 0.0 {
                        3.4 * sin * sin
                    } else {
                        1.1 * sin
                    };
                let at = centre + (right * across + Vec3::Y * up + lean * over * over) * scale;
                self.positions.push(at.to_array());
                self.colors
                    .push((colour * tint).extend(alpha * share).to_array());
            }
        }
        for k in 0..TONGUE {
            let next = (k + 1) % TONGUE;
            let (a, b) = (base + 1 + k, base + 1 + next);
            self.indices
                .extend([base, a, b, a, a + TONGUE, b + TONGUE, a, b + TONGUE, b]);
        }
    }

    /// A soft ellipse at `centre` facing the camera: `right` and `up` its
    /// axes, `colour` at full strength in the middle, clear at the rim.
    #[allow(clippy::too_many_arguments)]
    pub fn blob(
        &mut self,
        centre: Vec3,
        right: Vec3,
        up: Vec3,
        half_width: f32,
        half_height: f32,
        colour: Vec3,
        alpha: f32,
    ) {
        if alpha <= 0.0 && !self.positions.is_empty() {
            return;
        }
        let base = self.positions.len() as u32;
        self.positions.push(centre.to_array());
        self.colors.push(colour.extend(alpha).to_array());
        for k in 0..RIM {
            let angle = k as f32 * TAU / RIM as f32;
            let at = centre + right * angle.cos() * half_width + up * angle.sin() * half_height;
            self.positions.push(at.to_array());
            self.colors.push((colour * 0.6).extend(0.0).to_array());
        }
        for k in 0..RIM {
            self.indices
                .extend([base, base + 1 + k, base + 1 + (k + 1) % RIM]);
        }
    }

    fn into_mesh(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        self.write(&mut mesh);
        mesh
    }

    fn write(self, mesh: &mut Mesh) {
        let count = self.positions.len();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count]);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
    }
}

/// A small xorshift generator: decoration only.
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(hash(seed, 0x9e37_79b9) | 1)
    }
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// In [0, 1).
    fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
    /// In [-1, 1).
    fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

fn hash(a: u32, b: u32) -> u32 {
    let mut x = a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0xc2b2_ae35).rotate_left(16);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing of a map's comes on as the camera nears it; the hub's still
    /// rest when far.
    #[test]
    fn a_maps_fires_burn_across_the_whole_of_it() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.init_resource::<Time>();
        world.init_resource::<Assets<Mesh>>();
        world.spawn((Camera3d::default(), GlobalTransform::default()));
        let mut lamp = |map: bool| {
            let model = world.spawn_empty().id();
            if map {
                world.entity_mut(model).insert(crate::venue::VenueEntity);
            }
            let far = GlobalTransform::from_xyz(96.0, 0.0, 0.0);
            let node = world.spawn((far, ChildOf(model))).id();
            let light = light(Kind::Lamp, 0, crate::palette::GOLD_3, LAMP_RANGE, 0.0);
            let light = world.spawn((light, ChildOf(node))).id();
            let flames = Flames {
                kind: Kind::Candle,
                seed: 1,
                mesh: Handle::default(),
            };
            let flames = world
                .spawn((flames, Visibility::Hidden, ChildOf(node)))
                .id();
            [light, flames]
        };
        let (map, hub) = (lamp(true), lamp(false));
        world.run_system_once(draw).unwrap();
        for (lit, off) in map.into_iter().zip(hub) {
            assert_eq!(world.get::<Visibility>(lit), Some(&Visibility::Inherited));
            assert_eq!(world.get::<Visibility>(off), Some(&Visibility::Hidden));
        }
    }

    #[test]
    fn marked_nodes_name_their_kind() {
        assert_eq!(Kind::from_name("fx-fire"), Some(Kind::Fire));
        assert_eq!(Kind::from_name("fx-fire.003"), Some(Kind::Fire));
        assert_eq!(Kind::from_name("fx-candle.012"), Some(Kind::Candle));
        assert_eq!(Kind::from_name("fx-cold"), Some(Kind::Cold));
        assert_eq!(Kind::from_name("fx-lamp.001"), Some(Kind::Lamp));
        assert_eq!(Kind::from_name("fx-smoke"), Some(Kind::Smoke));
        assert_eq!(Kind::from_name("forge-fire"), None);
        assert_eq!(Kind::from_name("Hub fire"), None);
    }

    #[test]
    fn flames_cool_from_white_to_red() {
        let (birth, middle, death) = (flame_colour(0.0), flame_colour(0.5), flame_colour(1.0));
        // Hot and bright when born, dimmer and redder as they rise.
        assert!(birth.length() > middle.length() && middle.length() > death.length());
        assert!(birth.z / birth.x > middle.z / middle.x);
        assert!(death.x > 3.0 * death.y);
    }

    #[test]
    fn a_fire_rises_from_its_bed_and_stays_over_it() {
        let origin = Vec3::new(10.0, 1.0, -4.0);
        let size = 0.8;
        for frame in 0..40 {
            let mut blobs = Blobs::default();
            blobs.fire(
                origin,
                Vec3::new(0.0, 2.0, 5.0),
                size,
                7,
                frame as f32 * 0.13,
            );
            assert!(!blobs.indices.is_empty());
            assert_eq!(blobs.positions.len(), blobs.colors.len());
            assert!(
                blobs
                    .indices
                    .iter()
                    .all(|&i| (i as usize) < blobs.positions.len())
            );
            for position in &blobs.positions {
                let at = Vec3::from(*position);
                // Flames stay within a little of the bed and below a few sizes up.
                assert!(at.y >= origin.y - 0.5 * size, "{at} below the bed");
                assert!(
                    at.y <= origin.y + 3.5 * size.max(0.5) + 0.2,
                    "{at} too high"
                );
                let across = Vec2::new(at.x - origin.x, at.z - origin.z).length();
                assert!(across <= 1.2 * size + 0.3, "{at} too far out");
            }
        }
    }

    #[test]
    fn a_fire_moves_and_a_light_flickers() {
        let draw = |t: f32| {
            let mut blobs = Blobs::default();
            blobs.fire(Vec3::ZERO, Vec3::Z * 5.0, 1.0, 3, t);
            blobs.positions
        };
        assert_ne!(draw(1.0), draw(1.05));
        let samples: Vec<f32> = (0..200).map(|k| flicker(5, k as f32 * 0.05)).collect();
        let (low, high) = samples
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        assert!(
            low > 0.65 && high < 1.1 && high - low > 0.1,
            "{low}..{high}"
        );
    }

    #[test]
    fn a_candle_is_a_small_steady_flame_on_its_wick() {
        let mut blobs = Blobs::default();
        blobs.candle(
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(1.0, 2.0, 3.0),
            0.07,
            9,
            4.2,
        );
        assert_eq!(blobs.positions.len(), 2 * (1 + RIM as usize));
        for position in &blobs.positions {
            let at = Vec3::from(*position);
            assert!((1.95..=2.1).contains(&at.y), "{at}");
        }
    }
}
