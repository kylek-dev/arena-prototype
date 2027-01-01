//! Fighter appearance from customizable character kits (ADR 0040).
//!
//! The browser resolves each fighter's look (local player, practice opponents,
//! or networked peers) against the kit manifest into a render spec: which kit,
//! which named part nodes are visible, per-slot material tints/texture variants
//! and morph weights (a race build, face presets). This module only applies those specs per actor;
//! it knows nothing about hairstyles or outfits.
//! Presentation only: nothing here reaches the simulation.
use arena_sim::classes::Class;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// One look per fighter the client can draw (a hub world's roster).
use crate::MAX_ACTORS as MAX_FIGHTERS;
use bevy::{gltf::GltfMaterialName, mesh::morph::MorphWeights, prelude::*};

use crate::character::{
    CharacterFallback, CharacterModel, FallbackActor, KitCache, Profile, QUATERNIUS_FEMALE,
};
use crate::worn_gear::{Slot, Slots};

/// Manifest id meaning "assemble fighters from customizable kits".
pub const KITS_MODEL: &str = "quaternius-kits";

/// A kit as the manifest gives it: its file, its measured rest sole and
/// crown (m, as built), and its race and sex, which name how tall it is
/// drawn (`[body.heights]` of assets/data/visuals/).
#[derive(Clone, Debug, PartialEq)]
pub struct KitRef {
    pub id: String,
    pub path: String,
    pub sole: f32,
    pub top: f32,
    pub ancestry: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MaterialOverride {
    pub name: String,
    /// sRGB multiplier; components may slightly exceed 1 to lighten.
    pub tint: [f32; 3],
    /// Replacement base-colour texture, or `None` for the kit's own.
    pub texture: Option<String>,
}

/// One morph target of a node, by its place among the node's targets.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub node: String,
    pub target: usize,
    pub weight: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub kit: KitRef,
    pub parts: Vec<(String, bool)>,
    pub materials: Vec<MaterialOverride>,
    pub morph: Option<(String, f32)>,
    /// Morph target weights per named node, in the node's own target order
    /// (face presets, ADR 0053). Empty for kits without them.
    pub morphs: Vec<(String, Vec<f32>)>,
    /// Single morph targets beside those: the body's muscle (ADR 0181), whose
    /// target comes after the presets', the ear fold's and the expression's.
    pub shapes: Vec<Shape>,
    /// The weapon glows worn (ADR 0150): `(class, off hand, glow id)`, the
    /// fighter's class picking its own; one the visuals registry does not
    /// know shows nothing.
    pub glows: Vec<(Class, bool, String)>,
    /// The armor slots whose piece is worn but not seen (ADR 0207).
    pub(crate) hidden_gear: Slots,
}

/// Most weapons a spec may name a glow for: both hands of every class.
const MAX_GLOWS: usize = 2 * Class::ALL.len();

/// Most nodes and targets per node a spec may set morph weights on.
const MAX_MORPH_NODES: usize = 32;
const MAX_MORPH_TARGETS: usize = 16;
/// Most single morph targets a spec may set, and the highest one (Bevy's
/// `MAX_MORPH_WEIGHTS`).
const MAX_SHAPES: usize = 64;
const MAX_TARGETS: u64 = 256;

impl Spec {
    /// Parses one browser render spec from a JSON string. Anything malformed is
    /// rejected whole rather than half-applied.
    #[cfg(test)]
    pub fn parse(json: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(json).ok()?;
        Self::from_value(&value)
    }

    pub fn from_value(value: &serde_json::Value) -> Option<Self> {
        let kit = value.get("kit")?;
        let finite = |v: &serde_json::Value| v.as_f64().filter(|n| n.is_finite()).map(|n| n as f32);
        let path = kit.get("path")?.as_str()?;
        // Asset paths stay inside the served character folder.
        if !path.starts_with("characters/") || path.contains("..") || !path.ends_with(".glb") {
            return None;
        }
        let sole = finite(kit.get("sole")?)?;
        let kit = KitRef {
            id: kit.get("id")?.as_str()?.to_owned(),
            path: path.to_owned(),
            sole,
            // A rest body 0.1 to 10 m tall, so its scale is a sane one.
            top: finite(kit.get("top")?).filter(|top| (0.1..10.0).contains(&(top - sole)))?,
            ancestry: kit.get("ancestry")?.as_str()?.to_owned(),
            body: kit.get("body")?.as_str()?.to_owned(),
        };
        let parts = value
            .get("parts")?
            .as_array()?
            .iter()
            .map(|part| Some((part.get(0)?.as_str()?.to_owned(), part.get(1)?.as_bool()?)))
            .collect::<Option<Vec<_>>>()?;
        let materials = value
            .get("materials")?
            .as_array()?
            .iter()
            .map(|m| {
                let tint = m.get("tint")?.as_array()?;
                let tint = [0, 1, 2].map(|i| tint.get(i).and_then(finite));
                let texture = match m.get("texture") {
                    None | Some(serde_json::Value::Null) => None,
                    Some(t) => {
                        let t = t.as_str()?;
                        // PNG variants, or JPEG ones (the undead complexions, ADR 0142).
                        let image = [".png", ".jpg"].iter().any(|ext| t.ends_with(ext));
                        if !t.starts_with("characters/") || t.contains("..") || !image {
                            return None;
                        }
                        Some(t.to_owned())
                    }
                };
                Some(MaterialOverride {
                    name: m.get("name")?.as_str()?.to_owned(),
                    tint: [tint[0]?, tint[1]?, tint[2]?].map(|c| c.clamp(0.0, 2.0)),
                    texture,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let morph = match value.get("morph") {
            None | Some(serde_json::Value::Null) => None,
            Some(m) => Some((
                m.get("node")?.as_str()?.to_owned(),
                finite(m.get("weight")?)?.clamp(0.0, 1.0),
            )),
        };
        let morphs = match value.get("morphs") {
            None | Some(serde_json::Value::Null) => Vec::new(),
            Some(list) => list
                .as_array()
                .filter(|list| list.len() <= MAX_MORPH_NODES)?
                .iter()
                .map(|m| {
                    let weights = m.get("weights")?.as_array()?;
                    if weights.len() > MAX_MORPH_TARGETS {
                        return None;
                    }
                    let weights = weights
                        .iter()
                        .map(|w| finite(w).map(|w| w.clamp(0.0, 1.0)))
                        .collect::<Option<Vec<_>>>()?;
                    Some((m.get("node")?.as_str()?.to_owned(), weights))
                })
                .collect::<Option<Vec<_>>>()?,
        };
        let shapes = match value.get("shapes") {
            None | Some(serde_json::Value::Null) => Vec::new(),
            Some(list) => list
                .as_array()
                .filter(|list| list.len() <= MAX_SHAPES)?
                .iter()
                .map(|shape| {
                    let target = shape.get("target")?.as_u64().filter(|t| *t < MAX_TARGETS)?;
                    Some(Shape {
                        node: shape.get("node")?.as_str()?.to_owned(),
                        target: target as usize,
                        weight: finite(shape.get("weight")?)?.clamp(0.0, 1.0),
                    })
                })
                .collect::<Option<Vec<_>>>()?,
        };
        // `["head", ...]`; what is no slot (a weapon) hides nothing.
        let hidden_gear = value
            .get("hidden_gear")
            .and_then(|slots| slots.as_array())
            .into_iter()
            .flatten()
            .filter_map(|slot| Slot::from_id(slot.as_str()?))
            .collect();
        // `{"<class id>.main" | "<class id>.off": glow id}`, as the door
        // lists them; a malformed entry is no glow rather than no look.
        let glows = value
            .get("glows")
            .and_then(|glows| glows.as_object())
            .map(|glows| {
                glows
                    .iter()
                    .filter_map(|(weapon, id)| {
                        let (class, hand) = weapon.split_once('.')?;
                        let off = match hand {
                            "main" => false,
                            "off" => true,
                            _ => return None,
                        };
                        let id = id.as_str()?;
                        let class = Class::from_id(class)?;
                        arena_sim::data::is_vfx_id(id).then(|| (class, off, id.to_owned()))
                    })
                    .take(MAX_GLOWS)
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            kit,
            parts,
            materials,
            morph,
            morphs,
            shapes,
            glows,
            hidden_gear,
        })
    }

    /// The glow a fighter of `class` wears in its off or main hand.
    pub fn glow(&self, class: Class, off: bool) -> Option<&str> {
        self.glows
            .iter()
            .find(|(worn, hand, _)| *worn == class && *hand == off)
            .map(|(.., id)| id.as_str())
    }

    pub fn visible(&self, name: &str) -> Option<bool> {
        self.parts
            .iter()
            .find(|(part, _)| part == name)
            .map(|(_, shown)| *shown)
    }
}

/// Parses either a per-fighter roster payload (`{"specs":[spec0, ...]}`) or a
/// legacy single-player spec JSON (mapped to actor 0).
pub fn parse_roster(json: &str) -> Option<[Option<Spec>; MAX_FIGHTERS]> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let mut out: [Option<Spec>; MAX_FIGHTERS] = std::array::from_fn(|_| None);
    if let Some(specs) = value.get("specs").and_then(serde_json::Value::as_array) {
        if specs.is_empty() || specs.len() > MAX_FIGHTERS {
            return None;
        }
        for (slot, entry) in out.iter_mut().zip(specs) {
            if entry.is_null() {
                *slot = None;
            } else {
                *slot = Some(Spec::from_value(entry)?);
            }
        }
        return Some(out);
    }
    out[0] = Some(Spec::from_value(&value)?);
    Some(out)
}

/// A stable `&'static Profile` per kit: the rest of the client keeps treating
/// profiles as static data. At most one entry per kit id is ever created.
pub fn kit_profile(kit: &KitRef) -> &'static Profile {
    static PROFILES: OnceLock<Mutex<Vec<&'static Profile>>> = OnceLock::new();
    let mut profiles = PROFILES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(profile) = profiles.iter().find(|p| {
        p.id == kit.id
            && p.path == kit.path
            && p.sole == kit.sole
            && p.top == kit.top
            && p.ancestry == kit.ancestry
            && p.sex == kit.body
    }) {
        return profile;
    }
    let leak = |text: &str| -> &'static str { Box::leak(text.to_owned().into_boxed_str()) };
    let profile: &'static Profile = Box::leak(Box::new(Profile {
        id: leak(&kit.id),
        path: leak(&kit.path),
        sole: kit.sole,
        top: kit.top,
        ancestry: leak(&kit.ancestry),
        sex: leak(&kit.body),
        // Every kit carries the same retargeted UAL1 clips.
        timing: QUATERNIUS_FEMALE.timing,
    }));
    profiles.push(profile);
    profile
}

/// The last per-fighter specs received from the browser.
#[derive(Resource)]
pub struct Desired {
    revision: Option<f64>,
    specs: [Option<Spec>; MAX_FIGHTERS],
    /// Whose look an actor wears instead of its own: a mirror's, its
    /// owner's ([`lend`]).
    lent: [Option<usize>; MAX_FIGHTERS],
    /// Bumped per actor whenever the look it wears changes, so only that fighter re-applies.
    generations: [u64; MAX_FIGHTERS],
    /// Nobody but the player is on show, so no other body is loaded: on the
    /// launcher page and on the way into the hub the practice round behind
    /// is never seen, nor is its opponent behind the character maker.
    alone: bool,
}

impl Default for Desired {
    fn default() -> Self {
        Self {
            revision: None,
            specs: std::array::from_fn(|_| None),
            lent: [None; MAX_FIGHTERS],
            generations: [0; MAX_FIGHTERS],
            alone: false,
        }
    }
}

impl Desired {
    /// The look `actor` wears: its own, or the one it is lent.
    pub fn spec_for(&self, actor: usize) -> Option<&Spec> {
        let from = self.lent.get(actor).copied().flatten().unwrap_or(actor);
        self.specs.get(from).and_then(Option::as_ref)
    }

    /// Lends `actor` the look of `from`, or (`None`) gives it back its own.
    /// Whether that changed whose it wears.
    pub fn lend(&mut self, actor: usize, from: Option<usize>) -> bool {
        match self.lent.get_mut(actor) {
            Some(lent) if *lent != from => {
                *lent = from;
                self.generations[actor] += 1;
                true
            }
            _ => false,
        }
    }

    pub fn generation_for(&self, actor: usize) -> u64 {
        self.generations.get(actor).copied().unwrap_or(0)
    }

    /// Each actor's look, in order; actors past the end have none.
    pub fn set_roster(&mut self, next: impl IntoIterator<Item = Option<Spec>>) {
        let next = next
            .into_iter()
            .chain(std::iter::repeat(None))
            .take(MAX_FIGHTERS);
        for (actor, spec) in next.enumerate() {
            if self.specs[actor] != spec {
                self.specs[actor] = spec;
                self.generations[actor] += 1;
                for (borrower, from) in self.lent.iter().enumerate() {
                    if *from == Some(actor) {
                        self.generations[borrower] += 1;
                    }
                }
            }
        }
    }
}

/// The close-up character view used by the customization screen.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq)]
pub struct Preview {
    pub open: bool,
    /// Extra turn around the character, radians.
    pub yaw: f32,
    /// Camera height angle, radians: positive looks down from above, as the
    /// ordinary orbit's pitch, and clamped to the same limit.
    pub pitch: f32,
    /// 0 = full body, 1 = face.
    pub zoom: f32,
    /// Eased zoom actually framed.
    pub shown_zoom: f32,
}

impl Preview {
    /// The default view's lift, a touch above level.
    pub const LEVEL_PITCH: f32 = 0.08;

    // Called by the browser bridge and tests; native builds read a stub.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn from_values(
        open: Option<f64>,
        yaw: Option<f64>,
        zoom: Option<f64>,
        pitch: Option<f64>,
    ) -> Self {
        let finite = |v: Option<f64>| v.filter(|n| n.is_finite()).map(|n| n as f32);
        Self {
            open: open == Some(1.0),
            yaw: finite(yaw).unwrap_or(0.0),
            // Older shells send no pitch: the slight lift they always had.
            pitch: finite(pitch)
                .unwrap_or(Self::LEVEL_PITCH)
                .clamp(-crate::camera::PITCH_LIMIT, crate::camera::PITCH_LIMIT),
            zoom: finite(zoom).unwrap_or(0.0).clamp(0.0, 1.0),
            shown_zoom: 0.0,
        }
    }

    /// Focus height above the feet and boom length for the eased zoom, on
    /// a body `stature` times the visuals file's (`Statures::factor`): the
    /// face it zooms to is as high as the body is tall.
    pub fn framing(&self, stature: f32) -> (f32, f32) {
        let t = self.shown_zoom;
        ((1.0 + 0.68 * t) * stature, 3.6 + (0.95 - 3.6) * t)
    }
}

/// Marks a spawned kit scene root: which fighter owns it, which kit it is,
/// whether its glTF scene has finished instantiating, mesh count, the spec
/// generation it shows, and its material overrides per slot: the source
/// glTF material's id and value, and the shared overridden handle it wears.
#[derive(Component)]
pub struct KitInstance {
    pub actor: usize,
    pub path: String,
    pub ready: bool,
    pub meshes: usize,
    pub applied: Option<u64>,
    /// Who wears it in a hub world: their slot's id. None in a match or
    /// practice, where nobody takes another's place.
    holder: Option<u32>,
    /// The pictures of the look it is about to wear and that look's
    /// generation, until they are in.
    awaited: Option<(u64, Vec<Handle<Image>>)>,
    slot_materials: HashMap<
        String,
        (
            AssetId<StandardMaterial>,
            StandardMaterial,
            Handle<StandardMaterial>,
        ),
    >,
}

/// One overridden material: its source glTF material, the tint's bits and
/// the replacement texture.
type LookKey = (AssetId<StandardMaterial>, [u32; 3], Option<String>);

/// Overridden kit materials shared between fighters: fighters wearing the
/// same look wear the same material, so their draws can batch. A look no
/// fighter wears any longer is dropped. Never edited in place: a changed
/// look is another material.
#[derive(Default)]
pub struct SharedLooks(HashMap<LookKey, Handle<StandardMaterial>>);
impl KitInstance {
    pub fn new_for(actor: usize, path: &str) -> Self {
        Self {
            actor,
            path: path.to_owned(),
            ready: false,
            meshes: 0,
            applied: None,
            holder: None,
            awaited: None,
            slot_materials: HashMap::new(),
        }
    }
}

/// Whether `actor` is drawn in a kit: nobody in an empty slot, not a summoned
/// unit with a body of its own (`unit_body`), and not a practice post, which
/// has a wooden figure of its own. Their looks are the
/// default one, whose body would load for no one to wear.
pub(crate) fn wears_a_kit(desired: &Desired, practice: &crate::Practice, actor: usize) -> bool {
    use arena_sim::arena::Occupant;
    if actor != 0 && desired.alone {
        return false;
    }
    let fighter = practice.arena.fighters().get(actor);
    if fighter.and_then(crate::unit_body::model_of).is_some() {
        return false;
    }
    practice
        .arena
        .slots()
        .get(actor)
        .is_none_or(|slot| match slot.occupant {
            Occupant::Vacant => false,
            _ if slot.occupant.is_post() => practice
                .zone
                .as_ref()
                .is_some_and(|zone| !zone.wooden(actor)),
            _ => true,
        })
}

/// Whether nothing of `id`, its parts included, is still on its way. What
/// failed is not, nor what was never asked for.
fn is_in<A: Asset>(server: &AssetServer, id: AssetId<A>) -> bool {
    use bevy::asset::{LoadState, RecursiveDependencyLoadState};
    match server.get_load_state(id) {
        None | Some(LoadState::Failed(_)) => true,
        Some(LoadState::NotLoaded | LoadState::Loading) => false,
        Some(LoadState::Loaded) => !matches!(
            server.get_recursive_dependency_load_state(id),
            Some(RecursiveDependencyLoadState::Loading)
        ),
    }
}

/// How many of the fighters drawn in a kit wear theirs as they should, and
/// how many there are: a match's loading screen waits for them (ADR 0222).
/// One whose file failed keeps the plain figure and counts.
pub(crate) fn dressed<'a>(
    desired: &Desired,
    practice: &crate::Practice,
    kits: Option<&KitCache>,
    instances: impl Iterator<Item = &'a KitInstance>,
) -> (usize, usize) {
    let wearing: std::collections::HashSet<usize> = instances
        .filter(|kit| {
            kit.applied.is_some()
                && desired
                    .spec_for(kit.actor)
                    .is_some_and(|spec| spec.kit.path == kit.path)
        })
        .map(|kit| kit.actor)
        .collect();
    let failed = |spec: &Spec| {
        kits.and_then(|kits| kits.get(&spec.kit.path))
            .is_some_and(|kit| kit.failed_logged)
    };
    let count = practice.arena.fighters().len().min(MAX_FIGHTERS);
    (0..count)
        .filter(|&actor| wears_a_kit(desired, practice, actor))
        .filter_map(|actor| Some((actor, desired.spec_for(actor)?)))
        .fold((0, 0), |(done, all), (actor, spec)| {
            let is_done = wearing.contains(&actor) || failed(spec);
            (done + usize::from(is_done), all + 1)
        })
}

/// The local player's body carrier (used by lightning hand tagging).
#[derive(Component)]
pub struct PlayerBody;

/// Body carrier for any fighter (`0..MAX_FIGHTERS`), under which kit scenes spawn.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct FighterBody(pub usize);

pub(crate) fn read(
    mut desired: ResMut<Desired>,
    mut preview: ResMut<Preview>,
    time: Res<Time>,
    net: Option<Res<crate::network::receive::Net>>,
    practice: Option<Res<crate::Practice>>,
    package: Option<Res<crate::map_package::Package>>,
) {
    let next = crate::platform::read_preview();
    let shown = preview.shown_zoom;
    *preview = Preview {
        shown_zoom: shown + (next.zoom - shown) * (1.0 - (-8.0 * time.delta_secs()).exp()),
        ..next
    };
    // Until the server has said who is there and how they look, practice's
    // fighters still are.
    let connected = net
        .as_ref()
        .and_then(|net| net.session.as_ref())
        .is_some_and(crate::network::Session::peopled);
    let proving = practice.is_some_and(|practice| practice.zone.is_some());
    let arena = package.is_none_or(|package| package.wanted()) && !preview.open;
    let alone = !(connected || proving || arena);
    if desired.alone != alone {
        desired.alone = alone;
    }
    let Some((revision, json)) = crate::platform::read_appearance() else {
        return;
    };
    if desired.revision == Some(revision) {
        return;
    }
    desired.revision = Some(revision);
    match parse_roster(&json) {
        Some(roster) => desired.set_roster(roster),
        None => warn!("Ignoring malformed character appearance"),
    }
}

/// Dresses each mirror (Umbral Double's shade, ADR 0111) in its owner's
/// look: the same kit, parts, colours and face, in a body of its own. Its
/// weapons follow from its class, which is its owner's. A gone shade keeps
/// the body for the next one in its place; when another kind of unit, with
/// no look of its own, takes that place, the kit goes and the placeholder
/// body is back.
pub fn lend(
    mut commands: Commands,
    mut desired: ResMut<Desired>,
    practice: Res<crate::Practice>,
    instances: Query<(Entity, &KitInstance)>,
    mut fallbacks: Query<(&FallbackActor, &mut Visibility)>,
    mut carriers: Query<&mut crate::animation::Animator>,
) {
    for (actor, fighter) in practice
        .arena
        .fighters()
        .iter()
        .enumerate()
        .take(MAX_FIGHTERS)
    {
        let owner = crate::shade::caster_of(fighter);
        // Read first: most frames change nothing.
        if desired.lent[actor] == owner || !desired.lend(actor, owner) {
            continue;
        }
        // Another owner's shade in this place, of another kit: the last
        // one's body is not seen while this one's spawns (`reveal` shows
        // whichever is then worn).
        if let Some(spec) = desired.spec_for(actor) {
            for (kit, instance) in &instances {
                if instance.actor == actor && instance.path != spec.kit.path {
                    commands.entity(kit).insert(Visibility::Hidden);
                }
            }
        }
        // Its owner's kit is there to be spawned again: the placeholder is
        // not seen in the frames until it has.
        let dressed = owner.is_some_and(|owner| {
            let worn = |kit: &KitInstance| kit.actor == owner && kit.applied.is_some();
            instances.iter().any(|(_, kit)| worn(kit))
        });
        let undressed = owner.is_none() && desired.spec_for(actor).is_none();
        if !dressed && !undressed {
            continue;
        }
        for (fallback, mut visibility) in &mut fallbacks {
            if fallback.0 == actor {
                *visibility = if dressed {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
            }
        }
        if dressed {
            continue;
        }
        for (kit, instance) in &instances {
            if instance.actor == actor {
                commands.entity(kit).despawn();
            }
        }
        for mut carrier in &mut carriers {
            if carrier.actor == actor {
                carrier.authored = false;
            }
        }
    }
}

/// Ensures every active fighter has a kit instance matching its desired kit,
/// sharing cached GLBs and animation graphs across fighters via [`KitCache`].
/// Previous kits stay visible until the replacement is ready and styled.
#[allow(clippy::too_many_arguments)]
pub fn switch_kit(
    mut commands: Commands,
    desired: Res<Desired>,
    practice: Res<crate::Practice>,
    server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut model: ResMut<CharacterModel>,
    mut kit_cache: ResMut<KitCache>,
    bodies: Query<(Entity, &FighterBody)>,
    mut instances: Query<(Entity, &mut KitInstance)>,
    mut fallbacks: Query<(&FallbackActor, &mut Visibility)>,
    mut carriers: Query<&mut crate::animation::Animator>,
) {
    // Only kit-built clients spawn kits; legacy single models stay as they are.
    if !model.kit {
        return;
    }
    let active_count = practice.arena.fighters().len().min(MAX_FIGHTERS);
    for (body_entity, body) in &bodies {
        let actor = body.0;
        if actor >= active_count || !wears_a_kit(&desired, &practice, actor) {
            continue;
        }
        let Some(spec) = desired.spec_for(actor) else {
            continue;
        };
        let holder = practice.arena.slots().get(actor).map(|slot| slot.id);
        let mut already_spawned = false;
        for (kit, mut instance) in &mut instances {
            if instance.actor != actor {
                continue;
            }
            // Someone else stands here now. They are not shown in the last
            // one's body, but as the plain figure until theirs is in
            // (`apply`, this same frame if it already is). The player is
            // always actor 0, and keeps the old body until the new one is in.
            if actor != 0 && instance.holder != holder {
                instance.holder = holder;
                instance.applied = None;
                commands.entity(kit).insert(Visibility::Hidden);
                // A mirror wears its owner's, which is there (`lend`).
                let plain = desired.lent[actor].is_none();
                for (fallback, mut visibility) in &mut fallbacks {
                    if fallback.0 == actor && plain {
                        *visibility = Visibility::Inherited;
                    }
                }
                if instance.path != spec.kit.path {
                    commands.entity(kit).despawn();
                    for mut carrier in &mut carriers {
                        if carrier.actor == actor {
                            carrier.authored = false;
                        }
                    }
                    continue;
                }
            }
            already_spawned |= instance.path == spec.kit.path;
        }
        if already_spawned {
            continue;
        }
        let profile = kit_profile(&spec.kit);
        let cached = kit_cache.get_or_load(profile, &server, &mut graphs);
        if actor == 0 && model.profile.map(|p| p.path) != Some(profile.path) {
            model.set_kit_loading(cached);
        }
        // Not before the kit's file has loaded (`character::resolve_assets`);
        // this runs again next frame.
        let Some(scene) = cached.scene.clone() else {
            continue;
        };
        commands.entity(body_entity).with_children(|parent| {
            parent
                .spawn((
                    WorldAssetRoot(scene),
                    profile.transform(),
                    Visibility::Hidden,
                    KitInstance {
                        holder,
                        ..KitInstance::new_for(actor, profile.path)
                    },
                ))
                .observe(crate::character::on_ready);
        });
    }
}

/// Applies part visibility, deduplicated per-fighter material overrides, and
/// morphs to ready kit instances whose shown generation is stale.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn apply(
    mut commands: Commands,
    desired: Res<Desired>,
    server: Res<AssetServer>,
    mut model: Option<ResMut<CharacterModel>>,
    kit_cache: Option<Res<KitCache>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut instances: Query<(Entity, &mut KitInstance)>,
    children: Query<&Children>,
    mut named: Query<
        (&Name, &mut Visibility),
        (Without<CharacterFallback>, Without<FallbackActor>),
    >,
    mut surfaces: Query<(&GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>)>,
    mut morphs: Query<(&Name, &mut MorphWeights)>,
    mut fallback_actors: Query<(&FallbackActor, &mut Visibility), Without<CharacterFallback>>,
    mut player_fallback: Query<&mut Visibility, With<CharacterFallback>>,
    mut shared: Local<SharedLooks>,
) {
    let mut restyled = false;
    for (root, mut instance) in &mut instances {
        if !instance.ready {
            continue;
        }
        let actor = instance.actor;
        let Some(spec) = desired.spec_for(actor) else {
            continue;
        };
        let generation = desired.generation_for(actor);
        if instance.applied == Some(generation) {
            continue;
        }
        // Only style the instance matching the currently desired kit path; an
        // outgoing kit keeps its look until the replacement is ready.
        if instance.path != spec.kit.path {
            continue;
        }
        // A body whose pictures are still on their way is not drawn at all:
        // whoever shows until now stays, the plain figure or the last look.
        // Asked for once a look: asking again for one that failed would start
        // it over, for ever.
        if (instance.awaited.as_ref()).is_none_or(|(of, _)| *of != generation) {
            let pictures = (spec.materials.iter())
                .filter_map(|change| Some(server.load(change.texture.clone()?)))
                .collect();
            instance.awaited = Some((generation, pictures));
        }
        let kit = kit_cache
            .as_deref()
            .and_then(|kits| kits.get(&spec.kit.path));
        let pictures = instance.awaited.iter().flat_map(|(_, pictures)| pictures);
        if !kit.is_none_or(|kit| is_in(&server, kit.asset.id()))
            || !{ pictures }.all(|image| is_in(&server, image.id()))
        {
            continue;
        }
        instance.applied = Some(generation);
        restyled = true;
        // Restore CharacterModel if actor 0 reverted back to an already-ready kit
        // while a replacement kit was still loading (or had failed).
        if actor == 0
            && let (Some(model), Some(cache)) = (model.as_deref_mut(), kit_cache.as_deref())
            && (model.profile.map(|p| p.path) != Some(instance.path.as_str())
                || model.status() != "ready")
            && let Some(cached) = cache.get(&instance.path)
        {
            model.set_kit_ready(cached, instance.meshes.max(1));
        }
        reveal(
            &mut commands,
            root,
            actor,
            &mut fallback_actors,
            &mut player_fallback,
        );
        let mut updated_slots: HashMap<String, Handle<StandardMaterial>> = HashMap::new();
        for entity in children.iter_descendants(root) {
            if let Ok((name, mut visibility)) = named.get_mut(entity)
                && let Some(shown) = spec.visible(name.as_str())
            {
                *visibility = if shown {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            if let Ok((name, mut weights)) = morphs.get_mut(entity) {
                if let Some((node, weight)) = &spec.morph
                    && name.as_str() == node
                    && let Some(first) = weights.weights_mut().first_mut()
                {
                    *first = *weight;
                }
                if let Some((_, values)) =
                    spec.morphs.iter().find(|(node, _)| node == name.as_str())
                {
                    for (target, value) in weights.weights_mut().iter_mut().zip(values) {
                        *target = *value;
                    }
                }
                // Only its own target: the presets and the ear fold above
                // and the face's expression (`face::express`) hold the
                // others. A node without it stays as it is.
                for shape in spec.shapes.iter().filter(|s| s.node == name.as_str()) {
                    if let Some(target) = weights.weights_mut().get_mut(shape.target) {
                        *target = shape.weight;
                    }
                }
            }
            let Ok((material_name, mut handle)) = surfaces.get_mut(entity) else {
                continue;
            };
            let Some(change) = spec.materials.iter().find(|m| m.name == material_name.0) else {
                continue;
            };
            if let Some(shared_slot_handle) = updated_slots.get(&material_name.0) {
                handle.0 = shared_slot_handle.clone();
                continue;
            }
            // One overridden material per look, shared by every fighter
            // wearing it. The source glTF material is kept beside it, so
            // re-applying never depends on child iteration order or mutates
            // the shared glTF asset.
            let (source, base) = match instance.slot_materials.get(&material_name.0) {
                Some((source, base, _)) => (*source, base.clone()),
                None => {
                    let Some(original) = materials.get(&handle.0).cloned() else {
                        continue;
                    };
                    (handle.0.id(), original)
                }
            };
            let key = (
                source,
                change.tint.map(f32::to_bits),
                change.texture.clone(),
            );
            let slot_handle = shared
                .0
                .entry(key)
                .or_insert_with(|| materials.add(overridden(base.clone(), change, &server)))
                .clone();
            instance
                .slot_materials
                .insert(material_name.0.clone(), (source, base, slot_handle.clone()));
            handle.0 = slot_handle.clone();
            updated_slots.insert(material_name.0.clone(), slot_handle);
        }
        // Its materials hold them now.
        instance.awaited = None;
    }
    // Drop the looks no fighter wears any longer.
    if restyled {
        let worn: std::collections::HashSet<AssetId<StandardMaterial>> = instances
            .iter()
            .flat_map(|(_, instance)| instance.slot_materials.values())
            .map(|(_, _, handle)| handle.id())
            .collect();
        shared.0.retain(|_, handle| worn.contains(&handle.id()));
    }
}

/// Shows a freshly applied kit for `actor` and retires whatever stood in for
/// that same actor: its previous kit, or its procedural fallback at startup.
fn reveal(
    commands: &mut Commands,
    root: Entity,
    actor: usize,
    fallback_actors: &mut Query<(&FallbackActor, &mut Visibility), Without<CharacterFallback>>,
    player_fallback: &mut Query<&mut Visibility, With<CharacterFallback>>,
) {
    commands.entity(root).insert(Visibility::Inherited);
    commands.queue(move |world: &mut World| {
        let others: Vec<Entity> = world
            .query::<(Entity, &KitInstance)>()
            .iter(world)
            .filter(|(entity, inst)| *entity != root && inst.actor == actor)
            .map(|(entity, _)| entity)
            .collect();
        for entity in others {
            world.despawn(entity);
        }
    });
    for (fallback_actor, mut visibility) in fallback_actors.iter_mut() {
        if fallback_actor.0 == actor {
            *visibility = Visibility::Hidden;
        }
    }
    if actor == 0 {
        for mut visibility in player_fallback.iter_mut() {
            *visibility = Visibility::Hidden;
        }
    }
}

fn overridden(
    mut material: StandardMaterial,
    change: &MaterialOverride,
    server: &AssetServer,
) -> StandardMaterial {
    let [r, g, b] = change.tint;
    let base = material.base_color.to_srgba();
    material.base_color = Color::srgba(base.red * r, base.green * g, base.blue * b, base.alpha);
    if let Some(path) = &change.texture {
        let texture = server.load(path.clone());
        // A glowing iris (the undead's eyes) glows in its chosen colour too.
        if material.emissive_texture.is_some() {
            material.emissive_texture = Some(texture.clone());
        }
        material.base_color_texture = Some(texture);
    }
    material
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Desired {
        /// Only `actor` has a look.
        pub(crate) fn wearing(actor: usize) -> Self {
            let mut desired = Self::default();
            let mut roster = vec![None; actor];
            roster.push(Some(Spec::parse(SPEC).unwrap()));
            desired.set_roster(roster);
            desired
        }
    }

    const SPEC: &str = r#"{"kit":{"id":"human-male","path":"characters/kits/human-male.glb","sole":-0.0095,"top":1.8,"ancestry":"human","body":"male"},
        "parts":[["Hair_Long",true],["Body_Torso",false]],
        "materials":[{"name":"Skin","tint":[0.8,0.6,0.5],"texture":null},
                     {"name":"Eyes","tint":[1,1,1],"texture":"characters/kits/textures/eye-blue.png"}],
        "morph":null}"#;

    const SPEC_FEMALE: &str = r#"{"kit":{"id":"human-female","path":"characters/kits/human-female.glb","sole":-0.004,"top":1.77,"ancestry":"human","body":"female"},
        "parts":[["Hair_Buns",true],["Body_Torso",false]],
        "materials":[{"name":"Skin","tint":[0.4,0.3,0.2],"texture":null}],
        "morph":null}"#;

    #[test]
    fn a_spec_names_the_glow_each_class_wears_in_each_hand_and_a_bad_one_is_none() {
        let parse = |glows: &str| {
            let json = SPEC.replacen(
                "\"morph\":null",
                &format!("\"morph\":null,\"glows\":{glows}"),
                1,
            );
            Spec::parse(&json).unwrap()
        };
        let blade = Class::from_id("nightblade").unwrap();
        let sword = Class::from_id("gladiator").unwrap();
        assert!(Spec::parse(SPEC).unwrap().glows.is_empty());
        let spec = parse(
            r#"{"nightblade.main":"glow-crimson-oath","nightblade.off":"glow-rime-whisper",
                "gladiator.main":"glow-hollow-star"}"#,
        );
        assert_eq!(spec.glow(blade, false), Some("glow-crimson-oath"));
        assert_eq!(spec.glow(blade, true), Some("glow-rime-whisper"));
        assert_eq!(spec.glow(sword, false), Some("glow-hollow-star"));
        assert_eq!(spec.glow(sword, true), None);
        // A bad weapon or id is left out; the look still stands.
        let spec = parse(
            r#"{"nightblade.both":"glow-crimson-oath","nobody.main":"glow-crimson-oath",
                "nightblade.main":"Glow Crimson","nightblade.off":7,"gladiator.off":"glow-ember-temper"}"#,
        );
        assert_eq!(
            spec.glows,
            vec![(sword, true, "glow-ember-temper".to_owned())]
        );
        assert!(parse("[]").glows.is_empty());
    }

    #[test]
    fn a_spec_names_the_armor_slots_it_hides_and_a_weapon_is_none() {
        let hidden = |json: &str| Spec::parse(json).unwrap().hidden_gear;
        assert_eq!(hidden(SPEC), Slots::default());
        let json = SPEC.replacen(
            "\"morph\":null",
            "\"morph\":null,\"hidden_gear\":[\"head\",\"waist\",\"weapon\",3]",
            1,
        );
        assert_eq!(hidden(&json), Slots::from_iter([Slot::Head, Slot::Waist]));
    }

    #[test]
    fn spec_parses_parts_materials_and_kit() {
        let spec = Spec::parse(SPEC).unwrap();
        assert_eq!(spec.kit.path, "characters/kits/human-male.glb");
        assert_eq!(spec.visible("Hair_Long"), Some(true));
        assert_eq!(spec.visible("Body_Torso"), Some(false));
        assert_eq!(spec.visible("Hair_Buns"), None);
        assert_eq!(
            spec.materials[1].texture.as_deref(),
            Some("characters/kits/textures/eye-blue.png")
        );
        assert_eq!(spec.morph, None);
    }

    #[test]
    fn roster_json_parses_multi_fighter_and_single_legacy_specs() {
        let roster_json = format!(r#"{{"specs":[{SPEC},{SPEC_FEMALE},null]}}"#);
        let roster = parse_roster(&roster_json).unwrap();
        assert_eq!(roster[0].as_ref().unwrap().kit.id, "human-male");
        assert_eq!(roster[1].as_ref().unwrap().kit.id, "human-female");
        assert!(roster[2].is_none());
        // Legacy single-spec JSON still populates actor 0.
        let single = parse_roster(SPEC).unwrap();
        assert_eq!(single[0].as_ref().unwrap().kit.id, "human-male");
        assert!(single[1].is_none());
        // Empty or over-max roster arrays are rejected.
        assert!(parse_roster(r#"{"specs":[]}"#).is_none());
        // A hub world's roster fits; one more does not.
        let specs = |count: usize| {
            let list: Vec<&str> = std::iter::repeat_n(SPEC, count).collect();
            format!(r#"{{"specs":[{}]}}"#, list.join(","))
        };
        assert!(parse_roster(&specs(crate::MAX_ACTORS)).is_some());
        assert!(parse_roster(&specs(crate::MAX_ACTORS + 1)).is_none());
    }

    #[test]
    fn malformed_or_escaping_specs_are_rejected_whole() {
        for bad in [
            SPEC.replace("characters/kits/human-male.glb", "../secret.glb"),
            SPEC.replace("characters/kits/human-male.glb", "https://x/y.glb"),
            SPEC.replace("eye-blue.png", "../../eye.png"),
            SPEC.replace("eye-blue.png", "eye-blue.gif"),
            SPEC.replace("[0.8,0.6,0.5]", "[0.8,0.6]"),
            SPEC.replace("\"top\":1.8", "\"top\":0"),
            SPEC.replace("\"human\"", "7"),
            SPEC.replace(",\"body\":\"male\"", ""),
            SPEC.replace("true]", "\"yes\"]"),
            "not json".into(),
        ] {
            assert_eq!(Spec::parse(&bad), None, "{bad}");
        }
        // The undead complexions are JPEG (ADR 0142): a roster with one must not be refused whole,
        // which left every fighter on the procedural fallback.
        let complexion = SPEC.replace("eye-blue.png", "meshy-undead-male-skin-frost.jpg");
        assert_eq!(
            Spec::parse(&complexion).unwrap().materials[1]
                .texture
                .as_deref(),
            Some("characters/kits/textures/meshy-undead-male-skin-frost.jpg")
        );
        let morph = SPEC.replace(
            "\"morph\":null",
            "\"morph\":{\"node\":\"Body_Full\",\"weight\":4}",
        );
        assert_eq!(
            Spec::parse(&morph).unwrap().morph,
            Some(("Body_Full".into(), 1.0))
        );
        // Face presets: weights per node, bounded; a malformed list rejects the spec.
        assert!(Spec::parse(SPEC).unwrap().morphs.is_empty());
        let faces = |morphs: &str| {
            Spec::parse(&SPEC.replace(
                "\"morph\":null",
                &format!("\"morph\":null,\"morphs\":{morphs}"),
            ))
        };
        assert_eq!(
            faces(r#"[{"node":"Body_Head","weights":[0,1,7]},{"node":"Brows_Bold","weights":[]}]"#)
                .unwrap()
                .morphs,
            vec![
                ("Body_Head".to_owned(), vec![0.0, 1.0, 1.0]),
                ("Brows_Bold".to_owned(), vec![])
            ]
        );
        for bad in [
            r#"[{"node":"Body_Head"}]"#,
            r#"[{"node":7,"weights":[0]}]"#,
            r#"[{"node":"Body_Head","weights":["1"]}]"#,
            r#"{"node":"Body_Head","weights":[0]}"#,
        ] {
            assert_eq!(faces(bad), None, "{bad}");
        }
        let many = format!(
            "[{}]",
            vec![r#"{"node":"N","weights":[0]}"#; MAX_MORPH_NODES + 1].join(",")
        );
        assert_eq!(faces(&many), None);
        let wide = format!(
            r#"[{{"node":"N","weights":[{}]}}]"#,
            vec!["0"; MAX_MORPH_TARGETS + 1].join(",")
        );
        assert_eq!(faces(&wide), None);
    }

    #[test]
    fn kit_profiles_are_shared_and_drawn_at_their_race_and_sex_height() {
        let spec = Spec::parse(SPEC).unwrap();
        let a = kit_profile(&spec.kit);
        assert!(std::ptr::eq(a, kit_profile(&spec.kit)));
        let transform = a.transform();
        let crown = |kit: &KitRef, transform: Transform| {
            transform.transform_point(Vec3::Y * kit.top).y
                - transform.transform_point(Vec3::Y * kit.sole).y
        };
        // A man 6 ft, a woman 5 ft 8 in, whatever their kits' own heights.
        assert!((crown(&spec.kit, transform) - 1.83).abs() < 1e-4);
        let female = Spec::parse(SPEC_FEMALE).unwrap();
        let her = kit_profile(&female.kit).transform();
        assert!((crown(&female.kit, her) - 1.73).abs() < 1e-4);
        // Bare soles sit on the floor, like every other profile.
        assert!((transform.transform_point(Vec3::Y * spec.kit.sole).y - 0.01).abs() < 1e-4);
        assert_eq!(a.timing, QUATERNIUS_FEMALE.timing);
        // A race without its own heights is drawn as tall as a human.
        let elf = KitRef {
            id: "elf-female".into(),
            ancestry: "elf".into(),
            ..female.kit.clone()
        };
        assert!((crown(&elf, kit_profile(&elf).transform()) - 1.73).abs() < 1e-4);
    }

    /// Every shipped kit, measured as built (its kit.json's sole and top),
    /// is drawn exactly its `[body.heights]` entry tall, within 1 cm.
    #[test]
    fn every_shipped_kit_is_drawn_its_table_height() {
        let registry = crate::spell_vfx::registry::Registry::embedded();
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/characters/kits");
        let mut kits = 0;
        for entry in std::fs::read_dir(folder).unwrap() {
            let manifest = entry.unwrap().path().join("kit.json");
            let Ok(text) = std::fs::read_to_string(&manifest) else {
                continue;
            };
            let value: serde_json::Value = serde_json::from_str(&text).unwrap();
            let spec = serde_json::json!({ "kit": value, "parts": [], "materials": [] });
            let kit = Spec::from_value(&spec).unwrap().kit;
            let transform = kit_profile(&kit).transform();
            let drawn = transform.transform_point(Vec3::Y * kit.top).y
                - transform.transform_point(Vec3::Y * kit.sole).y;
            let wanted = registry.height(&kit.ancestry, &kit.body);
            assert!(
                (drawn - wanted).abs() < 0.01,
                "{}: {drawn} m, not {wanted}",
                kit.id
            );
            let feet_and_inches = if kit.body == "female" { 1.73 } else { 1.83 };
            assert!(
                (drawn - feet_and_inches).abs() < 0.01,
                "{}: {drawn} m",
                kit.id
            );
            kits += 1;
        }
        assert!(kits >= 4, "{kits} kits");
    }

    #[test]
    fn preview_values_are_bounded_and_framing_zooms_toward_the_face() {
        let closed = Preview::from_values(None, Some(f64::NAN), None, None);
        assert!(!closed.open && closed.yaw == 0.0);
        assert_eq!(closed.pitch, Preview::LEVEL_PITCH);
        let mut open = Preview::from_values(Some(1.0), Some(0.5), Some(7.0), Some(9.0));
        assert!(open.open && open.zoom == 1.0);
        assert_eq!(open.pitch, crate::camera::PITCH_LIMIT);
        let below = Preview::from_values(Some(1.0), None, None, Some(-9.0));
        assert_eq!(below.pitch, -crate::camera::PITCH_LIMIT);
        let body = open.framing(1.0);
        open.shown_zoom = 1.0;
        let face = open.framing(1.0);
        assert!(face.0 > body.0 && face.1 < body.1);
        // A shorter body's face is framed lower, by its height.
        let short = open.framing(0.9);
        assert!((short.0 - face.0 * 0.9).abs() < 1e-5 && short.1 == face.1);
    }

    #[test]
    fn a_spec_names_the_muscle_target_of_each_node_and_a_bad_one_is_refused() {
        let with = |shapes: &str| {
            Spec::parse(&SPEC.replace(
                "\"morph\":null",
                &format!("\"morph\":null,\"shapes\":{shapes}"),
            ))
        };
        assert!(Spec::parse(SPEC).unwrap().shapes.is_empty());
        assert!(with("null").unwrap().shapes.is_empty());
        let shape = |node: &str, target, weight| Shape {
            node: node.into(),
            target,
            weight,
        };
        assert_eq!(
            with(
                r#"[{"node":"Body_Chest","target":0,"weight":0.35},
                    {"node":"Body_Head","target":9,"weight":7}]"#
            )
            .unwrap()
            .shapes,
            vec![shape("Body_Chest", 0, 0.35), shape("Body_Head", 9, 1.0)]
        );
        for bad in [
            r#"{"node":"N","target":0,"weight":0}"#,
            r#"[{"target":0,"weight":0}]"#,
            r#"[{"node":"N","target":-1,"weight":0}]"#,
            r#"[{"node":"N","target":0.5,"weight":0}]"#,
            r#"[{"node":"N","target":256,"weight":0}]"#,
            r#"[{"node":"N","target":0,"weight":"1"}]"#,
        ] {
            assert_eq!(with(bad), None, "{bad}");
        }
        let many = vec![r#"{"node":"N","target":0,"weight":0}"#; MAX_SHAPES + 1].join(",");
        assert_eq!(with(&format!("[{many}]")), None);
    }

    /// The muscle on a body like the kit's: a head whose targets are the
    /// presets (3), the ear fold, the expression (5) and the muscle, a chest
    /// drawn as two primitives, and parts without the target.
    #[test]
    fn muscle_moves_its_own_target_beside_the_face_and_the_expression() {
        use bevy::mesh::morph::MeshMorphWeights;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .add_systems(
                Update,
                (apply, crate::face::find, crate::face::express).chain(),
            );
        let spec = |muscle: f32, preset: [u8; 4]| {
            let shapes: Vec<_> = [
                ("Body_Head", 9),
                ("Body_Chest", 0),
                ("Body_Feet", 4),
                ("Gone", 0),
            ]
            .map(|(node, target)| serde_json::json!({"node": node, "target": target, "weight": muscle}))
            .into();
            let mut value: serde_json::Value = serde_json::from_str(SPEC).unwrap();
            value["shapes"] = shapes.into();
            value["morphs"] = serde_json::json!([{"node": "Body_Head", "weights": preset}]);
            Spec::from_value(&value)
        };
        let mut desired = Desired::default();
        desired.set_roster([spec(0.0, [0, 1, 0, 0]), spec(0.8, [1, 0, 0, 1])]);
        app.insert_resource(desired);
        let body = |app: &mut App, actor| {
            let mut kit = KitInstance::new_for(actor, "characters/kits/human-male.glb");
            kit.ready = true;
            let world = app.world_mut();
            let root = world.spawn((kit, Visibility::Hidden)).id();
            let mut part = |name: &'static str, targets: usize| {
                let mut part = world.spawn((Name::new(name), Transform::default(), ChildOf(root)));
                if targets > 0 {
                    part.insert(MorphWeights::new(vec![0.0; targets], None).unwrap());
                }
                part.id()
            };
            let head = part("Body_Head", 10);
            let chest = part("Body_Chest", 1);
            // One target, not the fifth its entry names; and no targets.
            let feet = part("Body_Feet", 1);
            part("Body_Hands", 0);
            let eyes = part("face_eyes", 0);
            part("face_mouth", 0);
            part("face_brow", 0);
            for _ in 0..2 {
                world.spawn((MeshMorphWeights::Reference(chest), ChildOf(chest)));
            }
            (head, chest, feet, eyes)
        };
        let (own, other) = (body(&mut app, 0), body(&mut app, 1));
        dress(&mut app);
        app.update();
        let weights = |app: &App, e| {
            let weights = app.world().get::<MorphWeights>(e).unwrap();
            weights.weights().to_vec()
        };
        // At 0 every target is as it was: the body as built.
        assert_eq!(
            weights(&app, own.0),
            [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        );
        assert_eq!(weights(&app, own.1), [0.0]);
        // Another player's body wears its own, with its preset and ears.
        assert_eq!(
            weights(&app, other.0),
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.8]
        );
        assert_eq!(weights(&app, other.1), [0.8]);
        assert_eq!(weights(&app, other.2), [0.0], "no such target");

        // The slider is dragged while the eyes shut: neither undoes the other.
        app.world_mut()
            .get_mut::<Transform>(own.3)
            .unwrap()
            .translation = Vec3::Z;
        app.update();
        for muscle in [0.25, 1.0, 0.5] {
            let look = [spec(muscle, [0, 1, 0, 0]), spec(0.8, [1, 0, 0, 1])];
            app.world_mut().resource_mut::<Desired>().set_roster(look);
            dress(&mut app);
            app.update();
            assert_eq!(
                weights(&app, own.0),
                [0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, muscle]
            );
            assert_eq!(weights(&app, own.1), [muscle]);
        }
        assert_eq!(
            weights(&app, other.1),
            [0.8],
            "the other body is left alone"
        );
        // Back to 0 is the body as built again.
        let look = [spec(0.0, [0, 1, 0, 0])];
        app.world_mut().resource_mut::<Desired>().set_roster(look);
        dress(&mut app);
        app.update();
        assert_eq!(weights(&app, own.1), [0.0]);
        assert_eq!(weights(&app, own.0)[9], 0.0);
    }

    /// Loads the kit at `file` in `folder` as the client does, sets its
    /// muscle and gives each named node's weights, with how many of its
    /// primitives are drawn with them.
    fn worn(folder: &std::path::Path, file: &str, shapes: Vec<Shape>) -> Vec<(Vec<f32>, usize)> {
        use bevy::{mesh::morph::MeshMorphWeights, world_serialization::WorldInstanceReady};
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: folder.to_string_lossy().into_owned(),
                ..default()
            },
            bevy::world_serialization::WorldSerializationPlugin,
            TransformPlugin,
            bevy::mesh::MeshPlugin,
            AnimationPlugin,
            bevy::gltf::GltfPlugin::default(),
        ))
        .init_asset::<Image>()
        .init_asset::<StandardMaterial>()
        .register_type::<Visibility>()
        .init_resource::<Desired>()
        .add_systems(Update, apply);
        app.finish();
        app.cleanup();
        let server = app.world().resource::<AssetServer>().clone();
        let handle: Handle<Gltf> = server.load(file.to_owned());
        let settle = |app: &mut App, done: &dyn Fn(&mut App) -> bool| {
            for _ in 0..200_000 {
                app.update();
                if done(app) {
                    return;
                }
            }
            panic!("the kit did not load");
        };
        settle(&mut app, &|app| match server.get_load_state(handle.id()) {
            Some(bevy::asset::LoadState::Failed(error)) => panic!("{error}"),
            state => {
                matches!(state, Some(bevy::asset::LoadState::Loaded))
                    && app.world().resource::<Assets<Gltf>>().contains(&handle)
            }
        });
        let gltf = app.world().resource::<Assets<Gltf>>().get(&handle).unwrap();
        let scene = gltf.scenes[0].clone();
        let mut spec = Spec::parse(SPEC).unwrap();
        spec.shapes = shapes.clone();
        // Nothing here loads a picture.
        spec.materials.clear();
        let mut desired = Desired::default();
        desired.set_roster([Some(spec)]);
        let kit = KitInstance::new_for(0, "characters/kits/human-male.glb");
        app.insert_resource(desired);
        app.world_mut()
            .spawn((WorldAssetRoot(scene), Visibility::Hidden, kit))
            .observe(
                |ready: On<WorldInstanceReady>, mut kits: Query<&mut KitInstance>| {
                    kits.get_mut(ready.entity).unwrap().ready = true;
                },
            );
        settle(&mut app, &|app| {
            let mut kits = app.world_mut().query::<&KitInstance>();
            kits.single(app.world()).unwrap().applied.is_some()
        });
        let world = app.world_mut();
        let mut nodes = world.query::<(Entity, &Name, &MorphWeights)>();
        let mut primitives = world.query::<&MeshMorphWeights>();
        shapes
            .iter()
            .map(|shape| {
                let found = nodes.iter(world).find(|(_, n, _)| n.as_str() == shape.node);
                let (node, _, weights) = found.expect(&shape.node);
                let drawn = primitives
                    .iter(world)
                    .filter(|by| matches!(by, MeshMorphWeights::Reference(at) if *at == node));
                (weights.weights().to_vec(), drawn.count())
            })
            .collect()
    }

    #[test]
    fn a_loaded_kit_wears_its_muscle_on_every_primitive_of_a_node() {
        // One triangle at the origin, its targets still: only weights matter.
        let zeros = "A".repeat(48);
        let part = r#"{"attributes":{"POSITION":0},"targets":[{"POSITION":0},{"POSITION":0}]}"#;
        let kit = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0,1]}}],
            "nodes":[{{"name":"Body_Chest","mesh":0}},{{"name":"Body_Head","mesh":0}}],
            "meshes":[{{"primitives":[{part},{part}],
                "extras":{{"targetNames":["Broad","Muscle"]}}}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3",
                "min":[0,0,0],"max":[0,0,0]}}],
            "bufferViews":[{{"buffer":0,"byteLength":36}}],
            "buffers":[{{"byteLength":36,
                "uri":"data:application/octet-stream;base64,{zeros}"}}]}}"#
        );
        let folder = std::env::temp_dir().join(format!("arena-muscle-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("kit.gltf"), kit).unwrap();
        let shape = |node: &str, weight| Shape {
            node: node.into(),
            target: 1,
            weight,
        };
        let shapes = vec![shape("Body_Chest", 0.5), shape("Body_Head", 1.0)];
        let worn = worn(&folder, "kit.gltf", shapes);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(worn, [(vec![0.0, 0.5], 2), (vec![0.0, 1.0], 2)]);
    }

    /// A shipped kit whose kit.json offers the muscle has its target, by
    /// that name, at that place in every primitive of every node it names.
    #[test]
    fn a_shipped_kits_muscle_entry_names_its_muscle_targets() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/characters/kits");
        for entry in std::fs::read_dir(folder).unwrap() {
            let kit = entry.unwrap().path();
            let Ok(text) = std::fs::read_to_string(kit.join("kit.json")) else {
                continue;
            };
            let manifest: serde_json::Value = serde_json::from_str(&text).unwrap();
            let Some(build) = manifest.get("build") else {
                continue;
            };
            let id = manifest["id"].as_str().unwrap();
            let data = std::fs::read(kit.join(format!("{id}.glb"))).unwrap();
            let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
            let glb: serde_json::Value = serde_json::from_slice(&data[20..20 + size]).unwrap();
            let named = build["nodes"].as_object().unwrap();
            assert!(!named.is_empty() && named.len() <= MAX_SHAPES, "{id}");
            for (name, target) in named {
                let target = target.as_u64().unwrap() as usize;
                let nodes = glb["nodes"].as_array().unwrap();
                let node = nodes.iter().find(|n| n["name"] == *name).expect(name);
                let mesh = &glb["meshes"][node["mesh"].as_u64().unwrap() as usize];
                assert_eq!(mesh["extras"]["targetNames"][target], "Muscle", "{name}");
                for primitive in mesh["primitives"].as_array().unwrap() {
                    let targets = primitive["targets"].as_array().unwrap();
                    assert!(target < targets.len(), "{name}");
                }
            }
        }
    }

    #[test]
    fn overrides_tint_the_source_and_swap_only_named_textures() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let server = app.world().resource::<AssetServer>().clone();
        let source = StandardMaterial {
            base_color: Color::WHITE,
            ..default()
        };
        let spec = Spec::parse(SPEC).unwrap();
        let skin = overridden(source.clone(), &spec.materials[0], &server);
        let srgb = skin.base_color.to_srgba();
        assert!((srgb.red - 0.8).abs() < 1e-4 && (srgb.blue - 0.5).abs() < 1e-4);
        assert!(skin.base_color_texture.is_none());
        let eyes = overridden(source.clone(), &spec.materials[1], &server);
        assert!(eyes.base_color_texture.is_some());
        assert!(eyes.emissive_texture.is_none());
        // A glowing iris's glow takes the chosen texture with its colour.
        let glowing = StandardMaterial {
            emissive_texture: Some(Handle::default()),
            ..source
        };
        let eyes = overridden(glowing, &spec.materials[1], &server);
        assert_eq!(eyes.emissive_texture, eyes.base_color_texture);
    }

    #[test]
    fn apply_shows_chosen_parts_deduplicates_per_fighter_materials_and_isolates_actors() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .add_systems(Update, apply);
        let spec0 = Spec::parse(SPEC).unwrap();
        let spec1 = Spec::parse(SPEC_FEMALE).unwrap();
        let mut desired = Desired::default();
        desired.set_roster([Some(spec0), Some(spec1), None, None, None, None]);
        app.insert_resource(desired);
        let shared = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let fallback0 = app
            .world_mut()
            .spawn((
                CharacterFallback,
                FallbackActor(0),
                Name::new("Procedural humanoid"),
                Visibility::Inherited,
            ))
            .id();
        let fallback1 = app
            .world_mut()
            .spawn((
                FallbackActor(1),
                Name::new("Procedural humanoid"),
                Visibility::Inherited,
            ))
            .id();
        let previous0 = app
            .world_mut()
            .spawn(KitInstance {
                actor: 0,
                path: "characters/kits/human-female.glb".into(),
                ready: true,
                meshes: 1,
                applied: Some(0),
                ..KitInstance::new_for(0, "")
            })
            .id();
        let mut hair0 = Entity::PLACEHOLDER;
        let mut torso0 = Entity::PLACEHOLDER;
        let mut skin0_a = Entity::PLACEHOLDER;
        let mut skin0_b = Entity::PLACEHOLDER;
        let mut inst0 = KitInstance::new_for(0, "characters/kits/human-male.glb");
        inst0.ready = true;
        let root0 = app
            .world_mut()
            .spawn((inst0, Visibility::Hidden))
            .with_children(|root| {
                hair0 = root
                    .spawn((Name::new("Hair_Long"), Visibility::Hidden))
                    .id();
                torso0 = root
                    .spawn((Name::new("Body_Torso"), Visibility::Inherited))
                    .with_children(|node| {
                        skin0_a = node
                            .spawn((
                                GltfMaterialName("Skin".into()),
                                MeshMaterial3d(shared.clone()),
                            ))
                            .id();
                        skin0_b = node
                            .spawn((
                                GltfMaterialName("Skin".into()),
                                MeshMaterial3d(shared.clone()),
                            ))
                            .id();
                    })
                    .id();
            })
            .id();

        let mut skin1 = Entity::PLACEHOLDER;
        let mut inst1 = KitInstance::new_for(1, "characters/kits/human-female.glb");
        inst1.ready = true;
        let root1 = app
            .world_mut()
            .spawn((inst1, Visibility::Hidden))
            .with_children(|root| {
                skin1 = root
                    .spawn((
                        GltfMaterialName("Skin".into()),
                        MeshMaterial3d(shared.clone()),
                    ))
                    .id();
            })
            .id();

        dress(&mut app);
        let world = app.world();
        assert_eq!(world.get::<Visibility>(hair0), Some(&Visibility::Inherited));
        assert_eq!(world.get::<Visibility>(torso0), Some(&Visibility::Hidden));
        assert_eq!(world.get::<Visibility>(root0), Some(&Visibility::Inherited));
        assert_eq!(world.get::<Visibility>(root1), Some(&Visibility::Inherited));
        assert_eq!(
            world.get::<Visibility>(fallback0),
            Some(&Visibility::Hidden)
        );
        assert_eq!(
            world.get::<Visibility>(fallback1),
            Some(&Visibility::Hidden)
        );
        assert!(
            world.get_entity(previous0).is_err(),
            "actor 0 previous kit retired"
        );
        assert!(
            world.get_entity(root1).is_ok(),
            "actor 1 kit untouched by actor 0 reveal"
        );

        let own0_a = &world
            .get::<MeshMaterial3d<StandardMaterial>>(skin0_a)
            .unwrap()
            .0;
        let own0_b = &world
            .get::<MeshMaterial3d<StandardMaterial>>(skin0_b)
            .unwrap()
            .0;
        let own1 = &world
            .get::<MeshMaterial3d<StandardMaterial>>(skin1)
            .unwrap()
            .0;
        assert_ne!(
            own0_a, &shared,
            "overrides never mutate shared glTF material"
        );
        assert_eq!(
            own0_a, own0_b,
            "same fighter shares one handle per material slot"
        );
        assert_ne!(own0_a, own1, "distinct looks keep distinct materials");
        let materials = world.resource::<Assets<StandardMaterial>>();
        assert_eq!(materials.get(&shared).unwrap().base_color, Color::WHITE);
        assert!((materials.get(own0_a).unwrap().base_color.to_srgba().red - 0.8).abs() < 1e-4);
        assert!((materials.get(own1).unwrap().base_color.to_srgba().red - 0.4).abs() < 1e-4);

        // Re-applying generation 2 gives actor 0 the new look's material,
        // never editing the one it wore, and leaves actor 1 alone.
        let own0_handle = own0_a.clone();
        let own1_handle = own1.clone();
        dress(&mut app);
        {
            let mut desired = app.world_mut().resource_mut::<Desired>();
            desired.specs[0].as_mut().unwrap().materials[0].tint = [0.5, 0.5, 0.5];
            desired.generations[0] += 1;
        }
        dress(&mut app);
        let world = app.world();
        let restyled = world
            .get::<MeshMaterial3d<StandardMaterial>>(skin0_a)
            .unwrap()
            .0
            .clone();
        assert_ne!(restyled, own0_handle);
        assert_eq!(
            world
                .get::<MeshMaterial3d<StandardMaterial>>(skin0_b)
                .unwrap()
                .0,
            restyled
        );
        let red = |handle: &Handle<StandardMaterial>| {
            world
                .resource::<Assets<StandardMaterial>>()
                .get(handle)
                .unwrap()
                .base_color
                .to_srgba()
                .red
        };
        assert!((red(&restyled) - 0.5).abs() < 1e-4);
        assert!(
            (red(&own0_handle) - 0.8).abs() < 1e-4,
            "never edited in place"
        );
        assert!((red(&own1_handle) - 0.4).abs() < 1e-4);

        // Actor 1 takes actor 0's kit and look: both wear one material.
        {
            let mut desired = app.world_mut().resource_mut::<Desired>();
            let look = desired.specs[0].clone();
            desired.specs[1] = look;
            desired.generations[1] += 1;
        }
        let mut skin1_male = Entity::PLACEHOLDER;
        let mut inst1_male = KitInstance::new_for(1, "characters/kits/human-male.glb");
        inst1_male.ready = true;
        app.world_mut()
            .spawn((inst1_male, Visibility::Hidden))
            .with_children(|root| {
                skin1_male = root
                    .spawn((
                        GltfMaterialName("Skin".into()),
                        MeshMaterial3d(shared.clone()),
                    ))
                    .id();
            });
        dress(&mut app);
        dress(&mut app);
        let world = app.world();
        assert_eq!(
            world
                .get::<MeshMaterial3d<StandardMaterial>>(skin1_male)
                .unwrap()
                .0,
            restyled,
            "the same look on two fighters is one material"
        );
        // Actor 0's old look is worn by no one: it goes once the test's own
        // handle does.
        let old = own0_handle.id();
        drop(own0_handle);
        dress(&mut app);
        dress(&mut app);
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        assert!(materials.get(old).is_none(), "an unworn look is dropped");
        assert!(materials.get(&restyled).is_some());
        assert!(materials.get(&shared).is_some());
    }

    /// Umbral Double's shade wears its owner's look, follows its changes and
    /// keeps its kit between casts; another summon in its place is the
    /// placeholder body again, and no other unit is lent anything.
    #[test]
    fn a_shade_is_dressed_as_its_owner_and_other_summons_are_not() {
        use arena_sim::arena::{Arena, Combatant};
        use arena_sim::spells::SummonId;
        let seat = |app: &mut App, unit: &str| {
            let mut practice = app.world_mut().resource_mut::<crate::Practice>();
            let mut fighters = practice.arena.fighters()[..2].to_vec();
            let owner = fighters[0].clone();
            fighters.push(Combatant::summoned(
                SummonId::named(unit).unwrap(),
                0,
                owner.class,
                (owner.position, owner.facing),
                0,
            ));
            let layout = practice.arena.layout().clone();
            practice.arena = Arena::restore(layout, 0, fighters, None).unwrap();
        };
        let mut app = App::new();
        let mut desired = Desired::default();
        desired.set_roster([Spec::parse(SPEC), Spec::parse(SPEC_FEMALE)]);
        app.insert_resource(desired)
            .insert_resource(crate::Practice::new(&arena_map::colosseum(), 1))
            .add_systems(Update, lend);
        let fallback = app
            .world_mut()
            .spawn((FallbackActor(2), Visibility::Inherited))
            .id();
        seat(&mut app, "test_ghoul");
        app.update();
        let desired = app.world().resource::<Desired>();
        assert_eq!(desired.spec_for(2), None);
        assert_eq!(desired.generation_for(2), 0);

        let mut worn = KitInstance::new_for(0, "characters/kits/human-male.glb");
        worn.applied = Some(1);
        app.world_mut().spawn(worn);
        seat(&mut app, "umbral_shade");
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(fallback),
            Some(&Visibility::Hidden),
            "no placeholder while its kit spawns"
        );
        let desired = app.world().resource::<Desired>();
        assert!(desired.spec_for(2).is_some());
        assert_eq!(desired.spec_for(2), desired.spec_for(0));
        assert_eq!(desired.spec_for(1), Spec::parse(SPEC_FEMALE).as_ref());
        let worn = desired.generation_for(2);
        app.update();
        assert_eq!(app.world().resource::<Desired>().generation_for(2), worn);

        // Its owner changes look: so does it.
        let mut desired = app.world_mut().resource_mut::<Desired>();
        desired.set_roster([Spec::parse(SPEC_FEMALE), Spec::parse(SPEC_FEMALE)]);
        assert!(desired.generation_for(2) > worn);
        assert_eq!(desired.spec_for(2), Spec::parse(SPEC_FEMALE).as_ref());

        // What `switch_kit` and `apply` left there for the shade.
        let kit = app
            .world_mut()
            .spawn(KitInstance::new_for(2, "characters/kits/human-male.glb"))
            .id();
        let carrier = app
            .world_mut()
            .spawn(crate::animation::Animator::new(2))
            .id();
        app.world_mut()
            .get_mut::<crate::animation::Animator>(carrier)
            .unwrap()
            .authored = true;
        app.update();
        assert!(app.world().get_entity(kit).is_ok());
        assert_ne!(
            app.world().get::<Visibility>(kit),
            Some(&Visibility::Hidden)
        );

        // Lent by another, of another kit: the old body is not seen.
        let mut desired = app.world_mut().resource_mut::<Desired>();
        desired.lend(2, Some(1));
        desired.set_roster([Spec::parse(SPEC_FEMALE), Spec::parse(SPEC_FEMALE)]);
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(kit),
            Some(&Visibility::Hidden)
        );

        seat(&mut app, "test_ghoul");
        app.update();
        let world = app.world();
        assert_eq!(world.resource::<Desired>().spec_for(2), None);
        assert!(world.get_entity(kit).is_err(), "the shade's kit is gone");
        assert_eq!(
            world.get::<Visibility>(fallback),
            Some(&Visibility::Inherited)
        );
        let animator = world.get::<crate::animation::Animator>(carrier);
        assert!(!animator.unwrap().authored);
    }

    #[test]
    fn switch_kit_shares_cached_glbs_across_all_six_fighters_in_3v3() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<WorldAsset>()
            .init_asset::<Gltf>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .insert_resource(crate::Practice::new(&arena_map::colosseum(), 3))
            .insert_resource(KitCache::default())
            .insert_resource(CharacterModel::ready(kit_profile(
                &Spec::parse(SPEC).unwrap().kit,
            )))
            .add_systems(Update, switch_kit);
        let male = Spec::parse(SPEC).unwrap();
        let female = Spec::parse(SPEC_FEMALE).unwrap();
        let mut desired = Desired::default();
        desired.set_roster([
            Some(male.clone()),
            Some(female.clone()),
            Some(male.clone()),
            Some(female.clone()),
            Some(male),
            Some(female),
        ]);
        app.insert_resource(desired);
        for actor in 0..MAX_FIGHTERS {
            app.world_mut().spawn(FighterBody(actor));
        }
        app.update();
        assert_eq!(
            app.world().resource::<KitCache>().len(),
            2,
            "6 fighters across 2 kits reuse only 2 cached GLB/AnimationGraph entries"
        );
        let world = app.world_mut();
        assert_eq!(
            world.query::<&KitInstance>().iter(world).count(),
            0,
            "nothing spawns before the kits' files have loaded"
        );
        // As `character::resolve_assets` does once each file has loaded.
        for cached in app.world_mut().resource_mut::<KitCache>().iter_mut() {
            cached.scene = Some(Handle::default());
        }
        app.update();
        let world = app.world_mut();
        let mut spawned_actors: Vec<usize> = world
            .query::<&KitInstance>()
            .iter(world)
            .map(|inst| inst.actor)
            .collect();
        spawned_actors.sort_unstable();
        assert_eq!(spawned_actors, vec![0, 1, 2, 3, 4, 5]);
    }

    /// Updates until every kit wears its fighter's look: its pictures, which
    /// are not there to load, have to fail first.
    fn dress(app: &mut App) {
        for _ in 0..5_000 {
            app.update();
            let world = app.world_mut();
            let mut kits = world.query::<&KitInstance>();
            let desired = world.resource::<Desired>();
            if kits.iter(world).all(|kit| {
                let generation = desired.generation_for(kit.actor);
                let worn = desired.spec_for(kit.actor);
                worn.is_none_or(|spec| spec.kit.path != kit.path) || kit.applied == Some(generation)
            }) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("a look was never worn");
    }

    /// The player's own body, a post, an empty slot and three others in a hub
    /// world, all with the looks of the page's practice partners or the
    /// default one.
    fn hub_app() -> (App, Vec<usize>) {
        let mut world = arena_sim::arena::Arena::hub();
        let me = world.join().unwrap();
        for _ in 0..2 {
            world.join().unwrap();
        }
        let order = crate::network::world_order(me, world.fighters().len());
        let slots: Vec<_> = order.iter().map(|&slot| world.slots()[slot]).collect();
        let fighters: Vec<_> = order
            .iter()
            .map(|&slot| world.fighters()[slot].clone())
            .collect();
        let players = (0..slots.len())
            .filter(|&actor| slots[actor].occupant == arena_sim::arena::Occupant::Player)
            .collect();
        let mut practice = crate::Practice::new(&arena_map::colosseum(), 1);
        practice.arena =
            arena_sim::arena::Arena::restore_hub(0, slots, fighters, world.next_id()).unwrap();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<WorldAsset>()
            .init_asset::<Gltf>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .insert_resource(practice)
            .insert_resource(KitCache::default())
            .insert_resource(CharacterModel::ready(kit_profile(
                &Spec::parse(SPEC_FEMALE).unwrap().kit,
            )))
            .add_systems(Update, (switch_kit, apply).chain());
        (app, players)
    }

    #[test]
    fn only_bodies_somebody_wears_are_loaded_in_a_hub() {
        let (mut app, players) = hub_app();
        assert_eq!(players.len(), 3);
        // A woman among women; posts and empty slots have the default look.
        let woman = Spec::parse(SPEC_FEMALE).unwrap();
        let man = Spec::parse(SPEC).unwrap();
        let count = app
            .world()
            .resource::<crate::Practice>()
            .arena
            .slots()
            .len();
        let mut desired = Desired::default();
        desired.set_roster((0..count.min(MAX_FIGHTERS)).map(|actor| {
            let worn = if players.contains(&actor) {
                &woman
            } else {
                &man
            };
            Some(worn.clone())
        }));
        app.insert_resource(desired);
        for actor in 0..count.min(MAX_FIGHTERS) {
            app.world_mut().spawn(FighterBody(actor));
        }
        app.update();
        let kits = app.world().resource::<KitCache>();
        assert_eq!(kits.len(), 1, "one body worn, one loaded");
        assert!(kits.get(&woman.kit.path).is_some());
        // A match's screen waits for just those.
        let practice = app.world().resource::<crate::Practice>();
        let desired = app.world().resource::<Desired>();
        assert_eq!(
            dressed(desired, practice, Some(kits), std::iter::empty()),
            (0, 3)
        );
    }

    #[test]
    fn practice_partners_load_only_once_practice_is_on_show() {
        let (mut app, _) = hub_app();
        app.insert_resource(crate::Practice::new(&arena_map::colosseum(), 1));
        let (man, woman) = (
            Spec::parse(SPEC).unwrap(),
            Spec::parse(SPEC_FEMALE).unwrap(),
        );
        let mut desired = Desired::default();
        desired.set_roster([Some(man), Some(woman)]);
        desired.alone = true;
        app.insert_resource(desired);
        for actor in 0..2 {
            app.world_mut().spawn(FighterBody(actor));
        }
        app.update();
        assert_eq!(app.world().resource::<KitCache>().len(), 1);
        app.world_mut().resource_mut::<Desired>().alone = false;
        app.update();
        assert_eq!(app.world().resource::<KitCache>().len(), 2);
    }

    #[test]
    fn a_newcomer_is_the_plain_figure_until_their_own_body_is_in() {
        let (mut app, players) = hub_app();
        let actor = players[1];
        let (woman, man) = (
            Spec::parse(SPEC_FEMALE).unwrap(),
            Spec::parse(SPEC).unwrap(),
        );
        let wear = |app: &mut App, spec: &Spec| {
            let mut roster = vec![None; MAX_FIGHTERS];
            roster[actor] = Some(spec.clone());
            app.world_mut().resource_mut::<Desired>().set_roster(roster);
        };
        app.init_resource::<Desired>();
        wear(&mut app, &woman);
        let figure = app
            .world_mut()
            .spawn((FallbackActor(actor), Visibility::Inherited))
            .id();
        let body = app.world_mut().spawn(FighterBody(actor)).id();
        let holder = |app: &App| {
            let practice = app.world().resource::<crate::Practice>();
            Some(practice.arena.slots()[actor].id)
        };
        let mut kit = KitInstance::new_for(actor, &woman.kit.path);
        (kit.ready, kit.holder) = (true, holder(&app));
        let kit = app
            .world_mut()
            .spawn((kit, Visibility::Hidden, ChildOf(body)))
            .id();
        dress(&mut app);
        let shown = |app: &App, entity| app.world().get::<Visibility>(entity).copied();
        assert_eq!(shown(&app, kit), Some(Visibility::Inherited));
        assert_eq!(shown(&app, figure), Some(Visibility::Hidden));

        // They leave, and a woman takes the place: her body is there, so
        // nobody sees anything else.
        app.world_mut().get_mut::<KitInstance>(kit).unwrap().holder = Some(9_999);
        app.update();
        assert_eq!(shown(&app, kit), Some(Visibility::Inherited));
        assert_eq!(shown(&app, figure), Some(Visibility::Hidden));

        // Then a man, whose body has yet to load: not in hers.
        app.world_mut().get_mut::<KitInstance>(kit).unwrap().holder = Some(9_999);
        wear(&mut app, &man);
        app.update();
        assert!(app.world().get_entity(kit).is_err(), "hers is gone");
        assert_eq!(shown(&app, figure), Some(Visibility::Inherited));
        assert!(
            app.world()
                .resource::<KitCache>()
                .get(&man.kit.path)
                .is_some()
        );
    }

    #[test]
    fn reverting_actor_0_back_to_a_ready_kit_restores_character_model_status() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<WorldAsset>()
            .init_asset::<Gltf>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .init_asset::<StandardMaterial>()
            .insert_resource(crate::Practice::new(&arena_map::colosseum(), 1))
            .insert_resource(KitCache::default())
            .add_systems(Update, (switch_kit, apply).chain());

        let kit_a = Spec::parse(SPEC).unwrap();
        let kit_b = Spec::parse(SPEC_FEMALE).unwrap();
        let prof_a = kit_profile(&kit_a.kit);
        {
            let server = app.world().resource::<AssetServer>().clone();
            app.world_mut()
                .resource_scope(|world, mut cache: Mut<KitCache>| {
                    world.resource_scope(|_, mut graphs: Mut<Assets<AnimationGraph>>| {
                        cache.get_or_load(prof_a, &server, &mut graphs);
                    });
                });
        }
        app.insert_resource(CharacterModel::ready(prof_a));
        let mut desired = Desired::default();
        desired.set_roster([Some(kit_a.clone()), None, None, None, None, None]);
        app.insert_resource(desired);
        let body0 = app.world_mut().spawn(FighterBody(0)).id();
        let mut ready_a = KitInstance::new_for(0, &kit_a.kit.path);
        ready_a.ready = true;
        ready_a.meshes = 12;
        app.world_mut()
            .spawn((ready_a, Visibility::Inherited, ChildOf(body0)));
        dress(&mut app);
        assert_eq!(app.world().resource::<CharacterModel>().status(), "ready");

        // Switch actor 0 to Kit B: CharacterModel transitions to loading for Kit B.
        app.world_mut().resource_mut::<Desired>().set_roster([
            Some(kit_b),
            None,
            None,
            None,
            None,
            None,
        ]);
        dress(&mut app);
        assert_eq!(app.world().resource::<CharacterModel>().status(), "loading");
        assert_eq!(
            app.world()
                .resource::<CharacterModel>()
                .profile
                .map(|p| p.path),
            Some("characters/kits/human-female.glb")
        );

        // Revert back to Kit A before Kit B finishes: CharacterModel must recover to ready Kit A.
        app.world_mut().resource_mut::<Desired>().set_roster([
            Some(kit_a),
            None,
            None,
            None,
            None,
            None,
        ]);
        dress(&mut app);
        assert_eq!(app.world().resource::<CharacterModel>().status(), "ready");
        assert_eq!(
            app.world()
                .resource::<CharacterModel>()
                .profile
                .map(|p| p.path),
            Some("characters/kits/human-male.glb")
        );
        assert_eq!(app.world().resource::<CharacterModel>().meshes, 12);
    }
}
