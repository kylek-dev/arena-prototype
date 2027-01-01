//! The flood on a map's floor: level water with a reflection worked out for
//! each pixel, not rendered (the lit window, the covers, the walls, the
//! fires, else the sky), rings where feet come down in it, rain rings and
//! the bell's one wide ring. Drawn by `flood.wesl` from a few quads, two
//! small pictures and one uniform: no storage buffer and no copy of the
//! scene, so WebGPU and WebGL2 show the same. Presentation only.
use std::collections::BTreeMap;

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    light::NotShadowCaster,
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat},
    shader::ShaderRef,
};

use super::{
    Front, Scene,
    ground::{ACROSS, DOWN, Ground, HALF, STEP},
};
use crate::{
    ActiveMap, FighterVisual, Orbit, Practice,
    audio::footfall,
    character::CharacterModel,
    character_animation::{Controller, Legs},
    venue::VenueEntity,
};

/// Rings drawn at once, and how long one lasts (s); `flood.wesl` has the
/// same numbers.
const RINGS: usize = 24;
const RING_SECS: f32 = 1.2;
/// Rings remembered, so the nearest can be chosen.
const KEPT: usize = 64;
/// Bodies smeared in the water at once: the nearest.
const BODIES: usize = 8;
const FIRES: usize = 8;
const COVERS: usize = 12;
/// Where a fire basket burns, from its foot (`cathedral_church.py`).
const FLAME: Vec3 = Vec3::new(0.0, 3.75, 0.72);
/// How bright the window's glass is over its picture: more than its
/// model's own glow, for it is what the water is there to show.
const LIT: f32 = 4.5;
/// Metres a side of the water's quads; those without water are left out.
const TILE: f32 = 2.0;
/// A step under a foot this far (m) between two frames was no step.
const JUMPED: f32 = 1.0;

/// How often the bell tolls (ticks of the match), and how long its ring
/// runs before it is gone (s).
pub(crate) const TOLL_EVERY: u64 = 60 * arena_sim::TICKS_PER_SECOND;
const TOLL_SECS: f32 = 9.0;

/// Seconds since the bell last tolled, by the match's own ticks so that
/// everyone's tolls together; none before the first.
pub(crate) fn since_toll(tick: u64, overstep: f32) -> Option<f32> {
    (tick >= TOLL_EVERY)
        .then(|| ((tick % TOLL_EVERY) as f32 + overstep) / arena_sim::TICKS_PER_SECOND as f32)
}

/// How much of the rain's rings are drawn, 0 to 1.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct RainRings(pub f32);

impl Default for RainRings {
    fn default() -> Self {
        Self(1.0)
    }
}

/// `flood.wesl`'s numbers, all in fours for WebGL2.
#[derive(Clone, Debug, PartialEq, ShaderType)]
struct FloodUniform {
    /// The window: x, z, its sill and how bright its glass is mirrored.
    window: Vec4,
    /// The glass's width and height; half the floor along x and z.
    glass: Vec4,
    /// How high the walls stand: north, south, west, east.
    walls: Vec4,
    /// The rain's rings, seconds since the toll (less than 0: none), and
    /// how many rings and bodies there are.
    now: Vec4,
    /// How many covers and fires; the points of the depth picture.
    counts: Vec4,
    /// Hexagons with corners east and west: x, z, half across from side to
    /// side, height.
    covers: [Vec4; COVERS],
    fires: [Vec4; FIRES],
    /// x, z, the soles' height, the body's.
    bodies: [Vec4; BODIES],
    /// x, z, age, strength.
    rings: [Vec4; RINGS],
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
struct FloodMaterial {
    #[uniform(0)]
    look: FloodUniform,
    #[texture(1)]
    #[sampler(2)]
    #[dependency]
    glass: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    #[dependency]
    depth: Handle<Image>,
}

const SHADER: &str = "embedded://arena_client/arena_scene/flood.wesl";

impl Material for FloodMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// Before every other see-through thing, so marks and spells show over
    /// it whichever way the camera looks.
    fn depth_bias(&self) -> f32 {
        -2.0e4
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
        Ok(())
    }
}

/// The water in front of the player.
#[derive(Component)]
struct Flood;

pub(crate) struct FloodPlugin;

impl Plugin for FloodPlugin {
    fn build(&self, app: &mut App) {
        material(app);
        app.init_resource::<RainRings>()
            .init_resource::<Wading>()
            .add_systems(
                Update,
                (fill, wade, ripple)
                    .chain()
                    .after(crate::lightning::tag_hands),
            );
    }
}

fn material(app: &mut App) {
    bevy::asset::embedded_asset!(app, "flood.wesl");
    app.add_plugins(MaterialPlugin::<FloodMaterial>::default())
        .add_plugins(crate::sharpen::follow::<FloodMaterial>);
}

/// Puts the water in while a scene with any is in front, and takes it away
/// after.
/// (A rebuilt venue takes it along, so this looks, not waits for a change.)
#[allow(clippy::too_many_arguments)]
fn fill(
    mut commands: Commands,
    front: Res<Front>,
    ground: Res<Ground>,
    map: Res<ActiveMap>,
    old: Query<Entity, With<Flood>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<FloodMaterial>>,
) {
    let water = front.0.and_then(|scene| Some((scene, scene.water?)));
    let (Some((scene, water)), Some(table)) = (water, ground.table()) else {
        for entity in &old {
            commands.entity(entity).despawn();
        }
        return;
    };
    if !old.is_empty() {
        return;
    }
    let look = FloodMaterial {
        look: still(scene, &map.0),
        glass: images.add(glass()),
        depth: images.add(depth(table.water)),
    };
    commands.spawn((
        Name::new("Flood"),
        Flood,
        VenueEntity,
        Mesh3d(meshes.add(surface(table.water, water.surface))),
        MeshMaterial3d(materials.add(look)),
        Transform::default(),
        NotShadowCaster,
    ));
}

/// What does not change from frame to frame.
fn still(scene: &Scene, map: &arena_map::MapFile) -> FloodUniform {
    let metres = |mm: i32| mm as f32 / 1000.0;
    let mut covers = [Vec4::ZERO; COVERS];
    let pillars = &map.layout.pillars;
    debug_assert!(pillars.len() <= COVERS);
    for (at, (pillar, look)) in covers.iter_mut().zip(pillars.iter().zip(&map.pillars)) {
        *at = Vec4::new(
            metres(pillar.center.x),
            metres(pillar.center.z),
            metres(pillar.half_z),
            look.height.unwrap_or(map.venue.pillar_height),
        );
    }
    let mut fires = [Vec4::ZERO; FIRES];
    let baskets = scene.models.iter().filter(|model| model.file == "basket");
    let mut burning = 0;
    for (fire, basket) in fires.iter_mut().zip(baskets) {
        let flame = Quat::from_rotation_y(basket.turn.to_radians()) * FLAME;
        *fire = (Vec3::from(basket.at) + flame).extend(1.0);
        burning += 1;
    }
    // One that is not there is so far aside that no ray comes near it.
    let window = scene.window.unwrap_or(super::Window {
        x: HALF.x,
        z: 1.0e6,
        sill: 1.0,
        width: 1.0,
        height: 1.0,
    });
    let walls = map.walls.unwrap_or(arena_map::Walls {
        north: map.venue.pit_wall_height,
        south: map.venue.pit_wall_height,
        west: map.venue.pit_wall_height,
        east: map.venue.pit_wall_height,
    });
    FloodUniform {
        window: Vec4::new(window.x, window.z, window.sill, LIT),
        glass: Vec4::new(window.width, window.height, HALF.x, HALF.y),
        walls: Vec4::new(walls.north, walls.south, walls.west, walls.east),
        now: Vec4::new(1.0, -1.0, 0.0, 0.0),
        counts: Vec4::new(
            pillars.len().min(COVERS) as f32,
            burning as f32,
            ACROSS as f32,
            DOWN as f32,
        ),
        covers,
        fires,
        bodies: [Vec4::ZERO; BODIES],
        rings: [Vec4::ZERO; RINGS],
    }
}

/// Level quads over the places with water and the soaked stone about them, a
/// little under the walls.
fn surface(water: &[u8], height: f32) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices = Vec::new();
    let points = (TILE / STEP) as usize;
    let shore = shore(water);
    for j in (0..DOWN - 1).step_by(points) {
        for i in (0..ACROSS - 1).step_by(points) {
            let wet =
                (j..=j + points).any(|j| (i..=i + points).any(|i| shore[j * ACROSS + i] > -0.95));
            if !wet {
                continue;
            }
            let edge = |k: usize, half: f32| {
                let at = k as f32 * STEP - half;
                if at.abs() == half { at * 1.01 } else { at }
            };
            let (x0, x1) = (edge(i, HALF.x), edge(i + points, HALF.x));
            let (z0, z1) = (edge(j, HALF.y), edge(j + points, HALF.y));
            let first = positions.len() as u32;
            positions.extend([
                [x0, height, z0],
                [x0, height, z1],
                [x1, height, z1],
                [x1, height, z0],
            ]);
            indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

/// The smallest puddle drawn (square metres).
const LEAST: f32 = 4.5;

/// The water without its spots: a puddle under `LEAST` has no room to mirror
/// anything and reads as a stray shadow, so none is drawn. Nor is what only a
/// wet joint, less than three points wide, ties to a pool.
fn pools(water: &[u8]) -> Vec<u8> {
    let about = |k: usize| {
        let (i, j) = (k % ACROSS, k / ACROSS);
        (j.saturating_sub(1)..=(j + 1).min(DOWN - 1)).flat_map(move |j| {
            (i.saturating_sub(1)..=(i + 1).min(ACROSS - 1)).map(move |i| j * ACROSS + i)
        })
    };
    let open: Vec<bool> = (0..water.len())
        .map(|k| about(k).all(|k| water[k] > 0))
        .collect();
    let mut kept: Vec<u8> = (0..water.len())
        .map(|k| {
            if about(k).any(|k| open[k]) {
                water[k]
            } else {
                0
            }
        })
        .collect();
    let mut met = vec![false; water.len()];
    for start in 0..water.len() {
        if kept[start] == 0 || met[start] {
            continue;
        }
        met[start] = true;
        let mut pool = vec![start];
        let mut next = 0;
        while let Some(&k) = pool.get(next) {
            next += 1;
            for k in about(k) {
                if kept[k] > 0 && !met[k] {
                    met[k] = true;
                    pool.push(k);
                }
            }
        }
        if (pool.len() as f32) * STEP * STEP < LEAST {
            for k in pool {
                kept[k] = 0;
            }
        }
    }
    kept
}

/// Metres into the water from its shore at each point of the table, less
/// than 0 on dry stone, from -1 to 2.
fn shore(water: &[u8]) -> Vec<f32> {
    let water = pools(water);
    let near = |wet: bool| {
        // The way to the nearest point that is (or is not) wet, found by one
        // pass down the table and one back up.
        let far = 9.0f32;
        let mut away: Vec<f32> = water
            .iter()
            .map(|&deep| if (deep > 0) == wet { 0.0 } else { far })
            .collect();
        let slant = STEP * std::f32::consts::SQRT_2;
        for down in [true, false] {
            for k in 0..water.len() {
                let k = if down { k } else { water.len() - 1 - k };
                let (i, j) = ((k % ACROSS) as isize, (k / ACROSS) as isize);
                let s = if down { -1 } else { 1 };
                for (di, dj, step) in [(s, 0, STEP), (0, s, STEP), (1, s, slant), (-1, s, slant)] {
                    let (i, j) = (i + di, j + dj);
                    if (0..ACROSS as isize).contains(&i) && (0..DOWN as isize).contains(&j) {
                        let by = away[j as usize * ACROSS + i as usize] + step;
                        away[k] = away[k].min(by);
                    }
                }
            }
        }
        away
    };
    let (to_wet, to_dry) = (near(true), near(false));
    // The table's water reaches a step under the slabs that hold it in.
    to_dry
        .iter()
        .zip(&to_wet)
        .map(|(inside, outside)| (inside - outside - STEP).clamp(-1.0, 2.0))
        .collect()
}

/// [`shore`] as the shader reads it.
fn depth(water: &[u8]) -> Image {
    let steps = shore(water)
        .iter()
        .map(|at| ((at + 1.0) / 3.0 * 255.0).round() as u8)
        .collect();
    let mut image = Image::new(
        Extent3d {
            width: ACROSS as u32,
            height: DOWN as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        steps,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

/// The window's painted glass, small (`scripts/arenas/flood_glass.py`): what
/// is outside its pointed outline is black, and so adds no light.
fn glass() -> Image {
    const BYTES: &[u8] =
        include_bytes!("../../../../assets/arenas/drowned-cathedral/textures/flood-glass.jpg");
    let mut image = Image::from_buffer(
        BYTES,
        ImageType::Extension("jpg"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("the picture in the client is a JPEG");
    // A reflection far down the nave is of the coarser ones.
    crate::textures::add_mips(&mut image);
    image.sampler = ImageSampler::linear();
    image
}

/// A ring a foot made.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ring {
    at: Vec2,
    age: f32,
}

/// The bodies in the water and the rings of their steps.
#[derive(Resource, Default)]
struct Wading {
    rings: Vec<Ring>,
    /// Where each shown body was last frame, and how its legs went.
    last: BTreeMap<usize, (Vec3, Legs)>,
    /// Those standing in water now: the soles.
    bodies: Vec<Vec3>,
}

impl Wading {
    /// One frame of every body's legs. Only bodies this player is shown
    /// leave anything in the water: what hides in stealth, or is gone, has
    /// no ring and no smear, and is forgotten at once.
    fn advance(
        &mut self,
        practice: &Practice,
        ground: Ground,
        feet: impl Iterator<Item = (Vec3, Legs)>,
        dt: f32,
    ) {
        for ring in &mut self.rings {
            ring.age += dt;
        }
        self.rings.retain(|ring| ring.age < RING_SECS);
        self.bodies.clear();
        let last = std::mem::take(&mut self.last);
        let Some(table) = ground.table() else {
            self.rings.clear();
            return;
        };
        let here = practice.arena.fighters().len();
        let shown = |actor: usize| actor < here && practice.shows(actor);
        for (at, legs) in feet.filter(|(_, legs)| shown(legs.actor)) {
            let wet = ground.height(at.x, at.z) < table.surface() - 0.005;
            if wet {
                self.bodies.push(at);
            }
            if wet
                && let Some((was, before)) = last.get(&legs.actor)
                && was.xz().distance(at.xz()) < JUMPED
                && footfall(before, &legs)
            {
                if self.rings.len() >= KEPT {
                    self.rings.remove(0);
                }
                // Under one foot or the other, a hand's breadth ahead.
                let way = (at.xz() - was.xz()).normalize_or_zero();
                let side = if legs.gait.is_some_and(|(_, through)| through < 0.5) {
                    0.11
                } else {
                    -0.11
                };
                self.rings.push(Ring {
                    at: at.xz() + way * 0.12 + way.perp() * side,
                    age: 0.0,
                });
            }
            self.last.insert(legs.actor, (at, legs));
        }
    }
}

fn wade(
    practice: Res<Practice>,
    ground: Res<Ground>,
    time: Res<Time>,
    model: Option<Res<CharacterModel>>,
    visuals: Query<(&FighterVisual, &Transform)>,
    legs: Query<(&Controller, &AnimationPlayer)>,
    mut wading: ResMut<Wading>,
) {
    let Some(model) = model.filter(|_| ground.table().is_some()) else {
        *wading = Wading::default();
        return;
    };
    let feet = legs.iter().filter_map(|(controller, player)| {
        let legs = controller.legs(&model.nodes, player);
        let (_, body) = visuals.iter().find(|(visual, _)| visual.0 == legs.actor)?;
        Some((body.translation, legs))
    });
    wading.advance(&practice, *ground, feet, time.delta_secs());
}

/// Hands the shader this frame's rings and bodies: the nearest to where the
/// camera looks.
fn ripple(
    wading: Res<Wading>,
    rain: Res<RainRings>,
    practice: Res<Practice>,
    fixed: Res<Time<Fixed>>,
    orbit: Res<Orbit>,
    floods: Query<&MeshMaterial3d<FloodMaterial>, With<Flood>>,
    mut materials: ResMut<Assets<FloodMaterial>>,
) {
    let Ok(flood) = floods.single() else {
        return;
    };
    let Some(mut material) = materials.get_mut(&flood.0) else {
        return;
    };
    let focus = orbit.focus.xz();
    let toll = since_toll(practice.arena.tick(), fixed.overstep_fraction())
        .filter(|since| *since < TOLL_SECS);
    show(&mut material.look, &wading, focus, rain.0, toll);
}

/// All the shader is told of who is in the water. The drops a foot throws up
/// are made of its ring there, so what leaves no ring throws none.
fn show(look: &mut FloodUniform, wading: &Wading, focus: Vec2, rain: f32, toll: Option<f32>) {
    let rings = nearest(&wading.rings, focus, |ring| ring.at);
    let bodies = nearest(&wading.bodies, focus, |body| body.xz());
    look.now = Vec4::new(
        rain.clamp(0.0, 1.0),
        toll.unwrap_or(-1.0),
        rings.len().min(RINGS) as f32,
        bodies.len().min(BODIES) as f32,
    );
    for (slot, ring) in look.rings.iter_mut().zip(&rings) {
        *slot = Vec4::new(ring.at.x, ring.at.y, ring.age, 1.0);
    }
    for (slot, body) in look.bodies.iter_mut().zip(&bodies) {
        *slot = Vec4::new(body.x, body.z, body.y, 1.8);
    }
}

fn nearest<T: Copy>(all: &[T], focus: Vec2, at: impl Fn(&T) -> Vec2) -> Vec<T> {
    let mut all = all.to_vec();
    all.sort_by(|a, b| {
        let away = |one: &T| at(one).distance_squared(focus);
        away(a).total_cmp(&away(b))
    });
    all
}

#[cfg(test)]
mod tests {
    use super::super::ground::tests::cathedral;
    use super::*;
    use crate::character_animation::Clip;

    const DT: f32 = 1.0 / 60.0;

    /// Two seconds of `actor` running down the nave.
    fn run(wading: &mut Wading, practice: &Practice, actor: usize, z: f32) -> usize {
        let mut made = 0;
        for frame in 0..120 {
            let seconds = frame as f32 * DT;
            let at = Vec3::new(14.0 + 7.2 * seconds, 0.0, z);
            let legs = Legs {
                actor,
                airborne: false,
                gait: Some((Clip::Forward, (seconds / 0.7).fract())),
            };
            wading.advance(practice, cathedral(), [(at, legs)].into_iter(), DT);
            made += wading.rings.iter().filter(|ring| ring.age == 0.0).count();
        }
        made
    }

    #[test]
    fn every_step_in_water_leaves_one_ring_and_none_on_dry_stone() {
        let practice = Practice::default();
        let mut wading = Wading::default();
        // Two steps a cycle of 0.7 s.
        let made = run(&mut wading, &practice, 1, 1.0);
        assert!((5..=6).contains(&made), "{made}");
        assert_eq!(wading.bodies.len(), 1);
        assert!(wading.rings.iter().all(|ring| ring.age < RING_SECS));
        let mut wading = Wading::default();
        assert_eq!(run(&mut wading, &practice, 1, 20.0), 0);
        assert!(wading.bodies.is_empty());
    }

    /// An enemy in stealth, as this player's client has it: nothing in the
    /// water tells where it walks.
    #[test]
    fn a_hidden_enemy_leaves_no_ring_no_drops_and_no_smear() {
        let map = &arena_map::built_in("drowned-cathedral").unwrap().map;
        let mut look = still(Scene::of("drowned-cathedral").unwrap(), map);
        let mut practice = Practice::default();
        assert_ne!(practice.arena.team(1), practice.arena.team(0));
        assert!(practice.shows(1));
        practice.hidden = vec![false, true];
        let mut wading = Wading::default();
        assert_eq!(run(&mut wading, &practice, 1, 1.0), 0);
        assert!(wading.rings.is_empty() && wading.bodies.is_empty());
        assert!(wading.last.is_empty(), "nothing of it is remembered");
        show(&mut look, &wading, Vec2::ZERO, 1.0, None);
        assert_eq!((look.now.z, look.now.w), (0.0, 0.0));
        // The shader throws drops for the rings it is told of and nothing else.
        let shader = include_str!("flood.wesl");
        assert_eq!(shader.matches("splash +=").count(), 1);
        assert_eq!(shader.matches("drops(").count(), 2);
        assert!(shader.contains("i < rings; i += 1u"));
        assert!(shader.contains("splash += drops(ring, off, to_eye, away);"));
        // Nor does an actor that is not there (gone, or never was).
        assert_eq!(run(&mut wading, &practice, 9, 1.0), 0);
        // Out of hiding, it does.
        practice.hidden = Vec::new();
        assert!(run(&mut wading, &practice, 1, 1.0) > 0);
        show(&mut look, &wading, Vec2::ZERO, 1.0, None);
        assert!(look.now.z > 0.0 && look.now.w == 1.0);
    }

    #[test]
    fn only_puddles_with_room_for_a_reflection_are_drawn() {
        let water = cathedral().table().unwrap().water;
        let kept = pools(water);
        let wet = |all: &[u8]| all.iter().filter(|&&deep| deep > 0).count() as f32;
        assert!(wet(&kept) > 0.9 * wet(water), "{}", wet(&kept));
        assert_eq!(pools(&kept), kept);
        let at = |x: f32, z: f32| {
            let at = (Vec2::new(x, z) + HALF) / STEP;
            at.y as usize * ACROSS + at.x as usize
        };
        assert!(kept[at(20.0, 1.0)] > 0 && kept[at(-6.3, 16.8)] > 0);
        assert!(water[at(16.75, 28.5)] > 0 && kept[at(16.75, 28.5)] == 0);
    }

    /// Reduced weather gives nobody a clearer view: the same water, light and
    /// fog in one running scene, before and after the setting changes. Only
    /// the rain and how many of its rings there are differ.
    #[test]
    fn reduced_weather_changes_nothing_but_the_rain() {
        use crate::arena_scene::rain;
        use crate::graphics::Weather;
        use crate::lighting::{self, ArenaLight};
        use bevy::ecs::system::RunSystemOnce;
        let map = arena_map::built_in("drowned-cathedral").unwrap();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<FloodMaterial>()
            .insert_resource(ClearColor::default())
            .insert_resource(GlobalAmbientLight::default())
            .insert_resource(Front(Scene::of("drowned-cathedral")))
            .insert_resource(cathedral())
            .insert_resource(ActiveMap::built_in(map))
            .init_resource::<crate::hub::Hub>()
            .init_resource::<Practice>()
            .init_resource::<Orbit>()
            .init_resource::<Wading>();
        rain::dry_run(&mut app);
        app.add_systems(Update, (fill, ripple).chain())
            .add_systems(Update, crate::haze::breathe);
        for role in [ArenaLight::Key, ArenaLight::Fill] {
            let light = DirectionalLight::default();
            app.world_mut().spawn((role, light, Transform::default()));
        }
        app.world_mut().spawn((
            Camera3d::default(),
            bevy::camera::Exposure::default(),
            bevy::render::view::ColorGrading::default(),
            bevy::core_pipeline::tonemapping::Tonemapping::Reinhard,
        ));
        let mut seen = |weather: Weather| {
            app.insert_resource(weather);
            for _ in 0..3 {
                app.update();
            }
            let world = app.world_mut();
            world
                .run_system_once_with(lighting::apply, lighting::Settings::default())
                .unwrap();
            let mut look = world
                .resource::<Assets<FloodMaterial>>()
                .iter()
                .next()
                .map(|(_, flood)| flood.look.clone())
                .expect("there is water");
            let rings = std::mem::take(&mut look.now.x);
            let mut water = world.query_filtered::<(Entity, &Mesh3d, &Transform), With<Flood>>();
            let water = format!("{:?} {look:?}", water.single(world).unwrap());
            let mut lights = world.query::<(&ArenaLight, &DirectionalLight, &Transform)>();
            let lights: Vec<_> = lights
                .iter(world)
                .map(|(_, light, at)| format!("{light:?} {at:?}"))
                .collect();
            let light = format!("{:?} {lights:?}", world.resource::<GlobalAmbientLight>());
            let mut cameras = world.query::<(&DistanceFog, &bevy::camera::Exposure)>();
            let (fog, exposure) = cameras.single(world).expect("there is fog");
            let air = format!("{fog:?} {}", exposure.ev100);
            (rings, [water, light, air])
        };
        let (full, before) = seen(Weather::Full);
        let (fewer, after) = seen(Weather::Reduced);
        assert_eq!((full, fewer), (1.0, 0.25));
        assert_eq!(before, after);
    }

    #[test]
    fn the_bell_tolls_with_the_matchs_ticks() {
        assert_eq!(since_toll(0, 0.0), None);
        assert_eq!(since_toll(TOLL_EVERY - 1, 0.9), None);
        assert_eq!(since_toll(TOLL_EVERY, 0.0), Some(0.0));
        assert_eq!(since_toll(TOLL_EVERY * 3 + 45, 0.0), Some(1.5));
    }

    #[test]
    fn the_water_is_a_few_quads_that_hold_all_of_it() {
        let table = cathedral().table().unwrap();
        let mesh = surface(table.water, -0.03);
        let quads: Vec<_> = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|values| values.as_float3())
            .unwrap()
            .chunks(4)
            .map(|quad| (quad[0], quad[2]))
            .collect();
        // Little of the dry floor is under them.
        let share = quads.len() as f32 * TILE * TILE / (4.0 * HALF.x * HALF.y);
        assert!(share < 0.8, "{share}");
        for (k, _) in pools(table.water)
            .iter()
            .enumerate()
            .filter(|(_, d)| **d > 0)
        {
            let at = Vec2::new((k % ACROSS) as f32, (k / ACROSS) as f32) * STEP - HALF;
            assert!(quads.iter().any(|(low, high)| {
                (low[0]..=high[0]).contains(&at.x) && (low[2]..=high[2]).contains(&at.y)
            }));
        }
    }

    #[test]
    fn the_shore_is_told_in_metres_in_and_out() {
        let table = cathedral().table().unwrap();
        let shore = shore(table.water);
        let at = |x: f32, z: f32| {
            let at = (Vec2::new(x, z) + HALF) / STEP;
            shore[at.y as usize * ACROSS + at.x as usize]
        };
        assert!(at(20.0, 1.0) > 1.5, "the middle of the nave");
        assert_eq!(at(-21.0, 28.0), -1.0, "the way in from the south gate");
        for (k, &here) in shore.iter().enumerate() {
            assert!((here - shore[shore.len() - 1 - k]).abs() < 1e-3);
        }
    }

    #[test]
    fn the_glass_is_its_picture_with_mips_and_dark_outside_its_arch() {
        let image = glass();
        assert!(image.texture_descriptor.mip_level_count > 5);
        let corner = &image.data.as_ref().unwrap()[..3];
        assert!(corner.iter().all(|&c| c < 24), "{corner:?}");
    }

    #[test]
    fn the_shader_is_told_of_every_cover_and_agrees_on_the_numbers() {
        let map = &arena_map::built_in("drowned-cathedral").unwrap().map;
        let look = still(Scene::of("drowned-cathedral").unwrap(), map);
        assert_eq!(look.counts.x, 9.0);
        assert_eq!(look.covers[8], Vec4::new(0.0, 0.0, 3.3, 6.0));
        // The fires burn a little out from the columns' faces.
        assert_eq!(look.counts.y, 4.0);
        for fire in &look.fires[..4] {
            assert!((fire.z.abs() - 12.11).abs() < 0.01, "{fire}");
        }
        let shader = include_str!("flood.wesl");
        for (name, count) in [
            ("RINGS", RINGS),
            ("BODIES", BODIES),
            ("FIRES", FIRES),
            ("COVERS", COVERS),
        ] {
            assert!(shader.contains(&format!("const {name}: u32 = {count}u;")));
        }
        assert!(shader.contains(&format!("const RING_SECS: f32 = {RING_SECS:.1};")));
        // Its noise is made of integers (ADR 0170).
        let hash = shader.split("fn hash").nth(1).unwrap();
        let hash = &hash[..hash.find("\n}").unwrap()];
        assert!(hash.contains("vec2<i32>") && !hash.contains("fract"));
    }
}
