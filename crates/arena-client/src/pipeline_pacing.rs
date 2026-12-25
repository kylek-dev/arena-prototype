//! New render pipelines spread over frames while a loading screen is up
//! (`pipeline_variants_per_frame` in `assets/data/loading.toml`).
//!
//! The user's report of 2026-12-17: their audio still crackled a little
//! about halfway through "Entering the hub", after texture uploads were
//! capped. A Chrome trace of the load showed the GPU process's main thread
//! busy for 180–240 ms at a time (once 387 and once 483 ms, about two of
//! those) right after the page had called `createShaderModule` and
//! `createRenderPipeline`; nothing else it did took over 28 ms.
//!
//! Bevy 0.20 creates every pipeline queued in a frame in that frame
//! (`PipelineCache::process_queue`), and in the browser each one goes
//! through WebGPU's synchronous `createRenderPipeline`, compiled by the GPU
//! process (WGSL to HLSL to DXIL on Windows, then the driver). A mesh queues
//! pipelines the first frame it is drawn with a combination of vertex layout
//! and material features no mesh had before (a "variant": normal map or not,
//! alpha mode, faces culled or not, skinned, fading at a distance, ...):
//! its colour pass, its shadow pass and any prepass. With no hook in Bevy to
//! limit that, and its pinned source not to be patched, this paces it from
//! our side: while a loading screen is up, each new mesh waits on a render
//! layer that no camera or light draws until it is known what variant it is.
//! A mesh of a variant already drawn is shown at once; a new variant is shown
//! once its textures and buffers are on the GPU (before that Bevy cannot
//! build its pipelines, so several would otherwise arrive together), at most
//! `pipeline_variants_per_frame` new ones in a frame, with
//! `pipeline_variant_rest_frames` frames between. For a few frames after,
//! its meshes skip frustum culling, so its pipelines are built for the main
//! view and the shadow maps at once and not later, when the warmup's sweep
//! turns toward them.
//!
//! This cannot make one pipeline cheaper: if a single colour-pass pipeline
//! is itself the ~200 ms task, as the trace suggests, the most it does is
//! keep two from landing in one frame. Fewer variants is the other lever.
//! Held meshes are specialised with their fade range known, so faded and
//! always-drawn models would differ; `hub::ALWAYS_REACH` keeps them alike.
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use bevy::camera::visibility::{
    NoFrustumCulling, RenderLayers, VisibilityRange, VisibilitySystems,
};
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::pbr::StandardMaterialKey;
use bevy::prelude::*;
use bevy::render::{
    ExtractSchedule, MainWorld, RenderApp, mesh::RenderMesh, render_asset::RenderAssets,
    texture::GpuImage,
};

use crate::shade::{ShadeKey, ShadeMaterial};
use crate::spell_vfx::skin::SkinMaterial;

/// A render layer no camera or light draws: held meshes wait on it.
const HELD_LAYER: usize = 31;
/// Frames a newly shown variant's meshes skip frustum culling: Bevy builds
/// their pipelines in the first frame they are drawn.
const UNCULLED_FRAMES: u32 = 3;
/// Frames a mesh waits for its textures and buffers before it is shown
/// anyway (a texture that never arrives must not hide it for the whole
/// loading screen); the loading screens' own time limits end it sooner.
const MAX_HELD_FRAMES: u32 = 1200;

/// What makes Bevy build separate pipelines for a mesh: its vertex layout
/// and topology, its material's features and alpha mode, and whether it is
/// skinned, fades at a distance and casts shadows. Two meshes alike in all
/// of these share their pipelines (the view's own settings are the same for
/// both).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Variant {
    layout: MeshVertexBufferLayoutRef,
    mesh: u64,
    material: u64,
    alpha: u8,
    unlit: bool,
    skinned: bool,
    crossfade: bool,
    shadows: bool,
    /// Drawn as a shadow (`shade`), with its own material and shader.
    shade: Option<ShadeKey>,
    /// Drawn as a skin (`spell_vfx::skin`), likewise.
    skin: bool,
}

/// What the render world last made of a held mesh.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Class<V> {
    /// Its mesh or material has not reached the render world yet.
    Unknown,
    /// Not drawn whatever its layer (hidden by the game): it builds nothing.
    Hidden,
    /// Drawn as `variant`, with all its textures on the GPU (`ready`) or not.
    Drawn { variant: V, ready: bool },
}

/// What the pacing decided this frame: meshes to show, those whose variant
/// is new among them, and how many new variants that was.
#[derive(Debug, PartialEq)]
pub(crate) struct Release<K> {
    pub(crate) shown: Vec<K>,
    pub(crate) new: Vec<K>,
    pub(crate) variants: usize,
}

/// The pacing itself, apart from the ECS: which held meshes to show.
#[derive(Debug)]
pub(crate) struct Pacer<V> {
    seen: HashSet<V>,
    rest: u32,
    /// New variants shown while a loading screen was up, and the most in
    /// one frame (`?debug`).
    pub(crate) variants: u64,
    pub(crate) max_frame_variants: u64,
}

impl<V> Default for Pacer<V> {
    fn default() -> Self {
        Self {
            seen: HashSet::new(),
            rest: 0,
            variants: 0,
            max_frame_variants: 0,
        }
    }
}

impl<V: Clone + Eq + Hash> Pacer<V> {
    /// Given the held meshes in the order they arrived, with what they are
    /// and whether they waited too long, decides which to show this frame:
    /// at most `limit` new variants, none in the `rest_frames` frames after a
    /// frame that showed some. Meshes of a variant already shown, hidden ones
    /// and those that waited too long go at once.
    pub(crate) fn release<K: Copy>(
        &mut self,
        held: impl IntoIterator<Item = (K, Class<V>, bool)>,
        limit: usize,
        rest_frames: u32,
    ) -> Release<K> {
        let open = if self.rest > 0 {
            self.rest -= 1;
            false
        } else {
            true
        };
        let mut chosen: Vec<V> = Vec::new();
        let mut release = Release {
            shown: Vec::new(),
            new: Vec::new(),
            variants: 0,
        };
        for (key, class, expired) in held {
            match class {
                Class::Hidden => release.shown.push(key),
                Class::Drawn { variant, ready } => {
                    if self.seen.contains(&variant) {
                        release.shown.push(key);
                    } else if chosen.contains(&variant) {
                        release.shown.push(key);
                        release.new.push(key);
                    } else if ready && open && chosen.len() < limit {
                        chosen.push(variant);
                        release.shown.push(key);
                        release.new.push(key);
                    } else if expired {
                        release.shown.push(key);
                    }
                }
                Class::Unknown => {
                    if expired {
                        release.shown.push(key);
                    }
                }
            }
        }
        release.variants = chosen.len();
        if !chosen.is_empty() {
            self.rest = rest_frames;
            self.variants += chosen.len() as u64;
            self.max_frame_variants = self.max_frame_variants.max(chosen.len() as u64);
        }
        self.seen.extend(chosen);
        release
    }
}

/// A mesh waiting off screen.
#[derive(Debug)]
struct Held {
    entity: Entity,
    frames: u32,
    /// It skipped frustum culling already (the game's own choice): keep that.
    unculled: bool,
}

/// The held meshes and the pacing (main world).
#[derive(Resource, Default)]
pub(crate) struct PipelineGate {
    held: Vec<Held>,
    /// From the render world's last extraction.
    classes: HashMap<Entity, Class<Variant>>,
    pacer: Pacer<Variant>,
}

impl PipelineGate {
    /// Meshes waiting off screen: the loading screens wait for them.
    pub(crate) fn held(&self) -> usize {
        self.held.len()
    }

    /// New variants shown and the most in one frame, for `?debug`.
    pub(crate) fn variants(&self) -> (u64, u64) {
        (self.pacer.variants, self.pacer.max_frame_variants)
    }
}

/// On a held mesh: it waits on [`HELD_LAYER`].
#[derive(Component)]
struct HeldMesh;

/// On a newly shown variant's mesh: frames left without frustum culling.
#[derive(Component)]
struct Unculled(u32);

pub(crate) struct PipelinePacingPlugin;

impl Plugin for PipelinePacingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PipelineGate>().add_systems(
            PostUpdate,
            // After the frame's meshes are spawned (effects spawn theirs
            // before visibility propagates), before cameras and lights
            // decide what they draw.
            pace.after(VisibilitySystems::VisibilityPropagate)
                .before(VisibilitySystems::CheckVisibility),
        );
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(ExtractSchedule, classify);
        }
    }
}

#[allow(clippy::type_complexity)]
fn pace(
    mut commands: Commands,
    mut gate: ResMut<PipelineGate>,
    startup: Res<crate::startup::State>,
    added: Query<
        (Entity, Has<NoFrustumCulling>),
        (
            With<Mesh3d>,
            Or<(
                With<MeshMaterial3d<StandardMaterial>>,
                With<MeshMaterial3d<ShadeMaterial>>,
                With<MeshMaterial3d<SkinMaterial>>,
            )>,
            Without<RenderLayers>,
            Or<(
                Added<Mesh3d>,
                Added<MeshMaterial3d<StandardMaterial>>,
                Added<MeshMaterial3d<ShadeMaterial>>,
                Added<MeshMaterial3d<SkinMaterial>>,
            )>,
        ),
    >,
    held: Query<Option<&RenderLayers>, With<HeldMesh>>,
    mut unculled: Query<(Entity, &mut Unculled)>,
) {
    for (entity, mut frames) in &mut unculled {
        if frames.0 == 0 {
            commands
                .entity(entity)
                .try_remove::<(NoFrustumCulling, Unculled)>();
        } else {
            frames.0 -= 1;
        }
    }
    let gate = &mut *gate;
    // A body taken off every layer while it waited (its shadow stands in
    // for it, `shade`) stays off: only its wait ends.
    let show = |commands: &mut Commands, entity: Entity| {
        let mut entity_commands = commands.entity(entity);
        entity_commands.try_remove::<HeldMesh>();
        if held.get(entity).ok().flatten() != Some(&RenderLayers::none()) {
            entity_commands.try_remove::<RenderLayers>();
        }
    };
    let pacing = crate::loading::Settings::get().variant_pacing();
    let Some((limit, rest_frames)) = pacing.filter(|_| startup.watching()) else {
        // No loading screen (or no pacing): nothing waits.
        for waiting in gate.held.drain(..) {
            show(&mut commands, waiting.entity);
        }
        gate.classes.clear();
        return;
    };
    // Forget meshes despawned while they waited.
    gate.held.retain(|waiting| held.contains(waiting.entity));
    for waiting in &mut gate.held {
        waiting.frames += 1;
    }
    let classes = &gate.classes;
    let release = gate.pacer.release(
        gate.held.iter().enumerate().map(|(index, waiting)| {
            (
                index,
                classes
                    .get(&waiting.entity)
                    .cloned()
                    .unwrap_or(Class::Unknown),
                waiting.frames > MAX_HELD_FRAMES,
            )
        }),
        limit,
        rest_frames,
    );
    for &index in &release.shown {
        show(&mut commands, gate.held[index].entity);
    }
    for &index in &release.new {
        if !gate.held[index].unculled {
            commands
                .entity(gate.held[index].entity)
                .try_insert((NoFrustumCulling, Unculled(UNCULLED_FRAMES)));
        }
    }
    let shown: HashSet<usize> = release.shown.into_iter().collect();
    let mut index = 0;
    gate.held.retain(|_| {
        index += 1;
        !shown.contains(&(index - 1))
    });
    for (entity, unculled) in &added {
        commands
            .entity(entity)
            .insert((RenderLayers::layer(HELD_LAYER), HeldMesh));
        gate.held.push(Held {
            entity,
            frames: 0,
            unculled,
        });
    }
}

/// Bevy's alpha modes as numbers (`AlphaMode` holds a float).
fn alpha_index(alpha: AlphaMode) -> u8 {
    match alpha {
        AlphaMode::Opaque => 0,
        AlphaMode::Mask(_) => 1,
        AlphaMode::Blend => 2,
        AlphaMode::Premultiplied => 3,
        AlphaMode::AlphaToCoverage => 4,
        AlphaMode::Add => 5,
        AlphaMode::Multiply => 6,
    }
}

/// During extraction: what each held mesh is, now that the render world
/// knows its vertex layout, and whether its textures are on the GPU.
fn classify(
    mut main: ResMut<MainWorld>,
    meshes: Res<RenderAssets<RenderMesh>>,
    images: Res<RenderAssets<GpuImage>>,
) {
    let Some(gate) = main.get_resource::<PipelineGate>() else {
        return;
    };
    if gate.held.is_empty() {
        return;
    }
    let entities: Vec<Entity> = gate.held.iter().map(|waiting| waiting.entity).collect();
    let mut classes = HashMap::with_capacity(entities.len());
    {
        let world: &World = &main;
        let materials = world.resource::<Assets<StandardMaterial>>();
        let shades = world.get_resource::<Assets<ShadeMaterial>>();
        let server = world.resource::<AssetServer>();
        for entity in entities {
            let Ok(entity_ref) = world.get_entity(entity) else {
                continue;
            };
            let Some(mesh) = entity_ref.get::<Mesh3d>() else {
                continue;
            };
            if !entity_ref
                .get::<InheritedVisibility>()
                .is_some_and(|visibility| visibility.get())
            {
                classes.insert(entity, Class::Hidden);
                continue;
            }
            let Some(render_mesh) = meshes.get(mesh.id()) else {
                continue;
            };
            let on_gpu = |image: &Handle<Image>| {
                images.get(image.id()).is_some()
                    || server
                        .get_load_state(image.id())
                        .is_some_and(|state| state.is_failed())
            };
            let mut variant = Variant {
                layout: render_mesh.layout.clone(),
                mesh: render_mesh.key_bits.bits(),
                material: 0,
                alpha: alpha_index(AlphaMode::Opaque),
                unlit: false,
                skinned: entity_ref.contains::<SkinnedMesh>(),
                crossfade: entity_ref
                    .get::<VisibilityRange>()
                    .is_some_and(|range| !range.is_abrupt()),
                shadows: !entity_ref.contains::<NotShadowCaster>(),
                shade: None,
                skin: false,
            };
            let ready = if let Some(material) = entity_ref
                .get::<MeshMaterial3d<StandardMaterial>>()
                .and_then(|material| materials.get(material.id()))
            {
                variant.material = StandardMaterialKey::from(material).bits();
                variant.alpha = alpha_index(material.alpha_mode);
                variant.unlit = material.unlit;
                [
                    &material.base_color_texture,
                    &material.normal_map_texture,
                    &material.metallic_roughness_texture,
                    &material.occlusion_texture,
                    &material.emissive_texture,
                ]
                .into_iter()
                .flatten()
                .all(on_gpu)
            } else if let Some(shade) = entity_ref
                .get::<MeshMaterial3d<ShadeMaterial>>()
                .and_then(|shade| shades?.get(shade.id()))
            {
                variant.shade = Some(ShadeKey::from(shade));
                variant.alpha = alpha_index(AlphaMode::AlphaToCoverage);
                shade.own.iter().all(on_gpu)
            } else if entity_ref.contains::<MeshMaterial3d<SkinMaterial>>() {
                variant.skin = true;
                variant.alpha = alpha_index(AlphaMode::Premultiplied);
                true
            } else {
                continue;
            };
            classes.insert(entity, Class::Drawn { variant, ready });
        }
    }
    main.resource_mut::<PipelineGate>().classes = classes;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(variant: u32, ready: bool) -> Class<u32> {
        Class::Drawn { variant, ready }
    }

    #[test]
    fn new_variants_appear_a_few_a_frame_with_rests_between() {
        let mut pacer = Pacer::<u32>::default();
        // Five meshes of three new variants, all ready, one a frame with a
        // frame's rest after each.
        let held = vec![
            (0, drawn(1, true)),
            (1, drawn(2, true)),
            (2, drawn(1, true)),
            (3, drawn(3, true)),
            (4, drawn(2, true)),
        ];
        let mut waiting = held.clone();
        let mut frames = Vec::new();
        while !waiting.is_empty() {
            let release = pacer.release(
                waiting
                    .iter()
                    .map(|(key, class)| (*key, class.clone(), false)),
                1,
                1,
            );
            assert!(release.variants <= 1);
            waiting.retain(|(key, _)| !release.shown.contains(key));
            frames.push(release.shown);
            assert!(frames.len() < 20, "stuck: {waiting:?}");
        }
        // Each variant's meshes go together; rests in between.
        assert_eq!(
            frames,
            vec![vec![0, 2], vec![], vec![1, 4], vec![], vec![3]]
        );
        assert_eq!((pacer.variants, pacer.max_frame_variants), (3, 1));
        // Later meshes of a variant already shown go at once, even resting.
        let release = pacer.release([(9, drawn(2, false), false)], 1, 1);
        assert_eq!(release.shown, vec![9]);
        assert!(release.new.is_empty());
    }

    #[test]
    fn a_variant_waits_for_its_textures_without_holding_up_the_rest() {
        let mut pacer = Pacer::<u32>::default();
        let release = pacer.release(
            [
                (0, drawn(1, false), false),
                (1, Class::Unknown, false),
                (2, drawn(2, true), false),
            ],
            1,
            0,
        );
        assert_eq!(release.shown, vec![2]);
        assert_eq!(release.new, vec![2]);
        // Two allowed a frame: both ready variants go together.
        let mut pacer = Pacer::<u32>::default();
        let release = pacer.release(
            [
                (0, drawn(1, true), false),
                (1, drawn(2, true), false),
                (2, drawn(3, true), false),
            ],
            2,
            0,
        );
        assert_eq!(release.shown, vec![0, 1]);
        assert_eq!(release.variants, 2);
    }

    #[test]
    fn hidden_and_overdue_meshes_never_wait() {
        let mut pacer = Pacer::<u32>::default();
        let release = pacer.release(
            [
                (0, Class::Hidden, false),
                (1, Class::Unknown, true),
                (2, drawn(1, false), true),
                (3, Class::Unknown, false),
            ],
            1,
            0,
        );
        assert_eq!(release.shown, vec![0, 1, 2]);
        // Overdue is not "built": the variant still counts as new later.
        assert!(release.new.is_empty());
        assert_eq!(release.variants, 0);
        let release = pacer.release([(4, drawn(1, true), false)], 1, 0);
        assert_eq!(release.new, vec![4]);
    }

    /// The ECS side: a mesh spawned while a loading screen is up waits on the
    /// held layer, and nothing waits once loading is done.
    #[test]
    fn meshes_wait_off_screen_only_while_loading() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<crate::startup::State>()
            .init_resource::<PipelineGate>()
            .add_systems(Update, pace);
        let mesh = Handle::<Mesh>::default();
        let material = Handle::<StandardMaterial>::default();
        let early = app
            .world_mut()
            .spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())))
            .id();
        app.update();
        app.update();
        let layers = |app: &App, entity| app.world().get::<RenderLayers>(entity).cloned();
        assert_eq!(layers(&app, early), Some(RenderLayers::layer(HELD_LAYER)));
        assert_eq!(app.world().resource::<PipelineGate>().held(), 1);
        // Shown as its variant comes up, without frustum culling for a while.
        let variant = || Class::Drawn {
            variant: Variant {
                layout: Mesh::from(Cuboid::default()).get_mesh_vertex_buffer_layout(
                    &mut bevy::mesh::MeshVertexBufferLayouts::default(),
                ),
                mesh: 0,
                material: 0,
                alpha: 0,
                unlit: false,
                skinned: false,
                crossfade: false,
                shadows: true,
                shade: None,
                skin: false,
            },
            ready: true,
        };
        app.world_mut()
            .resource_mut::<PipelineGate>()
            .classes
            .insert(early, variant());
        app.update();
        assert_eq!(layers(&app, early), None);
        assert!(app.world().get::<NoFrustumCulling>(early).is_some());
        assert_eq!(app.world().resource::<PipelineGate>().variants(), (1, 1));
        for _ in 0..=UNCULLED_FRAMES + 1 {
            app.update();
        }
        assert!(app.world().get::<NoFrustumCulling>(early).is_none());
        // A shadow's mesh (`shade`) waits like any other.
        let shadow = app
            .world_mut()
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(Handle::<ShadeMaterial>::default()),
            ))
            .id();
        app.update();
        assert_eq!(layers(&app, shadow), Some(RenderLayers::layer(HELD_LAYER)));
        app.world_mut().despawn(shadow);
        // So does a skin's.
        let skin = app
            .world_mut()
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(Handle::<SkinMaterial>::default()),
            ))
            .id();
        app.update();
        assert_eq!(layers(&app, skin), Some(RenderLayers::layer(HELD_LAYER)));
        app.world_mut().despawn(skin);
        // The game's own render layers are left alone.
        let layered = app
            .world_mut()
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                RenderLayers::layer(2),
            ))
            .id();
        app.update();
        assert_eq!(layers(&app, layered), Some(RenderLayers::layer(2)));
        // Loading done: a held mesh is shown at once, a new one never held.
        let waiting = app
            .world_mut()
            .spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())))
            .id();
        app.update();
        assert!(layers(&app, waiting).is_some());
        // One whose unit went into shadow as it waited stays undrawn.
        let covered = app
            .world_mut()
            .spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())))
            .id();
        app.update();
        app.world_mut()
            .entity_mut(covered)
            .insert(RenderLayers::none());
        app.world_mut()
            .resource_mut::<crate::startup::State>()
            .finish_for_tests();
        app.update();
        assert_eq!(layers(&app, waiting), None);
        assert_eq!(layers(&app, covered), Some(RenderLayers::none()));
        assert!(app.world().get::<HeldMesh>(covered).is_none());
        let late = app
            .world_mut()
            .spawn((Mesh3d(mesh), MeshMaterial3d(material)))
            .id();
        app.update();
        assert_eq!(layers(&app, late), None);
        assert_eq!(app.world().resource::<PipelineGate>().held(), 0);
    }
}
