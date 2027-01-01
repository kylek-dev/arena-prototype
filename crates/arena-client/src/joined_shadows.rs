//! Scenery that stands still casts its shadow a street corner at a time
//! ([ADR 0233](../../../docs/decisions/0233-a-leaner-frame.md)). The shadow
//! maps draw every caster once for each cascade it falls in, and in the
//! browser each draw costs the page's only thread, though the card hardly
//! notices it. So once the scenery stands, the casters near each other are
//! joined into one mesh of positions alone, which only the key light sees
//! (`arena_scene::models::SHADOW_LAYER`), and stop casting themselves.
//!
//! The joined mesh has the same triangles in the same places, so the shadows
//! are the same. What can change stays as it was: a mesh with holes cut by
//! its texture, one that casts only near the camera
//! ([`shadow_casters`](crate::shadow_casters)), one that fades out within
//! the shadows' reach, a large one (its draw is worth its while) and a model
//! animated by skins. Should a joined mesh move, hide, go or look different
//! after all, its group comes apart in that frame and it casts for itself
//! from then on.
//!
//! Joining waits until nothing was added for a while and then takes one
//! group a frame, so it is not on the loading screens' way; a group's own
//! meshes go on casting until the joined one is surely drawn.
use std::collections::{BTreeMap, HashMap, VecDeque};

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{RenderLayers, VisibilityRange, VisibilitySystems},
    light::NotShadowCaster,
    math::Affine3A,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
    render::render_resource::Face,
};

use crate::{
    arena_scene::models::SHADOW_LAYER,
    hub::Plaza,
    shadow_casters::{Join, LargeCaster, Settings, Sorted},
    venue::VenueEntity,
};

pub(crate) struct JoinedShadowsPlugin;

impl Plugin for JoinedShadowsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Joiner>().add_systems(
            PostUpdate,
            (part, join)
                .chain()
                .after(crate::shadow_casters::sort)
                .after(VisibilitySystems::VisibilityPropagate)
                .before(VisibilitySystems::CheckVisibility),
        );
    }
}

/// Which scenery a mesh belongs to: what is joined goes and hides with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Hub,
    Venue,
}

/// What may be joined: the same place, the same corner of it, the same faces
/// culled, and drawn as far away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Corner {
    place: Place,
    culls: u8,
    /// Whole metres, `i32::MAX` for no end.
    reach: i32,
    at: [i32; 2],
}

/// A mesh whose shadow a joined mesh casts, or soon will.
#[derive(Component)]
struct JoinedInto {
    shadow: Entity,
    at: Affine3A,
    mesh: AssetId<Mesh>,
    material: AssetId<StandardMaterial>,
}

/// A mesh that changed while joined: it casts for itself.
#[derive(Component)]
struct Alone;

/// A joined mesh and what it stands for.
#[derive(Component)]
struct Joined {
    members: Vec<Entity>,
    /// Seconds until the members stop casting; `None` once they have.
    overlap: Option<f32>,
}

#[derive(Resource, Default)]
struct Joiner {
    /// Seconds since the last caster was added, while some wait.
    quiet: Option<f32>,
    groups: VecDeque<(Corner, Vec<Entity>)>,
    /// A material for each way of culling.
    materials: HashMap<u8, Handle<StandardMaterial>>,
}

fn culls(face: Option<Face>) -> u8 {
    match face {
        None => 0,
        Some(Face::Front) => 1,
        Some(Face::Back) => 2,
    }
}

fn face(culls: u8) -> Option<Face> {
    match culls {
        0 => None,
        1 => Some(Face::Front),
        _ => Some(Face::Back),
    }
}

/// A mesh's vertices, when they are plain and still in the main world.
fn positions(mesh: &Mesh) -> Option<&[[f32; 3]]> {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList
        || mesh.try_has_morph_targets().unwrap_or(true)
    {
        return None;
    }
    match mesh.try_attribute(Mesh::ATTRIBUTE_POSITION) {
        Ok(VertexAttributeValues::Float32x3(positions)) => Some(positions),
        _ => None,
    }
}

/// The corner a caster is joined in, if it may be.
fn corner(
    join: &Join,
    place: Place,
    mesh: &Mesh,
    material: &StandardMaterial,
    range: Option<&VisibilityRange>,
    at: Vec3,
) -> Option<Corner> {
    if positions(mesh)?.len() > join.most_vertices
        || material.alpha_mode != AlphaMode::Opaque
        || material.depth_bias != 0.0
    {
        return None;
    }
    let reach = match range {
        None => i32::MAX,
        Some(range) if range.start_margin.end > 0.0 || range.end_margin.start < join.fades_past => {
            return None;
        }
        Some(range) => range.end_margin.end as i32,
    };
    let cell = |along: f32| (along / join.corner).floor() as i32;
    Some(Corner {
        place,
        culls: culls(material.cull_mode),
        reach,
        at: [cell(at.x), cell(at.z)],
    })
}

/// The meshes as one, around `middle`.
fn joined<'a>(meshes: impl Iterator<Item = (&'a Mesh, Affine3A)>, middle: Vec3) -> Option<Mesh> {
    let mut all = Vec::<[f32; 3]>::new();
    let mut order = Vec::<u32>::new();
    for (mesh, place) in meshes {
        let first = all.len() as u32;
        let points = positions(mesh)?;
        all.extend(
            points
                .iter()
                .map(|&point| (place.transform_point3(Vec3::from(point)) - middle).to_array()),
        );
        match mesh.try_indices() {
            Ok(Indices::U16(indices)) => order.extend(indices.iter().map(|&i| first + i as u32)),
            Ok(Indices::U32(indices)) => order.extend(indices.iter().map(|&i| first + i)),
            Err(_) => order.extend(first..first + points.len() as u32),
        }
    }
    let indices = if all.len() <= usize::from(u16::MAX) {
        Indices::U16(order.into_iter().map(|i| i as u16).collect())
    } else {
        Indices::U32(order)
    };
    Some(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            // Bevy finds its bounds on the way to the card.
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, all)
        .with_inserted_indices(indices),
    )
}

type Caster = (With<LargeCaster>, Without<JoinedInto>, Without<Alone>);

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn join(
    mut commands: Commands,
    time: Res<Time>,
    mut joiner: ResMut<Joiner>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    added: Query<(), Added<LargeCaster>>,
    casters: Query<
        (
            Entity,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            &GlobalTransform,
            Option<&VisibilityRange>,
            Option<&RenderLayers>,
        ),
        (Caster, Without<NotShadowCaster>),
    >,
    parents: Query<&ChildOf>,
    hub: Query<(), With<Plaza>>,
    venue: Query<(), With<VenueEntity>>,
    mut standing: Query<&mut Joined>,
) {
    let settings = Settings::get().join;
    for mut joined in &mut standing {
        let Some(left) = joined.overlap else { continue };
        let left = left - time.delta_secs();
        joined.overlap = (left > 0.0).then_some(left);
        if left <= 0.0 {
            for &member in &joined.members {
                commands.entity(member).try_insert(NotShadowCaster);
            }
        }
    }
    if !added.is_empty() {
        joiner.quiet = Some(0.0);
        return;
    }
    if let Some(quiet) = joiner.quiet {
        let quiet = quiet + time.delta_secs();
        joiner.quiet = Some(quiet);
        if quiet < settings.after_seconds {
            return;
        }
        // The loading screen holds some back still (`pipeline_pacing`).
        let drawn = [RenderLayers::default(), RenderLayers::layer(SHADOW_LAYER)];
        if casters
            .iter()
            .any(|(.., layers)| layers.is_some_and(|layers| !drawn.contains(layers)))
        {
            return;
        }
        joiner.quiet = None;
        let mut groups = BTreeMap::<Corner, Vec<Entity>>::new();
        for (entity, mesh, material, transform, range, _) in &casters {
            let family = || std::iter::once(entity).chain(parents.iter_ancestors(entity));
            let place = if family().any(|entity| hub.contains(entity)) {
                Place::Hub
            } else if family().any(|entity| venue.contains(entity)) {
                Place::Venue
            } else {
                continue;
            };
            if let (Some(mesh), Some(material)) = (meshes.get(mesh), materials.get(material))
                && let Some(corner) = corner(
                    &settings,
                    place,
                    mesh,
                    material,
                    range,
                    transform.translation(),
                )
            {
                groups.entry(corner).or_default().push(entity);
            }
        }
        joiner.groups = groups
            .into_iter()
            .filter(|(_, members)| members.len() > 1)
            .collect();
    }
    let Some((corner, members)) = joiner.groups.pop_front() else {
        return;
    };
    // What went in the meantime is left out.
    let found: Vec<_> = members
        .iter()
        .filter_map(|&member| casters.get(member).ok())
        .filter_map(|(entity, mesh, material, transform, ..)| {
            let into = (transform.affine(), mesh.id(), material.id());
            Some((entity, meshes.get(mesh)?, into))
        })
        .collect();
    if found.len() < 2 {
        return;
    }
    let middle = found
        .iter()
        .map(|(_, _, (at, ..))| Vec3::from(at.translation))
        .sum::<Vec3>()
        / found.len() as f32;
    let Some(mesh) = joined(found.iter().map(|(_, mesh, (at, ..))| (*mesh, *at)), middle) else {
        return;
    };
    let members: Vec<_> = found
        .into_iter()
        .map(|(entity, _, into)| (entity, into))
        .collect();
    let material = joiner
        .materials
        .entry(corner.culls)
        .or_insert_with(|| {
            materials.add(StandardMaterial {
                cull_mode: face(corner.culls),
                double_sided: corner.culls == 0,
                ..default()
            })
        })
        .clone();
    let mut shadow = commands.spawn((
        Name::new("Joined shadows"),
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(material),
        Transform::from_translation(middle),
        RenderLayers::layer(SHADOW_LAYER),
        // Not itself to be sorted, and joined again.
        Sorted,
        Joined {
            members: members.iter().map(|(member, _)| *member).collect(),
            overlap: Some(settings.overlap_seconds),
        },
    ));
    match corner.place {
        Place::Hub => shadow.insert(Plaza),
        Place::Venue => shadow.insert(VenueEntity),
    };
    if corner.reach != i32::MAX {
        // To the far side of its corner, so none of it ends sooner.
        let reach = corner.reach as f32 + 1.0 + settings.corner;
        shadow.insert(VisibilityRange {
            start_margin: 0.0..0.0,
            end_margin: reach..reach,
            use_aabb: true,
        });
    }
    let shadow = shadow.id();
    for (member, (at, mesh, material)) in members {
        commands.entity(member).try_insert(JoinedInto {
            shadow,
            at,
            mesh,
            material,
        });
    }
}

/// Takes a group apart as soon as one of it is not as it was.
#[allow(clippy::type_complexity)]
fn part(
    mut commands: Commands,
    mut joiner: ResMut<Joiner>,
    changed: Query<
        (
            Entity,
            &JoinedInto,
            &GlobalTransform,
            &InheritedVisibility,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
        ),
        Or<(
            Changed<GlobalTransform>,
            Changed<InheritedVisibility>,
            Changed<Mesh3d>,
            Changed<MeshMaterial3d<StandardMaterial>>,
        )>,
    >,
    mut gone: RemovedComponents<JoinedInto>,
    groups: Query<(Entity, &Joined, &InheritedVisibility)>,
) {
    let mut parting = Vec::<(Entity, Option<Entity>)>::new();
    for (entity, into, place, visible, mesh, material) in &changed {
        // Hidden and shown together with the rest of its scenery is no change.
        let same = into.at == place.affine()
            && into.mesh == mesh.id()
            && into.material == material.id()
            && groups
                .get(into.shadow)
                .is_ok_and(|(_, _, shown)| shown.get() == visible.get());
        if !same {
            parting.push((into.shadow, Some(entity)));
        }
    }
    for member in gone.read() {
        for (shadow, joined, _) in &groups {
            if joined.members.contains(&member) {
                parting.push((shadow, None));
            }
        }
    }
    for (shadow, odd) in parting {
        if let Ok((_, joined, _)) = groups.get(shadow) {
            for &member in &joined.members {
                commands
                    .entity(member)
                    .try_remove::<(JoinedInto, NotShadowCaster)>();
            }
            commands.entity(shadow).try_despawn();
        }
        if let Some(odd) = odd {
            commands.entity(odd).try_insert(Alone);
        }
        // The others may join again.
        joiner.quiet = Some(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::visibility::VisibilityPlugin;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TransformPlugin,
            VisibilityPlugin,
            crate::shadow_casters::ShadowCastersPlugin,
            JoinedShadowsPlugin,
        ))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(100),
        ));
        app
    }

    fn block(app: &mut App, at: Vec3, material: StandardMaterial) -> Entity {
        let world = app.world_mut();
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::from_length(4.0));
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(material);
        world
            .spawn((
                VenueEntity,
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.3)),
            ))
            .id()
    }

    fn run(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 10.0) as u32 {
            app.update();
        }
    }

    fn shadows(app: &mut App) -> Vec<Entity> {
        let world = app.world_mut();
        world
            .query_filtered::<Entity, With<Joined>>()
            .iter(world)
            .collect()
    }

    fn casts(app: &App, entity: Entity) -> bool {
        !app.world().entity(entity).contains::<NotShadowCaster>()
    }

    /// Every triangle of a mesh where it stands, to a tenth of a millimetre.
    fn triangles(app: &App, entity: Entity) -> Vec<[IVec3; 3]> {
        let world = app.world();
        let mesh = world.get::<Mesh3d>(entity).unwrap();
        let mesh = world.resource::<Assets<Mesh>>().get(mesh).unwrap();
        let place = world.get::<GlobalTransform>(entity).unwrap();
        let points = positions(mesh).unwrap();
        let order: Vec<usize> = mesh.indices().unwrap().iter().collect();
        let point = |i: usize| {
            let point = place.transform_point(Vec3::from(points[i]));
            (point * 1e4).round().as_ivec3()
        };
        order
            .chunks(3)
            .map(|t| [point(t[0]), point(t[1]), point(t[2])])
            .collect()
    }

    #[test]
    fn neighbours_cast_one_shadow_of_the_same_triangles() {
        let mut app = app();
        let members = [2.0, 7.0].map(|x| {
            block(
                &mut app,
                Vec3::new(x, 1.0, 3.0),
                StandardMaterial::default(),
            )
        });
        let far = block(
            &mut app,
            Vec3::new(60.0, 1.0, 3.0),
            StandardMaterial::default(),
        );
        run(&mut app, 1.5);
        let joined = shadows(&mut app);
        assert_eq!(joined.len(), 1);
        assert!(casts(&app, members[0]), "until the joined one is drawn");
        run(&mut app, 2.0);
        assert!(!casts(&app, members[0]) && !casts(&app, members[1]));
        assert!(casts(&app, far), "nothing stands near it");
        let apart: Vec<_> = members
            .iter()
            .flat_map(|&member| triangles(&app, member))
            .collect();
        let close = |a: &[IVec3; 3], b: &[IVec3; 3]| {
            a.iter()
                .zip(b)
                .all(|(a, b)| (*a - *b).abs().max_element() <= 1)
        };
        let together = triangles(&app, joined[0]);
        assert_eq!(together.len(), apart.len());
        for triangle in &apart {
            assert!(together.iter().any(|other| close(triangle, other)));
        }
        // Only the key light sees it.
        let layers = app.world().get::<RenderLayers>(joined[0]).unwrap();
        assert!(!layers.intersects(&RenderLayers::default()));
        assert!(layers.intersects(&crate::arena_scene::models::key_layers()));
    }

    #[test]
    fn what_moves_hides_or_goes_casts_for_itself() {
        for change in 0..3 {
            let mut app = app();
            let members = [1.0, 6.0, 11.0].map(|x| {
                block(
                    &mut app,
                    Vec3::new(x, 1.0, 3.0),
                    StandardMaterial::default(),
                )
            });
            run(&mut app, 4.0);
            assert_eq!(shadows(&mut app).len(), 1);
            let world = app.world_mut();
            match change {
                0 => {
                    world
                        .get_mut::<Transform>(members[0])
                        .unwrap()
                        .translation
                        .y = 2.0
                }
                1 => *world.get_mut::<Visibility>(members[0]).unwrap() = Visibility::Hidden,
                _ => drop(world.despawn(members[0])),
            }
            app.update();
            assert!(shadows(&mut app).is_empty(), "{change}");
            assert!(casts(&app, members[1]), "{change}");
            run(&mut app, 4.0);
            // The other two join again; the odd one stays out.
            assert_eq!(shadows(&mut app).len(), 1, "{change}");
            assert!(!casts(&app, members[1]), "{change}");
            if change < 2 {
                assert!(casts(&app, members[0]), "{change}");
            }
        }
    }

    #[test]
    fn a_hidden_place_keeps_its_joined_shadows() {
        let mut app = app();
        for x in [2.0, 7.0] {
            block(
                &mut app,
                Vec3::new(x, 1.0, 3.0),
                StandardMaterial::default(),
            );
        }
        run(&mut app, 4.0);
        let joined = shadows(&mut app);
        for shown in [Visibility::Hidden, Visibility::Inherited] {
            let world = app.world_mut();
            for mut visibility in world
                .query_filtered::<&mut Visibility, With<VenueEntity>>()
                .iter_mut(world)
            {
                *visibility = shown;
            }
            run(&mut app, 0.5);
            assert_eq!(shadows(&mut app), joined);
        }
    }

    #[test]
    fn holes_and_nearby_fades_are_left_alone() {
        let settings = Settings::get().join;
        let mesh = Cuboid::from_length(4.0).mesh().build();
        let solid = StandardMaterial::default();
        let of = |material: &StandardMaterial, range: Option<&VisibilityRange>| {
            corner(&settings, Place::Hub, &mesh, material, range, Vec3::ZERO)
        };
        assert!(of(&solid, None).is_some());
        let cut = StandardMaterial {
            alpha_mode: AlphaMode::Mask(0.5),
            ..default()
        };
        assert_eq!(of(&cut, None), None);
        let fade = |from: f32| VisibilityRange {
            start_margin: 0.0..0.0,
            end_margin: from..from + 10.0,
            use_aabb: true,
        };
        assert_eq!(of(&solid, Some(&fade(settings.fades_past - 1.0))), None);
        assert!(of(&solid, Some(&fade(settings.fades_past + 1.0))).is_some());
    }

    /// The arena practice is played in: most of what stands there joins.
    #[test]
    fn the_colosseum_casts_few_shadows() {
        let mut app = app();
        app.init_asset::<Image>();
        let map = arena_map::colosseum();
        let world = app.world_mut();
        world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            world.resource_scope(|world, mut materials: Mut<Assets<StandardMaterial>>| {
                world.resource_scope(|world, mut images: Mut<Assets<Image>>| {
                    let assets = crate::venue::VenueAssets::new(
                        &mut meshes,
                        &mut materials,
                        &mut images,
                        &map,
                    );
                    crate::venue::spawn(&mut world.commands(), &mut meshes, &assets, &map, None);
                });
            });
        });
        world.flush();
        run(&mut app, 0.2);
        let cast = |app: &mut App| {
            let world = app.world_mut();
            world
                .query_filtered::<(), (With<Mesh3d>, Without<NotShadowCaster>)>()
                .iter(world)
                .count()
        };
        let before = cast(&mut app);
        run(&mut app, 20.0);
        let after = cast(&mut app);
        let world = app.world_mut();
        let small = world
            .query_filtered::<(), With<crate::shadow_casters::SmallCaster>>()
            .iter(world)
            .count();
        let groups = world.query::<&Joined>().iter(world).count();
        println!("before {before} after {after} small {small} groups {groups}");
        assert!(after * 2 < before, "{before} {after}");
    }
}
