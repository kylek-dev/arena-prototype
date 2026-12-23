//! Skins (ADR 0171): what an aura's look draws on its bearer's own body,
//! hardened blood set over the arms and chest (Blood Tithe), forged
//! hardened-blood armour on the arms and legs (Coagulant Skin), a pale
//! tint. Data: a look's
//! `skin` (`fx_data::SkinFile`).
//!
//! The body itself is never touched, as with the shadows (`shade.rs`):
//! each of its meshes in the regions the skin names (the character kits'
//! `Body_*` nodes and `Trunks`) gets a twin, a child drawing the same mesh
//! on the same bones in a [`SkinMaterial`] (`skin.wesl`), a few millimetres
//! off it. So a region shown or hidden, a model that loads late or another
//! look put on carries it along. The pattern is drawn on the mesh's rest
//! pose, so it sticks to the skin as the body moves.
//!
//! It crawls over the body as the aura begins and crumbles away as it
//! ends (its mesh tag carries how far along each is); a bearer that falls
//! keeps it crumbling, one hidden from this player loses it at once, and a
//! unit drawn as a shadow (the Veil, a mirror) shows none. Up to
//! [`MAX_SKINS`] at once on one body, each one more draw a mesh. A body
//! with no kit (a summon's stand-in) has no regions, and shows none.
//! Presentation only: it reads the auras the server sent, like the motes.
use std::collections::HashMap;

use bevy::{
    camera::visibility::{DynamicSkinnedMeshBounds, VisibilitySystems},
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{MeshTag, MeshVertexBufferLayoutRef, morph::MeshMorphWeights, skinning::SkinnedMesh},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, Face, ShaderType},
    shader::ShaderRef,
};

use super::{
    fx_data::{REGIONS, Skin},
    registry::Registry,
};
use crate::{FighterVisual, Practice};

/// Skins drawn at once on one body.
pub(crate) const MAX_SKINS: usize = 2;
/// How far up from a mesh its region's node may be: the mesh itself, the
/// node it is a primitive of, and that node's parent.
const REGION_DEPTH: usize = 3;

/// A [`Skin`] as `skin.wesl` takes it (linear colours).
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct SkinUniform {
    color: Vec4,
    deep: Vec4,
    edge: Vec4,
    shape: Vec4,
    moves: Vec4,
    origin: Vec4,
}

impl SkinUniform {
    pub(crate) fn of(skin: &Skin) -> Self {
        let (point, reach) = skin.from.point();
        Self {
            color: skin.color.extend(skin.opacity),
            deep: skin.deep.extend(skin.gloss),
            edge: skin.edge.extend(skin.glow),
            shape: Vec4::new(skin.cover, skin.scale, skin.lift, skin.pattern.id()),
            moves: Vec4::new(skin.pulse[0], skin.pulse[1], 0.0, 0.0),
            origin: Vec3::from(point).extend(reach),
        }
    }
}

/// One look's skin, shared by every body wearing it.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct SkinMaterial {
    #[uniform(0)]
    look: SkinUniform,
}

const SHADER: &str = "embedded://arena_client/spell_vfx/skin.wesl";

impl Material for SkinMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    /// What it covers it hides; its glow adds.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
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
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Only its near side: the body hides the far one anyway.
        descriptor.primitive.cull_mode = Some(Face::Back);
        Ok(())
    }
}

/// A twin drawing a skin over one mesh of a body.
#[derive(Component)]
pub(crate) struct SkinTwin;

/// A skin on one body: whose, which look's, how long it has been on and,
/// once its aura is gone, how long it has been crumbling (s), and its
/// twins by the mesh each covers.
struct Worn {
    actor: usize,
    look: String,
    skin: Skin,
    seed: u32,
    age: f32,
    ending: Option<f32>,
    twins: Vec<(Entity, Entity)>,
}

impl Worn {
    /// How far it has come over the body and how far it has crumbled,
    /// 0 to 1.
    fn state(&self) -> (f32, f32) {
        let come = if self.skin.spread > 0.0 {
            (self.age / self.skin.spread).min(1.0)
        } else {
            1.0
        };
        let gone = self
            .ending
            .map_or(0.0, |ending| (ending / self.skin.fade).min(1.0));
        (come, gone)
    }

    /// Its mesh tag: how far it has come and crumbled, a byte each, and
    /// a byte of its seed.
    fn tag(&self) -> u32 {
        let (come, gone) = self.state();
        let byte = |x: f32| (x * 255.0).round() as u32;
        byte(come) | (byte(gone) << 8) | ((self.seed & 255) << 16)
    }
}

/// The skins worn now, and their materials by look.
#[derive(Resource, Default)]
pub(crate) struct Skins {
    worn: Vec<Worn>,
    materials: HashMap<String, (SkinUniform, Handle<SkinMaterial>)>,
}

pub(crate) struct SkinPlugin;

impl Plugin for SkinPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "skin.wesl");
        app.add_plugins(MaterialPlugin::<SkinMaterial>::default())
            .init_resource::<Skins>()
            .add_systems(
                PostUpdate,
                // As the shadows: after the frame's scenes have spawned,
                // before anything looks at what is to be drawn.
                wear.after(crate::shade::wear)
                    .before(bevy::asset::AssetEventSystems)
                    .before(bevy::transform::TransformSystems::Propagate)
                    .before(VisibilitySystems::CalculateBounds)
                    .before(VisibilitySystems::VisibilityPropagate),
            );
    }
}

/// The skins `actor`'s auras draw on it now, at most [`MAX_SKINS`], each
/// with its look's id and a seed: none on a unit that is down, gone,
/// hidden from this player or drawn as a shadow.
pub(crate) fn borne(
    practice: &Practice,
    registry: &Registry,
    actor: usize,
) -> Vec<(String, Skin, u32)> {
    let mut found: Vec<(String, Skin, u32)> = Vec::new();
    let Some(fighter) = practice.arena.fighters().get(actor) else {
        return found;
    };
    if fighter.health == 0
        || !practice.shows(actor)
        || crate::shade::look(practice, actor).is_some()
    {
        return found;
    }
    for aura in fighter.auras.iter() {
        if found.len() >= MAX_SKINS {
            break;
        }
        let (look, _) = super::aura_look(registry, aura.spell, aura.effect);
        let Some(skin) = look.fx.as_ref().and_then(|moments| moments.skin) else {
            continue;
        };
        if found.iter().any(|(id, ..)| *id == look.id) {
            continue;
        }
        let seed = super::borne_salt(actor, aura.spell);
        found.push((look.id.clone(), skin, seed));
    }
    found
}

/// Which of [`REGIONS`] `part` lies in, as a bit: by its own name or a
/// near ancestor's (a kit's region node, or one of its primitives).
fn region_of(part: Entity, names: &Query<&Name>, parents: &Query<&ChildOf>) -> Option<u16> {
    let mut at = part;
    for _ in 0..REGION_DEPTH {
        if let Ok(name) = names.get(at) {
            let name = name.as_str();
            let found = REGIONS.iter().position(|(_, node)| {
                name == *node
                    || name
                        .strip_prefix(node)
                        .is_some_and(|rest| rest.starts_with('.'))
            });
            if let Some(i) = found {
                return Some(1 << i);
            }
        }
        at = parents.get(at).ok()?.parent();
    }
    None
}

type Part = (
    &'static Mesh3d,
    Option<&'static SkinnedMesh>,
    Has<DynamicSkinnedMeshBounds>,
    Option<&'static MeshMorphWeights>,
);

/// Lays each skin borne on its body, crawling on, and takes it off again,
/// crumbling.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn wear(
    mut commands: Commands,
    practice: Res<Practice>,
    time: Res<Time>,
    mut skins: ResMut<Skins>,
    mut made: ResMut<Assets<SkinMaterial>>,
    visuals: Query<(Entity, &FighterVisual)>,
    children: Query<&Children>,
    parts: Query<Part, (With<MeshMaterial3d<StandardMaterial>>, Without<SkinTwin>)>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    mut twins: Query<
        (&mut MeshTag, &mut Mesh3d),
        (With<SkinTwin>, Without<MeshMaterial3d<StandardMaterial>>),
    >,
) {
    let registry = Registry::embedded();
    let dt = time.delta_secs();
    let skins = &mut *skins;
    let count = practice.arena.fighters().len();
    let wanted: Vec<Vec<(String, Skin, u32)>> = (0..count)
        .map(|actor| borne(&practice, registry, actor))
        .collect();
    // Age what is worn; what is no longer borne crumbles, and goes once it
    // has (at once from a unit no longer shown).
    skins.worn.retain_mut(|worn| {
        let still = wanted
            .get(worn.actor)
            .is_some_and(|list| list.iter().any(|(id, ..)| *id == worn.look));
        let shown =
            practice.shows(worn.actor) && crate::shade::look(&practice, worn.actor).is_none();
        let keep = if still {
            worn.ending = None;
            worn.age += dt;
            true
        } else if shown {
            let ending = worn.ending.unwrap_or(0.0) + dt;
            worn.ending = Some(ending);
            ending < worn.skin.fade
        } else {
            false
        };
        if !keep {
            for (_, twin) in worn.twins.drain(..) {
                commands.entity(twin).try_despawn();
            }
        }
        keep
    });
    for (actor, list) in wanted.into_iter().enumerate() {
        for (look, skin, seed) in list {
            if !skins
                .worn
                .iter()
                .any(|worn| worn.actor == actor && worn.look == look)
            {
                skins.worn.push(Worn {
                    actor,
                    look,
                    skin,
                    seed,
                    age: 0.0,
                    ending: None,
                    twins: Vec::new(),
                });
            }
        }
    }
    if skins.worn.is_empty() {
        // Nobody wears one: their materials go, so none outlives its look.
        skins.materials.clear();
        return;
    }
    let roots: HashMap<usize, Entity> = visuals
        .iter()
        .map(|(root, visual)| (visual.0, root))
        .collect();
    for worn in &mut skins.worn {
        let uniform = SkinUniform::of(&worn.skin);
        let material = match skins.materials.get(&worn.look) {
            Some((was, handle)) if *was == uniform => handle.clone(),
            _ => {
                let handle = made.add(SkinMaterial { look: uniform });
                skins
                    .materials
                    .insert(worn.look.clone(), (uniform, handle.clone()));
                handle
            }
        };
        let tag = worn.tag();
        // A twin whose mesh went (a kit swapped) went with it.
        worn.twins.retain(|(_, twin)| twins.contains(*twin));
        let Some(&root) = roots.get(&worn.actor) else {
            continue;
        };
        for part in children.iter_descendants(root) {
            let Ok((mesh, skinned, bounded, morph)) = parts.get(part) else {
                continue;
            };
            if region_of(part, &names, &parents).is_none_or(|bit| (worn.skin.regions & bit) == 0) {
                continue;
            }
            if let Some(&(_, twin)) = worn.twins.iter().find(|(covered, _)| *covered == part) {
                if let Ok((mut worn_tag, mut shape)) = twins.get_mut(twin) {
                    worn_tag.set_if_neq(MeshTag::new(tag));
                    // The body's model detail may change under it.
                    shape.set_if_neq(mesh.clone());
                }
                continue;
            }
            let mut twin = commands.spawn((
                Name::new("Skin"),
                SkinTwin,
                ChildOf(part),
                mesh.clone(),
                MeshMaterial3d(material.clone()),
                MeshTag::new(tag),
                Transform::default(),
                Visibility::Inherited,
                NotShadowCaster,
                NotShadowReceiver,
            ));
            if let Some(skinned) = skinned {
                twin.insert(skinned.clone());
            }
            if bounded {
                twin.insert(DynamicSkinnedMeshBounds);
            }
            if let Some(morph) = morph {
                twin.insert(morph.clone());
            }
            worn.twins.push((part, twin.id()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell_vfx::fx_data::region_bits;
    use arena_sim::auras::{Aura, Auras};
    use arena_sim::classes::Class;
    use arena_sim::spells::SpellId;

    fn round() -> Practice {
        let bloodbinder = Class::from_id("bloodbinder").unwrap();
        Practice::seated(&arena_map::colosseum(), vec![bloodbinder; 2])
    }

    fn bear(practice: &mut Practice, actor: usize, spells: &[&str]) {
        let auras: Vec<Aura> = spells
            .iter()
            .map(|key| Aura {
                spell: SpellId::from_key(key).unwrap(),
                effect: 0,
                caster: actor,
                remaining_ticks: 100,
                amount: 0,
            })
            .collect();
        let mut fighters = practice.arena.fighters().to_vec();
        fighters[actor].auras = Auras::from_list(&auras).unwrap();
        let layout = practice.arena.layout().clone();
        practice.arena = arena_sim::arena::Arena::restore(layout, 0, fighters, None).unwrap();
    }

    fn app(practice: Practice) -> App {
        let mut app = App::new();
        app.insert_resource(practice)
            .init_resource::<Time>()
            .init_resource::<Skins>()
            .init_resource::<Assets<SkinMaterial>>()
            .add_systems(Update, wear);
        app
    }

    /// A kit body for `actor`: region nodes, each with a mesh primitive
    /// under it, a hair mesh and a weapon in the hand.
    fn body(app: &mut App, actor: usize) -> HashMap<&'static str, Entity> {
        let world = app.world_mut();
        let worn = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let root = world
            .spawn((FighterVisual(actor), Transform::default()))
            .id();
        let mut parts = HashMap::new();
        for node in [
            "Body_Head",
            "Body_Chest",
            "Body_UpperArms",
            "Body_Shins",
            "Hair_SweptBack",
            "hand_r",
        ] {
            let at = world.spawn((Name::new(node), ChildOf(root))).id();
            let mesh = world
                .spawn((
                    Name::new(format!("{node}.0")),
                    ChildOf(at),
                    Mesh3d(Handle::default()),
                    MeshMaterial3d(worn.clone()),
                ))
                .id();
            parts.insert(node, mesh);
        }
        parts
    }

    fn twin_of(app: &mut App, part: Entity) -> Option<Entity> {
        let mut query = app
            .world_mut()
            .query_filtered::<(Entity, &ChildOf), With<SkinTwin>>();
        query
            .iter(app.world())
            .find(|(_, parent)| parent.parent() == part)
            .map(|(twin, _)| twin)
    }

    fn twins(app: &mut App) -> usize {
        let mut query = app.world_mut().query::<&SkinTwin>();
        query.iter(app.world()).count()
    }

    fn step(app: &mut App, seconds: f32) {
        let frames = (seconds / 0.05).ceil() as usize;
        for _ in 0..frames {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(50));
            app.update();
        }
    }

    fn come_and_gone(app: &App, twin: Entity) -> (u32, u32) {
        let tag = app.world().get::<MeshTag>(twin).unwrap().value;
        (tag & 255, (tag >> 8) & 255)
    }

    #[test]
    fn regions_and_their_groups_name_the_kits_nodes() {
        assert_eq!(region_bits("chest"), Some(1 << 2));
        let arms = region_bits("arms").unwrap();
        assert_eq!(arms.count_ones(), 4);
        let body = region_bits("body").unwrap();
        assert_eq!(
            body & region_bits("head").unwrap(),
            0,
            "the face stays clear"
        );
        assert_eq!(body.count_ones() as usize, REGIONS.len() - 1);
        assert_eq!(region_bits("tail"), None);
        // Every kit names the same regions the file may.
        for kit in [
            "meshy-human-male",
            "meshy-human-female",
            "meshy-undead-male",
            "meshy-undead-female",
        ] {
            let path = format!(
                "{}/../../assets/characters/kits/{kit}/kit.json",
                env!("CARGO_MANIFEST_DIR")
            );
            let text = std::fs::read_to_string(path).unwrap();
            let json: serde_json::Value = serde_json::from_str(&text).unwrap();
            let nodes: Vec<&str> = json["regions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|node| node.as_str().unwrap())
                .collect();
            let ours: Vec<&str> = REGIONS.iter().map(|(_, node)| *node).collect();
            assert_eq!(nodes, ours, "{kit}");
        }
    }

    #[test]
    fn blood_tithe_and_coagulant_skin_draw_on_the_body() {
        let registry = Registry::embedded();
        let skin = |key: &str| {
            registry
                .look(SpellId::from_key(key).unwrap())
                .fx
                .as_ref()
                .and_then(|moments| moments.skin)
                .unwrap_or_else(|| panic!("{key} has a skin"))
        };
        let tithe = skin("ichor_carapace");
        let chest = region_bits("chest").unwrap();
        let arms = region_bits("upper_arms").unwrap();
        let head = region_bits("head").unwrap();
        assert_eq!(tithe.regions & (chest | arms), chest | arms);
        assert_eq!(tithe.regions & head, 0, "the face stays clear");
        let coagulant = skin("coagulant_skin");
        assert_eq!(coagulant.regions & head, 0, "the face stays clear");
        // The armour lies on the skin a player sees: the shirt covers the
        // torso.
        let limbs = region_bits("arms").unwrap() | region_bits("legs").unwrap();
        assert_eq!(coagulant.regions, limbs, "arms and legs only");
        let torso = region_bits("torso").unwrap() | region_bits("trunks").unwrap();
        assert_eq!(coagulant.regions & torso, 0, "nothing on the torso");
        assert!(coagulant.cover >= tithe.cover, "a shell, not markings");
        for skin in [tithe, coagulant] {
            assert!(skin.spread > 0.0 && skin.fade > 0.0);
        }
    }

    #[test]
    fn a_skin_crawls_on_over_its_regions_and_crumbles_off() {
        let mut practice = round();
        bear(&mut practice, 0, &["ichor_carapace"]);
        let mut app = app(practice);
        app.init_resource::<Assets<StandardMaterial>>();
        let parts = body(&mut app, 0);
        let theirs = body(&mut app, 1);
        app.update();
        let chest = twin_of(&mut app, parts["Body_Chest"]).expect("on the chest");
        assert!(
            twin_of(&mut app, parts["Body_UpperArms"]).is_some(),
            "on the arms"
        );
        for clear in ["Body_Head", "Hair_SweptBack", "hand_r"] {
            assert!(
                twin_of(&mut app, parts[clear]).is_none(),
                "{clear} stays clear"
            );
        }
        for part in theirs.values() {
            assert!(twin_of(&mut app, *part).is_none(), "only on its bearer");
        }
        // It comes over the body, then stays whole.
        let (come, gone) = come_and_gone(&app, chest);
        assert!(come < 255 && gone == 0, "{come}");
        step(&mut app, 2.0);
        assert_eq!(come_and_gone(&app, chest), (255, 0));
        let drawn = twins(&mut app);

        // The aura ends: it crumbles, then goes, and the body is as it was.
        bear(&mut app.world_mut().resource_mut::<Practice>(), 0, &[]);
        step(&mut app, 0.1);
        let (_, gone) = come_and_gone(&app, chest);
        assert!(gone > 0 && gone < 255, "{gone}");
        assert_eq!(twins(&mut app), drawn, "still there while it crumbles");
        step(&mut app, 2.0);
        assert_eq!(twins(&mut app), 0);
        assert!(app.world().resource::<Skins>().materials.is_empty());
        assert!(app.world().get_entity(parts["Body_Chest"]).is_ok());
    }

    #[test]
    fn two_skins_lie_together_and_a_hidden_bearer_loses_them_at_once() {
        let mut practice = round();
        bear(&mut practice, 0, &["ichor_carapace", "coagulant_skin"]);
        let mut app = app(practice);
        app.init_resource::<Assets<StandardMaterial>>();
        let parts = body(&mut app, 0);
        app.update();
        let mut query = app.world_mut().query_filtered::<&ChildOf, With<SkinTwin>>();
        let mut on = |app: &App, part: &str| {
            query
                .iter(app.world())
                .filter(|parent| parent.parent() == parts[part])
                .count()
        };
        assert_eq!(on(&app, "Body_UpperArms"), 2, "one twin a skin");
        assert_eq!(on(&app, "Body_Chest"), 1, "the armour leaves the chest");
        assert!(
            twin_of(&mut app, parts["Body_Shins"]).is_some(),
            "the armour reaches the legs"
        );

        app.world_mut().resource_mut::<Practice>().hidden = vec![true, false];
        app.update();
        assert_eq!(twins(&mut app), 0, "nothing hints at where it is");
    }
}
