//! Bodies drawn as shadows (ADR 0112 and ADR 0111, amended 2026-12-18).
//!
//! Two units are: a stealthed one this player sees (itself, a teammate, or
//! an enemy within its detection radius) wears the Veil, its own body, gear
//! and weapons gone dark and see-through, breathing slowly; and the shade of
//! Umbral Double, which wears its owner's body (`appearance::lend`) in
//! near-black with a faint violet outline.
//!
//! The body itself is never touched. Each of its meshes gets a twin, a
//! child drawing the same mesh on the same bones in a [`ShadeMaterial`]
//! made from the mesh's own, and is itself put on no render layer while the
//! twin stands in. So what it wears can change underneath (a model that
//! loads late, another look, a weapon drawn), and leaving the shadow shows
//! it exactly as it is. The twins are made after the frame's scenes have
//! spawned, so no part is ever seen plain on a body in shadow.
//!
//! An enemy hidden in stealth has no twins and is not drawn at all (the
//! server sends nothing of where it is). Presentation only.
use std::collections::{HashMap, HashSet};

use arena_sim::arena::Combatant;
use bevy::{
    camera::visibility::{DynamicSkinnedMeshBounds, RenderLayers, VisibilitySystems},
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{MeshTag, MeshVertexBufferLayoutRef, morph::MeshMorphWeights, skinning::SkinnedMesh},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, ColorWrites, Face, ShaderType},
    shader::ShaderRef,
};

use crate::{FighterVisual, Practice, palette};

/// Which shadow a body is drawn as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Look {
    /// A stealthed unit's.
    Veil,
    /// Umbral Double's.
    Double,
}

/// How a shadow looks; `shade.wesl` draws it. Opacities are 0 (clear) to 1.
struct Style {
    ink: palette::Swatch,
    /// How much of the body's own colours stay in the dark.
    own: f32,
    rim: palette::Swatch,
    /// The outline's light, and how thin it is (the power of its falloff).
    glow: f32,
    thin: f32,
    /// How solid it is facing the viewer and along its outline.
    facing: f32,
    edge: f32,
    /// How much of that its pulse takes away, and the seconds one lasts.
    pulse: f32,
    period: f32,
    /// How much the smoke drifting through it thins it.
    smoke: f32,
    /// The height (m) below which it thins into the floor.
    feet: f32,
    /// How solid it begins, and the seconds until it is as above.
    begins: f32,
    comes: f32,
}

impl Look {
    fn style(self) -> Style {
        match self {
            // The body is still there, only dimmed: some of its own
            // colours, thin enough to see the arena through.
            Self::Veil => Style {
                ink: palette::OBSIDIAN_1,
                own: 0.07,
                rim: palette::ARCANE_3,
                glow: 0.8,
                thin: 2.6,
                facing: 0.8,
                edge: 1.0,
                pulse: 0.28,
                period: 3.2,
                smoke: 0.45,
                feet: 0.0,
                begins: 1.0,
                comes: 0.35,
            },
            // A shadow stood upright: almost no colour, almost solid.
            Self::Double => Style {
                ink: palette::OBSIDIAN_1,
                own: 0.035,
                rim: palette::ARCANE_4,
                glow: 0.5,
                thin: 2.6,
                facing: 1.0,
                edge: 1.0,
                pulse: 0.0,
                period: 1.0,
                smoke: 0.26,
                feet: 0.4,
                begins: 0.0,
                comes: 0.4,
            },
        }
    }
}

/// [`Style`] and the body's own colour, as `shade.wesl` takes them
/// (linear).
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct ShadeUniform {
    ink: Vec4,
    rim: Vec4,
    solid: Vec4,
    moves: Vec4,
    base: Vec4,
}

/// One material of a body, drawn as a shadow.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(ShadeKey)]
pub(crate) struct ShadeMaterial {
    #[uniform(0)]
    look: ShadeUniform,
    #[texture(1)]
    #[sampler(2)]
    #[dependency]
    pub(crate) own: Option<Handle<Image>>,
    cull: Option<Face>,
    /// The body's depth only, drawn just before its blended colour.
    depth: bool,
}

/// What a [`ShadeMaterial`]'s pipeline depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ShadeKey {
    pub(crate) cull: Option<Face>,
    pub(crate) depth: bool,
}

impl From<&ShadeMaterial> for ShadeKey {
    fn from(material: &ShadeMaterial) -> Self {
        Self {
            cull: material.cull,
            depth: material.depth,
        }
    }
}

const SHADER: &str = "embedded://arena_client/shade.wesl";

impl Material for ShadeMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    /// Blended, smooth and see-through (the user, 2026-12-20: the grain of
    /// samples left out read as "distorted, grainy/dotted"). Each part is
    /// drawn twice among the see-through things: first its depth alone, then
    /// its colour only where it is nearest, so a body never shows its own
    /// far side.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    /// Every part's depth is drawn before any part's colour on the same
    /// body (`Transparent3d` draws the farthest first; a metre covers a
    /// body), so no part shows another through it.
    fn depth_bias(&self) -> f32 {
        if self.depth { -1.0 } else { 0.0 }
    }

    /// A prepass would fill in the depth of what is left out.
    fn enable_prepass() -> bool {
        false
    }

    /// Shadows cast none.
    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = key.bind_group_data.cull;
        let fragment = descriptor.fragment.as_mut();
        if key.bind_group_data.depth {
            if let Some(depth) = descriptor.depth_stencil.as_mut() {
                depth.depth_write_enabled = Some(true);
            }
            if let Some(fragment) = fragment {
                fragment.shader_defs.push("SHADE_DEPTH".into());
                for target in fragment.targets.iter_mut().flatten() {
                    target.write_mask = ColorWrites::empty();
                }
            }
        }
        Ok(())
    }
}

impl ShadeMaterial {
    /// `source` drawn as `look`.
    fn of(source: &StandardMaterial, look: Look, depth: bool) -> Self {
        let style = look.style();
        let rgb = |swatch, by: f32, w| {
            let c = palette::color(swatch).to_linear();
            Vec4::new(c.red * by, c.green * by, c.blue * by, w)
        };
        let cutout = match source.alpha_mode {
            AlphaMode::Opaque => 0.0,
            AlphaMode::Mask(cutoff) => cutoff,
            _ => 0.5,
        };
        let base = source.base_color.to_linear();
        Self {
            look: ShadeUniform {
                ink: rgb(style.ink, 1.0, style.own),
                rim: rgb(style.rim, style.glow, style.thin),
                solid: Vec4::new(style.facing, style.edge, style.begins, cutout),
                moves: Vec4::new(style.pulse, style.period.recip(), style.smoke, style.feet),
                base: Vec4::new(base.red, base.green, base.blue, base.alpha),
            },
            own: source.base_color_texture.clone(),
            cull: source.cull_mode,
            depth,
        }
    }
}

/// On a body's mesh while a twin stands in for it.
#[derive(Component)]
pub(crate) struct Covered(Entity);

/// The twin: a mesh of a body in [`ShadeMaterial`], and how long it has been
/// one (s).
#[derive(Component)]
pub(crate) struct Twin {
    age: f32,
    /// Its child drawing the same mesh's depth just before it.
    depth: Entity,
}

/// A twin's depth, its child: see [`ShadeMaterial::alpha_mode`].
#[derive(Component)]
pub(crate) struct DepthTwin;

/// A part's shadow: its colour's material and its depth's.
type ColourAndDepth = (Handle<ShadeMaterial>, Handle<ShadeMaterial>);

/// The shadow materials in use, by the body's own and the look: bodies
/// alike share them, and the bodies' own are never edited.
#[derive(Resource, Default)]
pub(crate) struct Shades {
    /// The colour's and the depth's.
    materials: HashMap<(AssetId<StandardMaterial>, Look), ColourAndDepth>,
    /// The meshes drawn once behind a loading screen already.
    warmed: HashSet<(AssetId<Mesh>, AssetId<StandardMaterial>)>,
}

pub(crate) struct ShadePlugin;

impl Plugin for ShadePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "shade.wesl");
        app.add_plugins(MaterialPlugin::<ShadeMaterial>::default())
            .add_plugins(crate::sharpen::follow::<ShadeMaterial>)
            .init_resource::<Shades>()
            .add_systems(
                PostUpdate,
                // After the frame's scenes have spawned, before anything
                // looks at what is to be drawn.
                wear.before(bevy::asset::AssetEventSystems)
                    .before(bevy::transform::TransformSystems::Propagate)
                    .before(VisibilitySystems::CalculateBounds)
                    .before(VisibilitySystems::VisibilityPropagate),
            );
    }
}

/// The player whose shadow `fighter` is, if it is a mirror (ADR 0111):
/// drawn in its owner's body, at its size and in its stance.
pub(crate) fn caster_of(fighter: &Combatant) -> Option<usize> {
    fighter
        .unit
        .filter(|unit| unit.kind.unit().mirror.is_some())
        .map(|unit| unit.owner)
}

/// The shadow `actor` is drawn as: none for a unit that is down, gone or
/// hidden from this player.
pub(crate) fn look(practice: &Practice, actor: usize) -> Option<Look> {
    let fighter = practice.arena.fighters().get(actor)?;
    if fighter.health == 0 || !practice.shows(actor) {
        return None;
    }
    if caster_of(fighter).is_some() {
        return Some(Look::Double);
    }
    arena_sim::stealth::is_stealthed(&fighter.auras).then_some(Look::Veil)
}

type Part = (
    &'static Mesh3d,
    &'static MeshMaterial3d<StandardMaterial>,
    Option<&'static SkinnedMesh>,
    Has<DynamicSkinnedMeshBounds>,
    Option<&'static MeshMorphWeights>,
    Option<&'static RenderLayers>,
    Option<&'static Covered>,
    Option<&'static InheritedVisibility>,
);

/// Puts every unit's body in the shadow it is drawn as, and takes it out
/// again. Behind a loading screen each new kind of mesh is also drawn once
/// as a shadow, quite clear, so that the first one in play waits for no
/// pipeline (`pipeline_pacing` spreads them).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn wear(
    mut commands: Commands,
    practice: Res<Practice>,
    startup: Res<crate::startup::State>,
    time: Res<Time>,
    mut shades: ResMut<Shades>,
    materials: Res<Assets<StandardMaterial>>,
    mut made: ResMut<Assets<ShadeMaterial>>,
    visuals: Query<(Entity, &FighterVisual)>,
    children: Query<&Children>,
    parts: Query<Part>,
    covered: Query<(Entity, &Covered, Has<RenderLayers>)>,
    mut twins: Query<
        (
            Entity,
            &mut Twin,
            &mut MeshTag,
            &mut MeshMaterial3d<ShadeMaterial>,
            &mut Mesh3d,
        ),
        Without<MeshMaterial3d<StandardMaterial>>,
    >,
    mut depths: Query<
        (
            &mut MeshTag,
            &mut MeshMaterial3d<ShadeMaterial>,
            &mut Mesh3d,
        ),
        (
            With<DepthTwin>,
            Without<Twin>,
            Without<MeshMaterial3d<StandardMaterial>>,
        ),
    >,
) {
    let warming = startup.watching();
    // The meshes whose twins stay.
    let mut kept: HashSet<Entity> = HashSet::new();
    for (root, visual) in &visuals {
        let look = look(&practice, visual.0);
        if look.is_none() && !warming {
            continue;
        }
        for part in children.iter_descendants(root) {
            let Ok((mesh, material, skin, bounded, morph, layers, cover, seen)) = parts.get(part)
            else {
                continue;
            };
            let kind = (mesh.id(), material.id());
            // Only warming: one twin for each kind of mesh in view, over
            // the body.
            if look.is_none()
                && cover.is_none()
                && (shades.warmed.contains(&kind) || !seen.is_some_and(|seen| seen.get()))
            {
                continue;
            }
            let shown_as = look.unwrap_or(Look::Double);
            let wanted = match shades.materials.get(&(material.id(), shown_as)) {
                Some(handle) => handle.clone(),
                None => {
                    let Some(source) = materials.get(material.id()) else {
                        continue;
                    };
                    let handles = (
                        made.add(ShadeMaterial::of(source, shown_as, false)),
                        made.add(ShadeMaterial::of(source, shown_as, true)),
                    );
                    shades
                        .materials
                        .insert((material.id(), shown_as), handles.clone());
                    handles
                }
            };
            kept.insert(part);
            if look.is_some() {
                if layers != Some(&RenderLayers::none()) {
                    commands.entity(part).insert(RenderLayers::none());
                }
            } else if layers == Some(&RenderLayers::none()) {
                commands.entity(part).remove::<RenderLayers>();
            }
            if let Some(cover) = cover
                && let Ok((_, mut twin, mut tag, mut worn, mut shape)) = twins.get_mut(cover.0)
            {
                // The body's model detail may change under it.
                shape.set_if_neq(mesh.clone());
                if worn.0 != wanted.0 {
                    worn.0 = wanted.0.clone();
                }
                // A warming twin stays clear.
                twin.age = if look.is_some() {
                    twin.age + time.delta_secs()
                } else {
                    0.0
                };
                let come = (twin.age / shown_as.style().comes).clamp(0.0, 1.0);
                tag.set_if_neq(MeshTag::new((come * 255.0) as u32));
                if let Ok((mut tag, mut worn, mut shape)) = depths.get_mut(twin.depth) {
                    shape.set_if_neq(mesh.clone());
                    if worn.0 != wanted.1 {
                        worn.0 = wanted.1.clone();
                    }
                    tag.set_if_neq(MeshTag::new((come * 255.0) as u32));
                }
                continue;
            }
            if warming {
                shades.warmed.insert(kind);
            }
            let parts_of = |material: Handle<ShadeMaterial>| {
                (
                    mesh.clone(),
                    MeshMaterial3d(material),
                    MeshTag::new(0),
                    Transform::default(),
                    Visibility::Inherited,
                    NotShadowCaster,
                    NotShadowReceiver,
                )
            };
            let depth = commands
                .spawn((
                    Name::new("Shade depth"),
                    DepthTwin,
                    parts_of(wanted.1.clone()),
                ))
                .id();
            let twin = commands
                .spawn((
                    Name::new("Shade"),
                    Twin { age: 0.0, depth },
                    ChildOf(part),
                    parts_of(wanted.0.clone()),
                ))
                .id();
            commands.entity(depth).insert(ChildOf(twin));
            for drawn in [twin, depth] {
                let mut drawn = commands.entity(drawn);
                if let Some(skin) = skin {
                    drawn.insert(skin.clone());
                }
                if bounded {
                    drawn.insert(DynamicSkinnedMeshBounds);
                }
                if let Some(morph) = morph {
                    drawn.insert(morph.clone());
                }
            }
            commands.entity(part).insert(Covered(twin));
        }
    }
    for (part, cover, layered) in &covered {
        if kept.contains(&part) {
            continue;
        }
        commands.entity(cover.0).try_despawn();
        let mut body = commands.entity(part);
        body.try_remove::<Covered>();
        if layered {
            body.try_remove::<RenderLayers>();
        }
    }
    // Nobody in shadow: their materials go, so none outlives its body's.
    if kept.is_empty() && !shades.materials.is_empty() {
        shades.materials.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_sim::arena::{ActorInput, Arena, CastAction, Position};
    use arena_sim::auras::{Aura, Auras};
    use arena_sim::classes::Class;
    use arena_sim::spells::{SpellId, SummonId};
    use bevy::gltf::GltfMaterialName;

    /// A 1v1 of Nightblades and, as actor 2, player 0's `unit`.
    fn round(unit: Option<&str>) -> Practice {
        let nightblade = Class::from_id("nightblade").unwrap();
        let mut practice = Practice::seated(&arena_map::colosseum(), vec![nightblade; 2]);
        let mut fighters = practice.arena.fighters().to_vec();
        if let Some(id) = unit {
            let kind = SummonId::named(id).unwrap();
            let at = (fighters[1].position, fighters[0].facing);
            fighters.push(Combatant::summoned(kind, 0, nightblade, at, 0));
        }
        set(&mut practice, fighters);
        practice
    }

    fn set(practice: &mut Practice, fighters: Vec<Combatant>) {
        let layout = practice.arena.layout().clone();
        practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
        practice.facings = crate::spawn_facings(practice.arena.fighters());
    }

    fn veil(practice: &mut Practice, actor: usize, on: bool) {
        let aura = Aura {
            spell: SpellId::from_key("draw_the_veil").unwrap(),
            effect: 0,
            caster: actor,
            remaining_ticks: 100,
            amount: 100,
        };
        let mut fighters = practice.arena.fighters().to_vec();
        let worn = if on { vec![aura] } else { Vec::new() };
        fighters[actor].auras = Auras::from_list(&worn).unwrap();
        set(practice, fighters);
        assert_eq!(
            arena_sim::stealth::is_stealthed(&practice.arena.fighters()[actor].auras),
            on
        );
    }

    fn app(practice: Practice, ready: bool) -> App {
        let mut startup = crate::startup::State::default();
        if ready {
            startup.finish_for_tests();
        }
        let mut app = App::new();
        app.insert_resource(practice)
            .insert_resource(startup)
            .init_resource::<Time>()
            .init_resource::<Shades>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<ShadeMaterial>>()
            .add_systems(Update, wear);
        app
    }

    fn paint(app: &mut App, swatch: palette::Swatch) -> Handle<StandardMaterial> {
        app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::from(palette::color(swatch)))
    }

    /// A mesh under `parent`, as the part of a body.
    fn part(app: &mut App, parent: Entity, worn: &Handle<StandardMaterial>) -> Entity {
        app.world_mut()
            .spawn((
                ChildOf(parent),
                Mesh3d(Handle::default()),
                MeshMaterial3d(worn.clone()),
                GltfMaterialName("Skin".into()),
                InheritedVisibility::VISIBLE,
            ))
            .id()
    }

    fn body(app: &mut App, actor: usize) -> Entity {
        app.world_mut()
            .spawn((FighterVisual(actor), Transform::default()))
            .id()
    }

    /// The shadow standing in for `part`: its twin's material.
    fn shadow(app: &App, part: Entity) -> Option<ShadeMaterial> {
        let twin = app.world().get::<Covered>(part)?.0;
        assert_eq!(app.world().get::<ChildOf>(twin).unwrap().parent(), part);
        let worn = app
            .world()
            .get::<MeshMaterial3d<ShadeMaterial>>(twin)
            .unwrap();
        let made = app.world().resource::<Assets<ShadeMaterial>>();
        Some(made.get(&worn.0).unwrap().clone())
    }

    fn twins(app: &mut App) -> usize {
        app.world_mut().query::<&Twin>().iter(app.world()).count()
    }

    /// Drawn plainly: its own material, on the layer every camera sees, and
    /// nothing of a shadow left on it.
    fn assert_plain(app: &App, part: Entity, worn: &Handle<StandardMaterial>) {
        let world = app.world();
        assert_eq!(
            world
                .get::<MeshMaterial3d<StandardMaterial>>(part)
                .unwrap()
                .0,
            *worn
        );
        assert!(world.get::<RenderLayers>(part).is_none());
        assert!(world.get::<Covered>(part).is_none());
    }

    fn assert_covered(app: &App, part: Entity) -> ShadeMaterial {
        assert_eq!(
            app.world().get::<RenderLayers>(part),
            Some(&RenderLayers::none()),
            "the body itself is not drawn under its shadow"
        );
        shadow(app, part).expect("a shadow stands in")
    }

    #[test]
    fn a_stealthed_body_is_covered_whole_and_comes_back_as_it_then_is() {
        let mut practice = round(None);
        veil(&mut practice, 0, true);
        let mut app = app(practice, true);
        let (skin, steel, dyed) = (
            paint(&mut app, palette::SKIN_TAN),
            paint(&mut app, palette::NIGHT_11),
            paint(&mut app, palette::TEAL_4),
        );
        let (me, other) = (body(&mut app, 0), body(&mut app, 1));
        let chest = part(&mut app, me, &skin);
        let theirs = part(&mut app, other, &skin);
        app.update();
        let veiled = assert_covered(&app, chest);
        // Dark, see-through, pulsing, and still its own colour underneath.
        let look = veiled.look;
        assert!(look.ink.truncate().max_element() < 0.01);
        assert!(look.solid.x < 1.0 && look.moves.x > 0.0);
        let own = palette::color(palette::SKIN_TAN).to_linear();
        assert_eq!(look.base.x, own.red);
        // The other fighter wears the same material and keeps it.
        assert_plain(&app, theirs, &skin);
        let kept = app.world().resource::<Assets<StandardMaterial>>();
        assert_eq!(
            kept.get(&skin).unwrap().base_color,
            palette::color(palette::SKIN_TAN)
        );

        // A weapon that loads late, and another look put on meanwhile.
        let dagger = part(&mut app, chest, &steel);
        app.world_mut()
            .get_mut::<MeshMaterial3d<StandardMaterial>>(chest)
            .unwrap()
            .0 = dyed.clone();
        app.update();
        assert_covered(&app, dagger);
        let now = assert_covered(&app, chest).look.base;
        assert_ne!(now, look.base, "the shadow follows the new look");
        assert_eq!(twins(&mut app), 2);
        // The model detail changed meanwhile: the shadow has the new shape.
        let finer = Assets::<Mesh>::default().add(Cuboid::default());
        app.world_mut().get_mut::<Mesh3d>(chest).unwrap().0 = finer.clone();
        app.update();
        let twin = app.world().get::<Covered>(chest).unwrap().0;
        assert_eq!(app.world().get::<Mesh3d>(twin).unwrap().0, finer);
        // One replaced while stealthed leaves nothing behind.
        app.world_mut().despawn(dagger);
        let drawn = part(&mut app, chest, &steel);
        app.update();
        assert_covered(&app, drawn);
        assert_eq!(twins(&mut app), 2);

        veil(&mut app.world_mut().resource_mut::<Practice>(), 0, false);
        app.update();
        assert_plain(&app, chest, &dyed);
        assert_plain(&app, drawn, &steel);
        assert_eq!(twins(&mut app), 0);
        assert!(app.world().resource::<Shades>().materials.is_empty());
    }

    #[test]
    fn an_enemy_hidden_in_stealth_gets_no_shadow_and_one_slipping_away_loses_it() {
        let mut practice = round(None);
        veil(&mut practice, 1, true);
        assert_eq!(look(&practice, 1), Some(Look::Veil), "near enough to see");
        let mut app = app(practice, true);
        let skin = paint(&mut app, palette::SKIN_TAN);
        let enemy = body(&mut app, 1);
        let chest = part(&mut app, enemy, &skin);
        app.update();
        assert_covered(&app, chest);

        app.world_mut().resource_mut::<Practice>().hidden = vec![false, true];
        assert_eq!(look(app.world().resource::<Practice>(), 1), None);
        app.update();
        assert_plain(&app, chest, &skin);
        assert_eq!(twins(&mut app), 0, "nothing hints at where it is");
    }

    #[test]
    fn only_a_mirror_is_its_owners_shadow_and_it_rises_out_of_nothing() {
        for unit in ["test_ghoul", "rootbound_hound"] {
            let practice = round(Some(unit));
            assert_eq!(look(&practice, 2), None, "{unit}");
            assert_eq!(caster_of(&practice.arena.fighters()[2]), None, "{unit}");
        }
        let practice = round(Some("umbral_shade"));
        assert_eq!(look(&practice, 0), None);
        assert_eq!(look(&practice, 2), Some(Look::Double));
        assert_eq!(caster_of(&practice.arena.fighters()[2]), Some(0));
        let mut app = app(practice, true);
        let skin = paint(&mut app, palette::SKIN_TAN);
        let shade = body(&mut app, 2);
        let chest = part(&mut app, shade, &skin);
        app.update();
        let double = assert_covered(&app, chest).look;
        assert_eq!(double.solid.z, 0.0);
        let come = |app: &App| {
            let twin = app.world().get::<Covered>(chest).unwrap().0;
            app.world().get::<MeshTag>(twin).unwrap().value
        };
        assert_eq!(come(&app), 0);
        for _ in 0..60 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(16));
            app.update();
        }
        assert_eq!(come(&app), 255);

        // Gone, and raised again: out of nothing again.
        let there = app.world().resource::<Practice>().arena.fighters().to_vec();
        let mut gone = there.clone();
        gone[2].health = 0;
        set(&mut app.world_mut().resource_mut::<Practice>(), gone);
        app.update();
        assert_plain(&app, chest, &skin);
        set(&mut app.world_mut().resource_mut::<Practice>(), there);
        app.update();
        assert_eq!(come(&app), 0);
    }

    #[test]
    fn behind_a_loading_screen_each_kind_of_mesh_is_drawn_once_as_a_clear_shadow() {
        let mut app = app(round(None), false);
        let skin = paint(&mut app, palette::SKIN_TAN);
        let (me, other) = (body(&mut app, 0), body(&mut app, 1));
        let mine = part(&mut app, me, &skin);
        let theirs = part(&mut app, other, &skin);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(twins(&mut app), 1, "one mesh, worn by both");
        for part in [mine, theirs] {
            assert!(app.world().get::<RenderLayers>(part).is_none(), "drawn");
        }
        let tag = app
            .world_mut()
            .query_filtered::<&MeshTag, With<Twin>>()
            .single(app.world())
            .unwrap()
            .value;
        assert_eq!(tag, 0);
        app.world_mut()
            .resource_mut::<crate::startup::State>()
            .finish_for_tests();
        app.update();
        assert_plain(&app, mine, &skin);
        assert_plain(&app, theirs, &skin);
        assert_eq!(twins(&mut app), 0);
    }

    #[test]
    fn the_shade_strikes_as_its_owners_blow_is_repeated() {
        let mut practice = round(None);
        let mut fighters = practice.arena.fighters().to_vec();
        fighters[0].position = Position { x: 0, z: 1_500 };
        fighters[1].position = Position { x: 0, z: 0 };
        for fighter in &mut fighters {
            fighter.motion = None;
        }
        let facings = crate::spawn_facings(&fighters);
        fighters[0].facing = crate::binary_angle(facings[0]);
        set(&mut practice, fighters);
        let cast = |practice: &mut Practice, id: &str| {
            let action = Some(CastAction::Cast {
                spell: SpellId::from_key(id).unwrap(),
                target: Some(1),
            });
            let events = practice.arena.advance(&[ActorInput {
                action,
                facing: None,
                ..default()
            }]);
            crate::apply_practice_events(practice, events);
        };
        cast(&mut practice, "umbral_double");
        assert_eq!(look(&practice, 2), Some(Look::Double), "the shade rose");
        assert_eq!(practice.vfx.gesture(2), None);
        for _ in 0..arena_sim::TICKS_PER_SECOND * 2 {
            practice.arena.advance(&[]);
        }
        cast(&mut practice, "twinfang_cut");
        let own = practice.vfx.gesture(0).expect("the Nightblade's cut");
        assert_eq!(practice.vfx.gesture(2), Some(own));
    }
}
