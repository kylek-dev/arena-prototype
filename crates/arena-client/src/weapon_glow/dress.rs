//! A held weapon given its glow: which one it wears, its materials and
//! meshes, and the entities that draw it.

use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

use arena_sim::classes::Class;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::light::{NotShadowCaster, NotShadowReceiver, SpotLight};
use bevy::mesh::MeshTag;

use crate::Practice;
use crate::appearance::Desired;
use crate::held_weapon::{Hand, HeldWeapon};
use crate::spell_vfx::fx::hash;
use crate::spell_vfx::glows::{AirForm, Carved, Coat, Glow};
use crate::spell_vfx::registry::Registry;
use crate::weapon_glow::motion::{Lag, Trail, lamp_color};
use crate::weapon_glow::part::{Part, aura_mesh, blade_mesh, on_weapon};
use crate::weapon_glow::{
    Draw, GLOW, GlowLamp, GlowMaterial, GlowTwin, GlowUniform, Glowing, OwnGlow, Trying, air,
    blade, carved, coat, coil, fringe,
};
pub(super) const LAMP_OUTER: f32 = 1.45;

/// The half angles of a glow light's cone: full to the first, gone at the
/// second.
const LAMP_INNER: f32 = 0.6;

/// `c`, a linear colour, deeper: its lesser channels pulled down against its
/// greatest, by the power `by` (1: as it is). Light needs more saturation
/// than paint: the scene has no tone mapping, so where it adds up it whitens.
pub(super) fn vivid(c: Vec3, by: f32) -> Vec3 {
    let most = c.max_element().max(1e-4);
    (c / most).powf(by) * most
}

/// The glow materials and meshes made so far: each glow's shell and aura
/// (made again when a reloaded file changes them), each model's glowing
/// part as measured and each of its meshes made ready to glow, and the
/// models found without one.
#[derive(Resource, Default)]
pub(crate) struct Glows {
    pub(super) materials: HashMap<(u16, Draw), (GlowUniform, Handle<GlowMaterial>)>,
    /// [`ART`], in its order.
    pub(super) art: Option<[Handle<Image>; 5]>,
    pub(super) parts: HashMap<String, Part>,
    pub(super) blades: HashMap<(String, AssetId<Mesh>), Handle<Mesh>>,
    pub(super) auras: HashMap<String, Handle<Mesh>>,
    /// The blades again, laid out for a coat, with its sheets and cards: of
    /// each weapon's meshes, by the coat's numbers they are made from. And
    /// the coats' materials by glow.
    coated: HashMap<(String, AssetId<Mesh>, Grown), CoatMeshes>,
    pub(super) coats: HashMap<u16, (Coat, CoatMaterials)>,
    /// Those set into a weapon's carving, by glow and weapon model, and the
    /// weapon's meshes made ready for them.
    pub(super) carved: HashMap<(u16, String), (Carved, Handle<blade::Painted>)>,
    carvings: HashMap<AssetId<Mesh>, Handle<Mesh>>,
    /// The cards round such a weapon, by glow; laid out by weapon model and
    /// how many cards they are.
    flying: HashMap<u16, (Coat, Handle<air::Air>)>,
    pub(super) flown: HashMap<(String, u16), Handle<Mesh>>,
    pub(super) unmarked: HashSet<String>,
}

impl Glows {
    pub(super) fn material(
        &mut self,
        index: u16,
        glow: &Glow,
        draw: Draw,
        (made, server): (&mut Assets<GlowMaterial>, Option<&AssetServer>),
    ) -> Handle<GlowMaterial> {
        let look = GlowUniform::of(glow, draw);
        // Asked for by the first glow that draws them: none does while each
        // has a coat and no halo.
        if self.art.is_none() && (glow.coat.is_none() || glow.halo > 0.0) {
            self.art = server.map(super::fetch);
        }
        let art = |k: usize| self.art.as_ref().map(|art| art[k].clone());
        let (skin, parts) = match glow.air.form {
            AirForm::Haze | AirForm::Maw => (None, None),
            AirForm::Clots => (art(0), art(1)),
            AirForm::Arcs => (art(2), art(3)),
            AirForm::Shards => (art(4), None),
        };
        match self.materials.get(&(index, draw)) {
            Some((was, handle)) if *was == look => handle.clone(),
            Some((_, handle)) => {
                if let Some(mut material) = made.get_mut(handle) {
                    *material = GlowMaterial { look, skin, parts };
                }
                let handle = handle.clone();
                self.materials.insert((index, draw), (look, handle.clone()));
                handle
            }
            None => {
                let handle = made.add(GlowMaterial { look, skin, parts });
                self.materials.insert((index, draw), (look, handle.clone()));
                handle
            }
        }
    }

    /// The materials of the coat of the glow `index`, as its numbers are now.
    pub(super) fn coat(
        &mut self,
        index: u16,
        coat: &Coat,
        art: impl FnOnce() -> (u8, coat::Art),
        made: &mut CoatAssets,
    ) -> CoatMaterials {
        if let Some((was, materials)) = self.coats.get(&index)
            && was == coat
        {
            return materials.clone();
        }
        let (kind, art) = art();
        let surface = blade::material(kind, coat, &art);
        let fringe = fringe::Fringe::of(kind, coat, &art);
        let air = air::Air::of(kind, coat, &art);
        let liquid = coil::material(kind, coat);
        let materials = match self.coats.remove(&index) {
            Some((_, materials)) => {
                if let Some(mut material) = made.surfaces.get_mut(&materials.0) {
                    *material = surface;
                }
                if let Some(mut material) = made.fringes.get_mut(&materials.1) {
                    *material = fringe;
                }
                if let Some(mut material) = made.airs.get_mut(&materials.2) {
                    *material = air;
                }
                if let Some(mut material) = made.liquids.get_mut(&materials.3) {
                    *material = liquid;
                }
                materials
            }
            None => (
                made.surfaces.add(surface),
                made.fringes.add(fringe),
                made.airs.add(air),
                made.liquids.add(liquid),
            ),
        };
        self.coats.insert(index, (*coat, materials.clone()));
        materials
    }
}

/// The meshes of a coat: the blade's, and its sheets', cards' and ropes' if
/// any.
type CoatMeshes = (Handle<Mesh>, [Option<Handle<Mesh>>; 3]);
/// Their materials.
type CoatMaterials = (
    Handle<blade::Painted>,
    Handle<fringe::Fringe>,
    Handle<air::Air>,
    Handle<coil::Liquid>,
);

/// Where coats' materials and paintings are kept; without a renderer there
/// are none.
#[derive(SystemParam)]
pub(crate) struct Coats<'w> {
    pub(super) paint: Option<ResMut<'w, coat::Paint>>,
    pub(super) server: Option<Res<'w, AssetServer>>,
    pub(super) surfaces: Option<ResMut<'w, Assets<blade::Painted>>>,
    fringes: Option<ResMut<'w, Assets<fringe::Fringe>>>,
    airs: Option<ResMut<'w, Assets<air::Air>>>,
    liquids: Option<ResMut<'w, Assets<coil::Liquid>>>,
    steels: Option<Res<'w, Assets<StandardMaterial>>>,
}

pub(super) struct CoatAssets<'a> {
    pub(super) surfaces: &'a mut Assets<blade::Painted>,
    fringes: &'a mut Assets<fringe::Fringe>,
    airs: &'a mut Assets<air::Air>,
    liquids: &'a mut Assets<coil::Liquid>,
}

impl Coats<'_> {
    /// The materials of `look`'s coat, if it has one and they can be made.
    pub(super) fn of(
        &mut self,
        glows: &mut Glows,
        index: u16,
        look: &Glow,
    ) -> Option<(Coat, CoatMaterials)> {
        let coat = look.coat?;
        let (paint, server) = (self.paint.as_mut()?, self.server.as_ref()?);
        let kind = coat::kind(&look.id)?;
        let mut made = CoatAssets {
            surfaces: self.surfaces.as_mut()?,
            fringes: self.fringes.as_mut()?,
            airs: self.airs.as_mut()?,
            liquids: self.liquids.as_mut()?,
        };
        let art = || (kind, paint.of(kind, &coat, server));
        Some((coat, glows.coat(index, &coat, art, &mut made)))
    }

    /// The material of `look` set into the carving of the weapon `model` of
    /// this `steel`, if both can. As its numbers are now; the steel is only
    /// needed the first time.
    pub(super) fn carved(
        &mut self,
        glows: &mut Glows,
        (index, look): (u16, &Glow),
        model: &str,
        steel: Option<&Handle<StandardMaterial>>,
    ) -> Option<Handle<blade::Painted>> {
        let carved = look.carved.as_ref()?;
        if !Registry::embedded().is_carved(model) {
            return None;
        }
        let key = (index, model.to_owned());
        let surfaces = self.surfaces.as_mut()?;
        if let Some((was, handle)) = glows.carved.get_mut(&key) {
            if was != carved
                && let Some(mut material) = surfaces.get_mut(&*handle)
            {
                material.extension = carved::surface(coat::kind(&look.id)?, carved);
                *was = carved.clone();
            }
            return Some(handle.clone());
        }
        let steel = self.steels.as_ref()?.get(steel?)?;
        let map = carved::map(self.server.as_ref()?, model);
        let handle = surfaces.add(carved::material(coat::kind(&look.id)?, carved, steel, map));
        glows.carved.insert(key, (carved.clone(), handle.clone()));
        Some(handle)
    }

    /// The cards that `look` has round a carved weapon, as its numbers are
    /// now: how many cards, and their material.
    fn flying(
        &mut self,
        glows: &mut Glows,
        (index, look): (u16, &Glow),
    ) -> Option<(u16, Handle<air::Air>)> {
        let coat = carved::air(look)?;
        let kind = coat::kind(&look.id)?;
        let count = coat::cards(kind, &coat);
        if count == 0 {
            return None;
        }
        let airs = self.airs.as_mut()?;
        if let Some((was, handle)) = glows.flying.get_mut(&index) {
            if *was != coat
                && let Some(mut material) = airs.get_mut(&*handle)
            {
                material.numbers(kind, &coat);
                *was = coat;
            }
            return Some((count, handle.clone()));
        }
        let art = self.paint.as_mut()?.of(kind, &coat, self.server.as_ref()?);
        let handle = airs.add(air::Air::of(kind, &coat, &art));
        glows.flying.insert(index, (coat, handle.clone()));
        Some((count, handle))
    }
}

/// What a coat's meshes depend on.
pub(super) type Grown = [u32; 19];

pub(super) fn bits(coat: &Coat) -> Grown {
    let coil = coat.coil.map_or([0.0; 11], |coil| {
        std::array::from_fn(|k| coil.numbers()[k].1)
    });
    let [a, b, c, d, e, f, g, h, i, j, k] = coil;
    [
        f32::from(u8::from(coat.fringe > 0.0)),
        coat.reach,
        coat.tall,
        coat.long,
        coat.open,
        coat.from,
        f32::from(coat.cards) + coat.plasma.map_or(0.0, |plasma| f32::from(plasma.arcs)),
        a,
        b,
        c,
        d,
        e,
        f,
        g,
        h,
        i,
        j,
        k,
        0.0,
    ]
    .map(f32::to_bits)
}

/// [`bits`] of a glow with a coat, and how many cards round a
/// carving: with others, its weapon is dressed anew.
pub(super) fn grown(look: &Glow) -> Option<Grown> {
    let mut bits = bits(look.coat.as_ref()?);
    let air = look.carved.as_ref().and_then(|carved| carved.air);
    bits[18] = air.map_or(0, |air| u32::from(air.cards));
    Some(bits)
}

/// The glow `actor` wears in `side`'s hand: the one tried on (the player's
/// own) or its look's, by index into the registry's glows.
pub(super) fn wanted(
    registry: &Registry,
    trying: &Trying,
    desired: &Desired,
    practice: &Practice,
    actor: usize,
    side: Hand,
) -> Option<u16> {
    let off = side == Hand::Left;
    let tried = (actor == 0)
        .then(|| trying.0[usize::from(off)].as_deref())
        .flatten();
    let class = practice
        .arena
        .fighters()
        .get(actor)
        .map_or(Class::DEFAULT, |fighter| fighter.class);
    let worn = desired
        .spec_for(actor)
        .and_then(|spec| spec.glow(class, off));
    registry.glow_named(tried.or(worn)?)
}

/// Gives each held weapon the glow its fighter wears: twins on the meshes
/// of its `Glow` part once its model has spawned, none when it wears none
/// or its model marks no part.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn dress(
    mut commands: Commands,
    trying: Res<Trying>,
    desired: Res<Desired>,
    practice: Res<Practice>,
    mut glows: ResMut<Glows>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: ResMut<Assets<GlowMaterial>>,
    mut coats: Coats,
    mut weapons: Query<(Entity, &HeldWeapon, Option<&mut Glowing>, Option<&OwnGlow>)>,
    children: Query<&Children>,
    parts: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    placed: Query<(&Transform, Option<&ChildOf>)>,
    names: Query<&Name>,
) {
    let registry = Registry::embedded();
    for (entity, weapon, glowing, own) in &mut weapons {
        let worn = || {
            let (actor, side) = (weapon.actor(), weapon.side());
            wanted(registry, &trying, &desired, &practice, actor, side)
        };
        let wanted = own.map_or_else(worn, |own| registry.glow_named(own.0.as_deref()?));
        let mut glowing = match (glowing, wanted) {
            (Some(glowing), Some(glow))
                if glowing.glow == glow
                    && glowing.dressed
                    && glowing.grown == grown(&registry.glows()[usize::from(glow)]) =>
            {
                // A reloaded file may have changed how it shines.
                let look = &registry.glows()[usize::from(glow)];
                let server = coats.server.as_deref();
                glows.material(glow, look, Draw::Shell, (&mut made, server));
                glows.material(glow, look, Draw::Aura, (&mut made, server));
                coats.of(&mut glows, glow, look);
                if coats
                    .carved(&mut glows, (glow, look), weapon.model(), None)
                    .is_some()
                {
                    coats.flying(&mut glows, (glow, look));
                }
                continue;
            }
            (Some(glowing), None) => {
                for &twin in glowing.twins.iter().chain(&glowing.light) {
                    commands.entity(twin).try_despawn();
                }
                commands.entity(entity).remove::<Glowing>();
                continue;
            }
            (None, None) => continue,
            (Some(mut glowing), Some(glow)) => {
                let lamp = glowing.light.take();
                for twin in glowing.twins.drain(..).chain(lamp) {
                    commands.entity(twin).try_despawn();
                }
                glowing.glow = glow;
                glowing.dressed = false;
                glowing.aura = None;
                glowing
            }
            (None, Some(glow)) => {
                let seed = hash(weapon.actor() as u32, weapon.side() as u32 + 0x61_0e);
                commands.entity(entity).insert(Glowing {
                    glow,
                    part: None,
                    seed,
                    twins: Vec::new(),
                    light: None,
                    dressed: false,
                    grown: None,
                    trail: Trail::default(),
                    aura: None,
                    lag: Lag::default(),
                });
                // Dressed next frame, once the component is in.
                continue;
            }
        };
        let look = &registry.glows()[usize::from(glowing.glow)];
        glowing.grown = grown(look);
        let found: Vec<(Entity, Handle<Mesh>)> = children
            .iter_descendants(entity)
            .filter_map(|part| Some((part, parts.get(part).ok()?.0.0.clone())))
            .collect();
        // Its model has not spawned yet, or its meshes not loaded.
        if found.is_empty() || found.iter().any(|(_, mesh)| meshes.get(mesh).is_none()) {
            continue;
        }
        // Of a weapon that an infusion covers whole, what is not its head.
        let model = weapon.model();
        let rest: Vec<(Entity, Handle<Mesh>)> = found
            .iter()
            .filter(|(part, _)| {
                registry.glow_shape(model).whole && !is_marked(*part, entity, &names, &placed)
            })
            .cloned()
            .collect();
        let marked: Vec<(Entity, Handle<Mesh>, Mat4)> = found
            .into_iter()
            .filter(|(part, _)| is_marked(*part, entity, &names, &placed))
            .map(|(part, mesh)| (part, mesh, from_part(part, entity, &placed)))
            .collect();
        if !glows.parts.contains_key(model) {
            let measured = marked
                .iter()
                .filter_map(|(_, mesh, to_weapon)| Some((meshes.get(mesh)?, *to_weapon)));
            match Part::measure(measured) {
                Some(part) => {
                    let part = part.shaped(registry.glow_shape(model));
                    glows.parts.insert(model.to_owned(), part);
                }
                None => {
                    if glows.unmarked.insert(model.to_owned()) {
                        warn!(
                            "{model} marks no `{GLOW}` part, so it shows no glow \
                             (scripts/weapons/mark_glow.py)"
                        );
                    }
                    glowing.dressed = true;
                    continue;
                }
            }
        }
        let part = glows.parts[model];
        glowing.part = Some(part);
        if let Some(light) = look.light {
            let lamp = commands
                .spawn((
                    Name::new("Glow light"),
                    GlowLamp,
                    ChildOf(entity),
                    SpotLight {
                        color: lamp_color(look),
                        intensity: 0.0,
                        range: light.range,
                        shadow_maps_enabled: false,
                        inner_angle: LAMP_INNER,
                        outer_angle: LAMP_OUTER,
                        ..default()
                    },
                    Transform::from_translation(part.heel.lerp(part.tip, light.at)),
                    Visibility::Inherited,
                ))
                .id();
            glowing.light = Some(lamp);
        }
        let server = coats.server.as_deref();
        let shell = glows.material(glowing.glow, look, Draw::Shell, (&mut made, server));
        // What is worn whole is set in; a coat stays on the head.
        let rest = rest
            .into_iter()
            .filter(|_| look.carved.is_some())
            .map(|(part, mesh)| (part, mesh, from_part(part, entity, &placed)));
        for (node, source, to_weapon) in marked.into_iter().chain(rest) {
            let steel = parts.get(node).ok().map(|(_, steel)| &steel.0);
            if let Some(material) = coats.carved(&mut glows, (glowing.glow, look), model, steel)
                && let Some(mesh) = glows.carvings.get(&source.id()).cloned().or_else(|| {
                    let made = carved::mesh(meshes.get(&source)?, to_weapon, &part)?;
                    let made = meshes.add(made);
                    glows.carvings.insert(source.id(), made.clone());
                    Some(made)
                })
            {
                let twin = (
                    Name::new("Glow twin"),
                    GlowTwin,
                    Mesh3d(mesh),
                    MeshMaterial3d(material),
                    MeshTag::new(glowing.seed & 1023),
                    Transform::default(),
                    Visibility::Inherited,
                    NotShadowCaster,
                    ChildOf(node),
                );
                let first = glowing.twins.is_empty();
                glowing.twins.push(commands.spawn(twin).id());
                if first
                    && let Some((count, flying)) = coats.flying(&mut glows, (glowing.glow, look))
                {
                    let mesh = glows
                        .flown
                        .entry((model.to_owned(), count))
                        .or_insert_with(|| meshes.add(air::mesh(&part, count)))
                        .clone();
                    let flying = (
                        Name::new("Glow twin"),
                        GlowTwin,
                        Mesh3d(mesh),
                        MeshMaterial3d(flying),
                        MeshTag::new(glowing.seed & 1023),
                        Transform::default(),
                        Visibility::Inherited,
                        NotShadowCaster,
                        // Laid out by their shader, past their bounds.
                        NoFrustumCulling,
                        ChildOf(entity),
                    );
                    glowing.twins.push(commands.spawn(flying).id());
                }
                continue;
            }
            let key = (model.to_owned(), source.id());
            if let Some((coat, (surface, sheets, cards, liquid))) =
                coats.of(&mut glows, glowing.glow, look)
            {
                let key = (key.0, key.1, bits(&coat));
                let count = coat::kind(&look.id).map_or(0, |kind| coat::cards(kind, &coat));
                let Some((mesh, [fringe, air, coil])) =
                    glows.coated.get(&key).cloned().or_else(|| {
                        let blade = blade_mesh(meshes.get(&source)?, to_weapon, &part)?;
                        let blade = blade::mesh(blade, to_weapon, &part)?;
                        let fringe = on_weapon(meshes.get(&source)?, to_weapon)
                            .and_then(|(at, corners)| fringe::mesh(&at, &corners, &part, &coat));
                        let made = (
                            meshes.add(blade),
                            [
                                fringe.map(|fringe| meshes.add(fringe)),
                                (count > 0).then(|| meshes.add(air::mesh(&part, count))),
                                coil::mesh(&part, &coat).map(|coil| meshes.add(coil)),
                            ],
                        );
                        // Not one kept for every number a slider went through.
                        let glow = glowing.grown;
                        glows.coated.retain(|(model, part, grown), _| {
                            (model, *part) != (&key.0, key.1) || Some(*grown) == glow
                        });
                        glows.coated.insert(key, made.clone());
                        Some(made)
                    })
                else {
                    continue;
                };
                let layer = |mesh| {
                    (
                        Name::new("Glow twin"),
                        GlowTwin,
                        Mesh3d(mesh),
                        MeshTag::new(glowing.seed & 1023),
                        Transform::default(),
                        Visibility::Inherited,
                        NotShadowCaster,
                    )
                };
                let blade = (layer(mesh), ChildOf(node), MeshMaterial3d(surface));
                let mut twins = vec![commands.spawn(blade).id()];
                // These in the weapon's own space, as they were measured; the
                // cards once, however many meshes the blade is made of.
                if let Some(fringe) = fringe {
                    let fringe = (layer(fringe), ChildOf(entity), MeshMaterial3d(sheets));
                    twins.push(commands.spawn(fringe).id());
                }
                if let Some(air) = air.filter(|_| glowing.twins.is_empty()) {
                    let air = (layer(air), ChildOf(entity), MeshMaterial3d(cards));
                    // Laid out by their shader, past their bounds.
                    twins.push(commands.spawn((air, NoFrustumCulling)).id());
                }
                if let Some(coil) = coil.filter(|_| glowing.twins.is_empty()) {
                    let coil = (layer(coil), ChildOf(entity), MeshMaterial3d(liquid));
                    twins.push(commands.spawn((coil, NoFrustumCulling)).id());
                }
                glowing.twins.extend(twins);
                continue;
            }
            let blade = match glows.blades.get(&key) {
                Some(blade) => blade.clone(),
                None => {
                    let Some(mesh) = meshes
                        .get(&source)
                        .and_then(|mesh| blade_mesh(mesh, to_weapon, &part))
                    else {
                        continue;
                    };
                    let handle = meshes.add(mesh);
                    glows.blades.insert(key, handle.clone());
                    handle
                }
            };
            let twin = twin(&mut commands, node, blade, shell.clone(), glowing.seed);
            glowing.twins.push(twin);
        }
        if look.halo > 0.0 {
            let quad = glows
                .auras
                .entry(model.to_owned())
                .or_insert_with(|| meshes.add(aura_mesh(&part)))
                .clone();
            let server = coats.server.as_deref();
            let aura = glows.material(glowing.glow, look, Draw::Aura, (&mut made, server));
            let twin = twin(&mut commands, entity, quad, aura, glowing.seed);
            glowing.twins.push(twin);
            glowing.aura = Some(twin);
        }
        glowing.dressed = true;
    }
}

/// Spawns a twin on `parent` drawing `mesh` in `material`, breathing by
/// `seed`.
pub(super) fn twin(
    commands: &mut Commands,
    parent: Entity,
    mesh: Handle<Mesh>,
    material: Handle<GlowMaterial>,
    seed: u32,
) -> Entity {
    commands
        .spawn((
            Name::new("Glow twin"),
            GlowTwin,
            ChildOf(parent),
            Mesh3d(mesh),
            MeshMaterial3d(material),
            MeshTag::new(seed & 1023),
            Transform::default(),
            Visibility::Inherited,
            NotShadowCaster,
            NotShadowReceiver,
            // The aura's quad is laid out by its shader, past its bounds.
            NoFrustumCulling,
        ))
        .id()
}

/// The transform from `part`'s mesh to the weapon `root` it is part of,
/// by the local transforms between them.
fn from_part(part: Entity, root: Entity, placed: &Query<(&Transform, Option<&ChildOf>)>) -> Mat4 {
    let mut to_root = Mat4::IDENTITY;
    let mut at = part;
    while at != root {
        let Ok((transform, parent)) = placed.get(at) else {
            break;
        };
        to_root = transform.to_matrix() * to_root;
        match parent {
            Some(parent) => at = parent.parent(),
            None => break,
        }
    }
    to_root
}

/// Whether a node named `name` is (part of) a weapon model's glowing part:
/// `Glow`, or `Glow.` and anything (`Glow.001`, `Glow.Dawn swept blade`).
pub(crate) fn is_glow(name: &str) -> bool {
    name.strip_prefix(GLOW)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// Whether the mesh at `part` belongs to its weapon's glowing part: some
/// node from it up to the weapon `root` is named as one.
fn is_marked(
    part: Entity,
    root: Entity,
    names: &Query<&Name>,
    placed: &Query<(&Transform, Option<&ChildOf>)>,
) -> bool {
    let mut at = part;
    while at != root {
        if names.get(at).is_ok_and(|name| is_glow(name.as_str())) {
            return true;
        }
        match placed.get(at) {
            Ok((_, Some(parent))) => at = parent.parent(),
            _ => break,
        }
    }
    false
}
