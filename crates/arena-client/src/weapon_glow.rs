//! Weapon glows (ADR 0150): a cosmetic light on a held weapon's blade, an
//! enchantment a player owns and wears, chosen per hand.
//!
//! The weapon itself is never touched. Each of its meshes gets two twins,
//! children drawing a copy of the mesh cut down to the blade in a
//! [`GlowMaterial`] (`weapon_glow.wesl`): the shell over the steel and the
//! halo round it. The copy is made once per model; its vertices carry
//! where on the blade they are, so one material fits every weapon. While
//! the tip moves fast enough, its trail is drawn by the effects' ribbons
//! like a swing's wake (ADR 0144), in the glow's colours, sized by the
//! blade. Two draws a weapon mesh, one shared effects mesh, and nothing
//! allocated in steady play.
//!
//! Which glow a fighter wears comes with its look (`appearance::Spec`); the
//! player's own may be tried on with `?glow=<id>[,<id>]` on the page or
//! `--glow` in the VFX lab ([`Trying`]). A unit in shadow (the Veil, a
//! mirror) or hidden shows none. Presentation only: no combat rules.
use std::collections::HashMap;

use arena_sim::classes::Class;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    material::{descriptor::RenderPipelineDescriptor, specialize::SpecializedMeshPipelineError},
    mesh::{Indices, MeshTag, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, Face, ShaderType},
    shader::ShaderRef,
};

use crate::{
    Practice,
    appearance::Desired,
    held_weapon::{Hand, HeldWeapon},
    spell_vfx::{
        blades::LONGEST,
        fx::{Edge, hash},
        glows::Glow,
        registry::Registry,
    },
};

/// Edges a trail keeps, and the least time between two (s), as a swing's.
const EDGES: usize = 24;
const APART: f32 = 1.0 / 90.0;
/// Bands up the blade the cutting edge is measured in.
const BANDS: usize = 32;
/// Weapons whose trails are drawn in one frame; the effects' wakes hold a
/// few emitters each.
pub(crate) const TRAILS: usize = 16;

/// The glows the player tries on: by hand (right, left), from the page's
/// `?glow=` or the VFX lab's `--glow`. They win over the look's own.
#[derive(Resource, Default, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Trying(pub [Option<String>; 2]);

impl Trying {
    /// `id` on both hands, or `right,left`.
    pub(crate) fn parse(text: &str) -> Self {
        let mut ids = text
            .split(',')
            .map(str::trim)
            .map(|id| (!id.is_empty()).then(|| id.to_owned()));
        let right = ids.next().flatten();
        let left = match ids.next() {
            Some(left) => left,
            None => right.clone(),
        };
        Self([right, left])
    }
}

/// How a [`GlowMaterial`] shines (`weapon_glow.wesl`'s `Glow`); colours
/// linear.
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct GlowUniform {
    core: Vec4,
    glow: Vec4,
    light: Vec4,
    moves: Vec4,
    mode: Vec4,
}

impl GlowUniform {
    fn of(glow: &Glow, halo: bool) -> Self {
        let [core, light, _] = glow.colors;
        Self {
            core: core.extend(glow.edge),
            glow: light.extend(glow.body),
            light: Vec4::new(glow.rim, glow.halo, glow.halo_width, glow.cover),
            moves: Vec4::new(glow.pulse[0], glow.pulse[1], glow.flow, glow.torn),
            mode: Vec4::new(f32::from(u8::from(halo)), 0.0, 0.0, 0.0),
        }
    }
}

/// One glow's shell or halo.
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct GlowMaterial {
    #[uniform(0)]
    look: GlowUniform,
}

const SHADER: &str = "embedded://arena_client/weapon_glow.wesl";

impl Material for GlowMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    /// Light that adds, covering a little of what is behind it.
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
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let vertex = layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            Mesh::ATTRIBUTE_UV_1.at_shader_location(3),
        ])?;
        descriptor.vertex.buffers = vec![vertex];
        // Only its near side: the far one would double it.
        descriptor.primitive.cull_mode = Some(Face::Back);
        Ok(())
    }
}

pub(crate) struct WeaponGlowPlugin;

impl Plugin for WeaponGlowPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "weapon_glow.wesl");
        app.add_plugins(MaterialPlugin::<GlowMaterial>::default())
            .init_resource::<Trying>()
            .init_resource::<Glows>()
            .add_systems(Startup, ask);
    }
}

/// The glows the page (or the environment, natively) asks to try on.
fn ask(mut trying: ResMut<Trying>) {
    if let Some(text) = crate::platform::glow_request() {
        *trying = Trying::parse(&text);
    }
}

/// The glow materials and blade meshes made so far: each glow's shell and
/// halo (made again when a reloaded file changes them), and each model
/// mesh's blade.
#[derive(Resource, Default)]
pub(crate) struct Glows {
    materials: HashMap<(u16, bool), (GlowUniform, Handle<GlowMaterial>)>,
    blades: HashMap<(AssetId<Mesh>, [u32; 2]), Handle<Mesh>>,
}

impl Glows {
    fn material(
        &mut self,
        index: u16,
        glow: &Glow,
        halo: bool,
        made: &mut Assets<GlowMaterial>,
    ) -> Handle<GlowMaterial> {
        let look = GlowUniform::of(glow, halo);
        match self.materials.get(&(index, halo)) {
            Some((was, handle)) if *was == look => handle.clone(),
            Some((_, handle)) => {
                if let Some(mut material) = made.get_mut(handle) {
                    material.look = look;
                }
                let handle = handle.clone();
                self.materials.insert((index, halo), (look, handle.clone()));
                handle
            }
            None => {
                let handle = made.add(GlowMaterial { look });
                self.materials.insert((index, halo), (look, handle.clone()));
                handle
            }
        }
    }
}

/// On a held weapon that wears a glow: which, its twins, and its trail.
#[derive(Component, Debug)]
pub(crate) struct Glowing {
    glow: u16,
    /// Its blade (m up the model) and the seed its twins breathe by.
    blade: [f32; 2],
    seed: u32,
    twins: Vec<Entity>,
    dressed: bool,
    trail: Trail,
}

/// A twin drawing a weapon mesh's blade in a [`GlowMaterial`].
#[derive(Component)]
pub(crate) struct GlowTwin;

/// The glow `actor` wears in `side`'s hand: the one tried on (the player's
/// own) or its look's, by index into the registry's glows.
fn wanted(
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

/// Gives each held weapon the glow its fighter wears: twins on its meshes
/// once its model has spawned, none when it wears none.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn dress(
    mut commands: Commands,
    trying: Res<Trying>,
    desired: Res<Desired>,
    practice: Res<Practice>,
    mut glows: ResMut<Glows>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: ResMut<Assets<GlowMaterial>>,
    mut weapons: Query<(Entity, &HeldWeapon, Option<&mut Glowing>)>,
    children: Query<&Children>,
    parts: Query<&Mesh3d, With<MeshMaterial3d<StandardMaterial>>>,
    placed: Query<(&Transform, Option<&ChildOf>)>,
) {
    let registry = Registry::embedded();
    for (entity, weapon, glowing) in &mut weapons {
        let wanted = wanted(
            registry,
            &trying,
            &desired,
            &practice,
            weapon.actor(),
            weapon.side(),
        );
        let mut glowing = match (glowing, wanted) {
            (Some(glowing), Some(glow)) if glowing.glow == glow && glowing.dressed => {
                // A reloaded file may have changed how it shines.
                let look = &registry.glows()[usize::from(glow)];
                glows.material(glow, look, false, &mut made);
                glows.material(glow, look, true, &mut made);
                continue;
            }
            (Some(glowing), None) => {
                for &twin in &glowing.twins {
                    commands.entity(twin).try_despawn();
                }
                commands.entity(entity).remove::<Glowing>();
                continue;
            }
            (None, None) => continue,
            (Some(mut glowing), Some(glow)) => {
                for twin in glowing.twins.drain(..) {
                    commands.entity(twin).try_despawn();
                }
                glowing.glow = glow;
                glowing.dressed = false;
                glowing
            }
            (None, Some(glow)) => {
                let Some(blade) = registry.blade(weapon.model()) else {
                    continue;
                };
                let seed = hash(weapon.actor() as u32, weapon.side() as u32 + 0x61_0e);
                commands.entity(entity).insert(Glowing {
                    glow,
                    blade,
                    seed,
                    twins: Vec::new(),
                    dressed: false,
                    trail: Trail::default(),
                });
                // Dressed next frame, once the component is in.
                continue;
            }
        };
        let look = &registry.glows()[usize::from(glowing.glow)];
        let found: Vec<(Entity, Handle<Mesh>)> = children
            .iter_descendants(entity)
            .filter_map(|part| Some((part, parts.get(part).ok()?.0.clone())))
            .collect();
        // Its model has not spawned yet, or its meshes not loaded.
        if found.is_empty() || found.iter().any(|(_, mesh)| meshes.get(mesh).is_none()) {
            continue;
        }
        let shell = glows.material(glowing.glow, look, false, &mut made);
        let halo = glows.material(glowing.glow, look, true, &mut made);
        let bits = glowing.blade.map(f32::to_bits);
        for (part, source) in found {
            let key = (source.id(), bits);
            let blade = match glows.blades.get(&key) {
                Some(blade) => blade.clone(),
                None => {
                    let to_weapon = from_part(part, entity, &placed);
                    let Some(mesh) = meshes
                        .get(&source)
                        .and_then(|mesh| blade_mesh(mesh, to_weapon, glowing.blade))
                    else {
                        continue;
                    };
                    let handle = meshes.add(mesh);
                    glows.blades.insert(key, handle.clone());
                    handle
                }
            };
            for material in [&shell, &halo] {
                let twin = commands
                    .spawn((
                        Name::new("Glow"),
                        GlowTwin,
                        ChildOf(part),
                        Mesh3d(blade.clone()),
                        MeshMaterial3d(material.clone()),
                        MeshTag::new(glowing.seed & 1023),
                        Transform::default(),
                        Visibility::Inherited,
                        NotShadowCaster,
                        NotShadowReceiver,
                        // The halo stands out past the mesh's bounds.
                        NoFrustumCulling,
                    ))
                    .id();
                glowing.twins.push(twin);
            }
        }
        glowing.dressed = true;
    }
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

/// The blade of `mesh` alone, for its glow: the triangles that reach above
/// the guard (`blade`, in metres up the weapon, whose space `to_weapon`
/// takes the mesh to), its normals smoothed over seams so the halo stands
/// out whole, each vertex knowing how far up the blade it is (0 to 1) and
/// how near the cutting edge (0 in the middle, 1 on the edge; the edge is
/// the weapon's ±Z), and the blade's length. `None` for a mesh with no
/// blade.
pub(crate) fn blade_mesh(mesh: &Mesh, to_weapon: Mat4, blade: [f32; 2]) -> Option<Mesh> {
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let normals = mesh
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .and_then(|normals| normals.as_float3());
    let indices: Vec<u32> = match mesh.indices() {
        Some(indices) => indices.iter().map(|i| i as u32).collect(),
        None => (0..positions.len() as u32).collect(),
    };
    let [heel, tip] = blade;
    let length = (tip - heel).max(1e-3);
    let up: Vec<Vec3> = positions
        .iter()
        .map(|p| to_weapon.transform_point3(Vec3::from(*p)))
        .collect();
    let along = |p: Vec3| (p.y - heel) / length;
    let band = |a: f32| ((a.clamp(0.0, 1.0) * BANDS as f32) as usize).min(BANDS - 1);
    // The blade's width in each band.
    let mut widths = [(f32::INFINITY, f32::NEG_INFINITY); BANDS];
    for &p in &up {
        let a = along(p);
        if (0.0..=1.0).contains(&a) {
            let (low, high) = &mut widths[band(a)];
            *low = low.min(p.z);
            *high = high.max(p.z);
        }
    }
    // Normals averaged over every vertex at the same place (to 0.1 mm).
    let place = |p: [f32; 3]| p.map(|x| (x * 10_000.0).round() as i32);
    let mut summed: HashMap<[i32; 3], Vec3> = HashMap::new();
    let mut face_normal = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(positions[triangle[k] as usize]));
        let n = (b - a).cross(c - a);
        for &k in triangle {
            face_normal[k as usize] += n;
        }
    }
    for (k, p) in positions.iter().enumerate() {
        let n = normals.map_or(face_normal[k], |normals| Vec3::from(normals[k]));
        *summed.entry(place(*p)).or_default() += n.normalize_or_zero();
    }
    let mut kept = Vec::new();
    for triangle in indices.as_chunks::<3>().0 {
        let highest = triangle
            .iter()
            .map(|&k| along(up[k as usize]))
            .fold(f32::NEG_INFINITY, f32::max);
        if highest > 0.02 {
            kept.extend_from_slice(triangle);
        }
    }
    if kept.is_empty() {
        return None;
    }
    // Only the vertices kept, renumbered.
    let mut renumbered = vec![u32::MAX; positions.len()];
    let (mut out_positions, mut out_normals, mut out_blade) = (Vec::new(), Vec::new(), Vec::new());
    for k in &mut kept {
        let old = *k as usize;
        if renumbered[old] == u32::MAX {
            renumbered[old] = out_positions.len() as u32;
            let p = up[old];
            let a = along(p);
            let (low, high) = widths[band(a)];
            let edge = if high > low {
                ((p.z - (low + high) * 0.5).abs() / ((high - low) * 0.5)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            out_positions.push(positions[old]);
            let n = summed[&place(positions[old])].normalize_or(Vec3::Y);
            out_normals.push(n.to_array());
            out_blade.push([a.clamp(-0.1, 1.0), edge]);
        }
        *k = renumbered[old];
    }
    let sizes = vec![[length, 0.0]; out_positions.len()];
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, out_positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, out_normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, out_blade)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, sizes)
        .with_inserted_indices(Indices::U32(kept)),
    )
}

/// Where a glowing blade has been while it moved, the oldest first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Trail {
    edges: [Edge; EDGES],
    len: usize,
    /// The blade's guard and tip last frame.
    last: Option<(Vec3, Vec3)>,
}

impl Trail {
    pub(crate) fn edges(&self) -> &[Edge] {
        &self.edges[..self.len]
    }

    /// `dt` later, the blade's guard and tip being `at` (`None`: not
    /// shown). A new edge is kept only while the tip moves at least
    /// `speed` m/s, so a blade held still leaves nothing.
    pub(crate) fn step(&mut self, dt: f32, at: Option<(Vec3, Vec3)>, speed: f32) {
        for edge in &mut self.edges[..self.len] {
            edge.age += dt;
        }
        let gone = self.edges[..self.len]
            .iter()
            .take_while(|edge| edge.age > LONGEST)
            .count();
        if gone > 0 {
            self.edges.copy_within(gone..self.len, 0);
            self.len -= gone;
        }
        let Some((heel, tip)) = at else {
            *self = Self::default();
            return;
        };
        let last = self.last.replace((heel, tip));
        let Some((last_heel, last_tip)) = last else {
            return;
        };
        if dt <= 0.0 || tip.distance(last_tip) < speed * dt {
            return;
        }
        // It starts moving: the trail begins where the blade was.
        let newest = self.len.checked_sub(1).map(|n| self.edges[n]);
        if newest.is_none_or(|edge| edge.age > dt * 1.5) {
            self.push(Edge {
                heel: last_heel,
                tip: last_tip,
                age: dt,
            });
        }
        // The newest edge is the blade itself; it stays when it is far
        // enough in time from the one before.
        let moves = self.len >= 2 && self.edges[self.len - 2].age < APART;
        if !moves {
            self.push(Edge::default());
        }
        self.edges[self.len - 1] = Edge {
            heel,
            tip,
            age: 0.0,
        };
    }

    fn push(&mut self, edge: Edge) {
        if self.len == EDGES {
            self.edges.copy_within(1.., 0);
            self.len -= 1;
        }
        self.edges[self.len] = edge;
        self.len += 1;
    }
}

/// One glowing blade's trail this frame, for the effects to draw.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlowWake {
    pub actor: usize,
    pub glow: u16,
    pub seed: u32,
    /// The blade's length (m): the trail's emitters are sized in it.
    pub scale: f32,
    pub trail: Trail,
}

/// Follows each glowing blade as this frame draws it: its twins hidden
/// while its fighter is in shadow or hidden, its trail stepped and handed
/// to the effects.
pub(crate) fn follow(
    time: Res<Time>,
    mut practice: ResMut<Practice>,
    mut weapons: Query<(&HeldWeapon, &mut Glowing, &GlobalTransform)>,
    mut twins: Query<&mut Visibility, With<GlowTwin>>,
) {
    let registry = Registry::embedded();
    let practice = &mut *practice;
    practice.vfx.glow_wakes.clear();
    for (weapon, mut glowing, at) in &mut weapons {
        let actor = weapon.actor();
        let shown = practice.shows(actor) && crate::shade::look(practice, actor).is_none();
        let wanted = if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        for &twin in &glowing.twins {
            if let Ok(mut visibility) = twins.get_mut(twin) {
                visibility.set_if_neq(wanted);
            }
        }
        let Some(glow) = registry.glows().get(usize::from(glowing.glow)) else {
            continue;
        };
        let [heel, tip] = glowing.blade;
        let blade = shown.then(|| {
            (
                at.transform_point(Vec3::Y * heel),
                at.transform_point(Vec3::Y * tip),
            )
        });
        let has_trail = !glow.trail.is_empty();
        let speed = glow.trail_speed;
        glowing
            .trail
            .step(time.delta_secs(), blade.filter(|_| has_trail), speed);
        if glowing.trail.len >= 2 && practice.vfx.glow_wakes.len() < TRAILS {
            practice.vfx.glow_wakes.push(GlowWake {
                actor,
                glow: glowing.glow,
                seed: glowing.seed,
                scale: tip - heel,
                trail: glowing.trail,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sword along +Y: a grip below 0.1 m, a blade 0.1 to 0.5 m, 4 cm
    /// wide (±Z) and 1 cm thick (±X): two boxes.
    fn sword() -> Mesh {
        // A primitive's mesh is centred on the origin.
        let boxed = |low: Vec3, high: Vec3| {
            Mesh::from(Cuboid::from_corners(low, high)).translated_by((low + high) * 0.5)
        };
        let mut grip = boxed(Vec3::new(-0.01, -0.1, -0.01), Vec3::new(0.01, 0.1, 0.01));
        grip.merge(&boxed(
            Vec3::new(-0.005, 0.1, -0.02),
            Vec3::new(0.005, 0.5, 0.02),
        ))
        .unwrap();
        grip
    }

    #[test]
    fn the_blade_mesh_is_the_blade_alone_and_knows_where_on_it_each_vertex_is() {
        let mesh = blade_mesh(&sword(), Mat4::IDENTITY, [0.1, 0.5]).unwrap();
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        let positions = positions.as_float3().unwrap();
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(blade)) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("no blade coordinates");
        };
        // The grip is gone: nothing below the guard but the blade's own
        // foot.
        assert!(positions.iter().all(|p| p[1] >= 0.1 - 1e-5));
        for (p, [along, edge]) in positions.iter().zip(blade) {
            assert!((along - (p[1] - 0.1) / 0.4).abs() < 1e-4, "{p:?}");
            // ±2 cm is the edge, the middle is 0.
            assert!((edge - p[2].abs() / 0.02).abs() < 1e-4, "{p:?} {edge}");
        }
        // Smoothed: every normal whole, and one per place.
        let normals = mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap();
        let normals = normals.as_float3().unwrap();
        for (p, n) in positions.iter().zip(normals) {
            assert!((Vec3::from(*n).length() - 1.0).abs() < 1e-4);
            for (q, m) in positions.iter().zip(normals) {
                if p == q {
                    assert_eq!(n, m);
                }
            }
        }
        // Its length, for every vertex.
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(sizes)) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            panic!("no length");
        };
        assert!(sizes.iter().all(|size| (size[0] - 0.4).abs() < 1e-6));
        // Measured in the weapon's space: a mesh hung 0.2 m lower has its
        // blade 0.2 m further up its own axis.
        let lowered = Mat4::from_translation(Vec3::Y * -0.2);
        let mesh = blade_mesh(&sword(), lowered, [0.1, 0.5]).unwrap();
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(blade)) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("no blade coordinates");
        };
        for (p, [along, _]) in positions.as_float3().unwrap().iter().zip(blade) {
            let wanted = ((p[1] - 0.2 - 0.1) / 0.4).clamp(-0.1, 1.0);
            assert!((along - wanted).abs() < 1e-4, "{p:?} {along}");
        }
        // A mesh with no blade above the guard has none.
        assert!(blade_mesh(&sword(), Mat4::IDENTITY, [0.6, 0.9]).is_none());
    }

    fn at(x: f32) -> Option<(Vec3, Vec3)> {
        Some((Vec3::X * x, Vec3::new(x, 0.3, 0.0)))
    }

    #[test]
    fn a_blade_held_still_leaves_no_trail_and_a_moving_one_does_until_it_fades() {
        let mut trail = Trail::default();
        for _ in 0..30 {
            trail.step(0.016, at(0.0), 2.0);
        }
        assert!(trail.edges().is_empty());
        // Slower than 2 m/s: still nothing.
        for k in 0..10 {
            trail.step(0.016, at(k as f32 * 0.016), 2.0);
        }
        assert!(trail.edges().is_empty());
        // Faster: it begins where the blade was.
        let start = 9.0 * 0.016;
        for k in 1..=20 {
            trail.step(0.016, at(start + k as f32 * 0.1), 2.0);
        }
        let edges = trail.edges();
        assert!(edges.len() >= 2 && edges.len() <= EDGES);
        assert_eq!(edges.last().unwrap().age, 0.0);
        assert!((edges.last().unwrap().tip.x - (start + 2.0)).abs() < 1e-5);
        assert!(edges.windows(2).all(|pair| pair[0].age >= pair[1].age));
        // It stops: the trail stays where it was and is gone once old.
        let stopped = start + 2.0;
        for _ in 0..10 {
            trail.step(0.016, at(stopped), 2.0);
        }
        assert!(
            trail
                .edges()
                .iter()
                .all(|edge| edge.tip.x <= stopped + 1e-5)
        );
        trail.step(LONGEST, at(stopped), 2.0);
        assert!(trail.edges().is_empty());
        // Hidden, it forgets everything.
        trail.step(0.016, at(5.0), 2.0);
        trail.step(0.016, at(6.0), 2.0);
        assert!(!trail.edges().is_empty());
        trail.step(0.016, None, 2.0);
        assert_eq!(trail, Trail::default());
    }

    #[test]
    fn a_fighter_wears_the_glow_its_class_wears_and_trying_one_on_wins() {
        let registry = Registry::embedded();
        let mut practice = Practice::new(&arena_map::colosseum(), 1);
        let layout = arena_map::colosseum().layout;
        let blade = Class::from_id("nightblade").unwrap();
        let sword = Class::from_id("gladiator").unwrap();
        practice.arena = arena_sim::arena::Arena::seated(layout, &[blade, sword]).unwrap();
        let spec = crate::appearance::Spec::parse(
            r#"{"kit":{"id":"k","path":"characters/k.glb","sole":0.0,"top":1.8,"ancestry":"human","body":"male"},"parts":[],
                "materials":[],"morph":null,
                "glows":{"nightblade.main":"glow-crimson-oath","nightblade.off":"glow-rime-whisper",
                         "gladiator.main":"glow-hollow-star"}}"#,
        )
        .unwrap();
        let mut desired = Desired::default();
        desired.set_roster([Some(spec.clone()), Some(spec)]);
        let none = Trying::default();
        let named = |id: &str| registry.glow_named(id);
        // Each fighter's own class picks from the same worn list.
        assert_eq!(
            wanted(registry, &none, &desired, &practice, 0, Hand::Right),
            named("glow-crimson-oath")
        );
        assert_eq!(
            wanted(registry, &none, &desired, &practice, 0, Hand::Left),
            named("glow-rime-whisper")
        );
        assert_eq!(
            wanted(registry, &none, &desired, &practice, 1, Hand::Right),
            named("glow-hollow-star")
        );
        assert_eq!(
            wanted(registry, &none, &desired, &practice, 1, Hand::Left),
            None
        );
        // `?glow=` overrides the player's own, and only theirs.
        let trying = Trying::parse("glow-ember-temper");
        assert_eq!(
            wanted(registry, &trying, &desired, &practice, 0, Hand::Right),
            named("glow-ember-temper")
        );
        assert_eq!(
            wanted(registry, &trying, &desired, &practice, 1, Hand::Right),
            named("glow-hollow-star")
        );
    }

    #[test]
    fn a_glow_tried_on_names_both_hands_or_each() {
        let both = Trying::parse("glow-crimson-oath");
        assert_eq!(both.0[0].as_deref(), Some("glow-crimson-oath"));
        assert_eq!(both.0[1].as_deref(), Some("glow-crimson-oath"));
        let each = Trying::parse("glow-crimson-oath, glow-rime-whisper");
        assert_eq!(each.0[1].as_deref(), Some("glow-rime-whisper"));
        let right = Trying::parse("glow-crimson-oath,");
        assert_eq!(right.0[1], None);
        assert_eq!(Trying::parse(""), Trying::default());
    }

    #[test]
    fn the_shipped_glows_fit_every_held_weapon_and_the_player_may_try_them() {
        let registry = Registry::embedded();
        assert!(registry.glows().len() >= 4);
        let desired = Desired::default();
        let practice = Practice::new(&arena_map::colosseum(), 1);
        for (index, glow) in registry.glows().iter().enumerate() {
            assert_eq!(registry.glow_named(&glow.id), Some(index as u16));
            let trying = Trying::parse(&glow.id);
            for side in [Hand::Right, Hand::Left] {
                assert_eq!(
                    wanted(registry, &trying, &desired, &practice, 0, side),
                    Some(index as u16)
                );
                // Another fighter does not wear what the player tries on.
                assert_eq!(
                    wanted(registry, &trying, &desired, &practice, 1, side),
                    None
                );
            }
        }
        assert_eq!(registry.glow_named("glow-nobody-has"), None);
        // The economy's catalogue (ADR 0150) owns exactly the glows the
        // registry draws, by the same ids.
        let catalogue: serde_json::Value =
            serde_json::from_str(include_str!("../../arena-world/src/economy/catalogue.json"))
                .unwrap();
        let mut owned: Vec<&str> = catalogue["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["kind"] == "weapon_glow")
            .map(|item| item["id"].as_str().unwrap())
            .collect();
        owned.sort_unstable();
        let drawn: Vec<&str> = registry
            .glows()
            .iter()
            .map(|glow| glow.id.as_str())
            .collect();
        assert_eq!(owned, drawn);
        for class in arena_sim::classes::Class::ALL {
            for model in [registry.weapon(class), registry.weapon_left(class)]
                .into_iter()
                .flatten()
            {
                let [heel, tip] = registry.blade(model).unwrap();
                assert!(tip - heel > 0.1, "{model}");
            }
        }
    }
}
