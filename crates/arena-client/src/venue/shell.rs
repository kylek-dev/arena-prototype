//! A map with plain walls instead of the Colosseum's stands ([ADR 0201]):
//! four walls of their own heights, the starting rooms behind them, water
//! and the pillars, in untextured grey. This is a layout to play and judge
//! before a map gets its art.
//!
//! A wall may be lower than the camera flies, so what stops the camera is an
//! undrawn barrier at the floor's edge, whatever is drawn there.
//!
//! [ADR 0201]: ../../../../docs/decisions/0201-one-map-at-a-time.md
use super::{Collision, Piece, Plan, Surface, blocks, bounds, mm, pillars, subtract};
use crate::arena_scene::Part;
use arena_map::{MapFile, Walls};
use arena_sim::map::Edge;
use bevy::prelude::*;

/// Thickness of a room's side walls, back wall and roof.
const ROOM_WALL: f32 = 0.6;
/// How far water stands over the floor: enough that the two never flicker,
/// too little to see on a fighter's feet.
const WATER_RISE: f32 = 0.02;

pub(super) fn boxes(map: &MapFile, walls: &Walls) -> Vec<Piece> {
    let plan = Plan::new(map);
    let thickness = plan.v.pit_wall_thickness;
    let rooms: Vec<_> = map.layout.rooms.iter().zip(&map.rooms).collect();
    let holes: Vec<_> = rooms
        .iter()
        .map(|(room, look)| {
            let half = mm(room.width) * 0.5;
            let along = (mm(room.offset) - half, mm(room.offset) + half);
            let y = (-0.05, look.ceiling);
            bounds(&plan.edge_box(room.edge, along, (-0.05, mm(room.depth)), y))
        })
        .collect();
    let mut pieces = Vec::new();
    let piece = |transform, surface, collision| Piece {
        transform,
        surface,
        collision,
    };
    let highest = arena_map::HIGHEST_EYE * 2.0;
    // `ring` gives the sides in the edges' order.
    let barrier = plan.ring(0.0, thickness, 0.0, highest);
    for (edge, barrier) in Edge::ALL.into_iter().zip(barrier) {
        let height = walls.height(edge);
        let mut drawn = barrier;
        drawn.scale.y = height;
        drawn.translation.y = height * 0.5;
        for (whole, collision) in [(drawn, Collision::None), (barrier, Collision::Barrier)] {
            let mut parts = vec![whole];
            for hole in &holes {
                parts = parts.into_iter().flat_map(|t| subtract(t, *hole)).collect();
            }
            pieces.extend(
                parts
                    .into_iter()
                    .map(|part| piece(part, Surface::PitWall, collision)),
            );
        }
    }
    let (hx, hz) = (plan.hx, plan.hz);
    let slab = |y: f32, width: f32, height: f32, depth: f32| {
        Transform::from_xyz(0.0, y, 0.0).with_scale(Vec3::new(width, height, depth))
    };
    pieces.push(piece(
        slab(-0.08, hx * 2.0, 0.16, hz * 2.0),
        Surface::ground(map.ground),
        Collision::Floor,
    ));
    let base = plan.v.footprint() * 2.0 + 2.0;
    pieces.push(piece(
        slab(-0.5, hx * 2.0 + base, 0.8, hz * 2.0 + base),
        Surface::Base,
        Collision::Floor,
    ));
    for water in &map.water {
        pieces.push(piece(
            Transform::from_xyz(water.x, WATER_RISE * 0.5, water.z).with_scale(Vec3::new(
                water.width,
                WATER_RISE,
                water.depth,
            )),
            Surface::Water,
            Collision::None,
        ));
    }
    for (room, look) in rooms {
        let half = mm(room.width) * 0.5;
        let (a0, a1) = (mm(room.offset) - half, mm(room.offset) + half);
        let (depth, ceiling) = (mm(room.depth), look.ceiling);
        let b = |along, out, y| plan.edge_box(room.edge, along, out, y);
        pieces.push(piece(
            b((a0, a1), (0.0, depth), (-0.16, 0.0)),
            Surface::RoomFloor,
            Collision::None,
        ));
        let behind = (thickness, depth + ROOM_WALL);
        let whole = (a0 - ROOM_WALL, a1 + ROOM_WALL);
        for (along, out, y) in [
            ((a0 - ROOM_WALL, a0), behind, (0.0, ceiling)),
            ((a1, a1 + ROOM_WALL), behind, (0.0, ceiling)),
            ((a0, a1), (depth, depth + ROOM_WALL), (0.0, ceiling)),
            (whole, behind, (ceiling, ceiling + ROOM_WALL)),
        ] {
            pieces.push(piece(b(along, out, y), Surface::PitWall, Collision::Wall));
        }
    }
    pieces.extend(pillars(map));
    pieces.extend(blocks(map));
    pieces
}

/// Which part of the layout a piece of [`boxes`] belongs to, for a scene's
/// models to take its place.
pub(super) fn part(map: &MapFile, piece: &Piece) -> Part {
    let at = piece.transform.translation;
    match piece.surface {
        Surface::PillarStone | Surface::PillarEdge | Surface::PillarBase => {
            let away = |index: &usize| {
                let centre = map.layout.pillars[*index].center;
                Vec2::new(mm(centre.x), mm(centre.z)).distance_squared(at.xz())
            };
            let nearest = (0..map.layout.pillars.len())
                .min_by(|a, b| away(a).total_cmp(&away(b)))
                .and_then(|index| map.pillars.get(index));
            if nearest.is_some_and(|pillar| pillar.height.is_some()) {
                Part::LowCovers
            } else {
                Part::Pillars
            }
        }
        Surface::Block | Surface::Ledge | Surface::RoundLedge => Part::Blocks,
        Surface::Water => Part::Water,
        Surface::RoomFloor => Part::RoomFloors,
        Surface::PitWall if piece.collision == Collision::Wall => Part::Rooms,
        // The north and south walls own the corners.
        Surface::PitWall if at.z < -mm(map.layout.half_z) => Part::NorthWall,
        Surface::PitWall if at.z > mm(map.layout.half_z) => Part::SouthWall,
        Surface::PitWall if at.x < 0.0 => Part::WestWall,
        Surface::PitWall => Part::EastWall,
        _ => Part::Floor,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{bounds, obstacles};
    use super::*;
    use crate::arena_scene::Scene;
    use bevy::ecs::system::RunSystemOnce;

    fn cathedral() -> MapFile {
        let map = arena_map::built_in("drowned-cathedral").unwrap();
        map.map.clone()
    }

    #[test]
    fn walls_stand_at_their_own_heights_round_a_clear_floor() {
        let map = cathedral();
        let walls = map.walls.unwrap();
        let drawn = boxes(&map, &walls);
        let highest = |inside: fn(Vec3) -> bool| {
            let tops = drawn
                .iter()
                .filter(|p| p.surface == Surface::PitWall && p.collision == Collision::None)
                .map(|p| bounds(&p.transform))
                .filter(|(min, max)| inside((min + max) * 0.5))
                .map(|(_, max)| max.y);
            tops.fold(0.0, f32::max)
        };
        assert_eq!(highest(|p| p.x < -44.0), walls.west);
        assert_eq!(highest(|p| p.x > 44.0), walls.east);
        assert_eq!(highest(|p| p.z < -32.0), walls.north);
        assert_eq!(highest(|p| p.z > 32.0), walls.south);
        // Over the floor there is nothing but pillars and flat water.
        for piece in &drawn {
            let (min, max) = bounds(&piece.transform);
            let over = min.x < 43.9 && max.x > -43.9 && min.z < 31.9 && max.z > -31.9;
            if over && max.y > WATER_RISE {
                assert_eq!(piece.collision, Collision::Pillar, "{piece:?}");
            }
        }
    }

    #[test]
    fn no_two_faces_that_look_the_same_way_share_a_place() {
        let map = cathedral();
        let drawn: Vec<_> = boxes(&map, &map.walls.unwrap())
            .into_iter()
            .filter(|p| p.collision != Collision::Barrier && !p.hexagonal())
            .map(|p| bounds(&p.transform))
            .collect();
        for (i, (amin, amax)) in drawn.iter().enumerate() {
            for (bmin, bmax) in &drawn[i + 1..] {
                for axis in 0..3 {
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let overlap = |k: usize| amax[k].min(bmax[k]) - amin[k].max(bmin[k]) > 0.01;
                    let same = |a: f32, b: f32| (a - b).abs() < 0.005;
                    let flush = same(amin[axis], bmin[axis]) || same(amax[axis], bmax[axis]);
                    assert!(
                        !(flush && overlap(u) && overlap(v)),
                        "{amin}..{amax} and {bmin}..{bmax}"
                    );
                }
            }
        }
    }

    /// What `venue::spawn` puts up for a map with this scene.
    fn spawned(map: &MapFile, scene: &Scene) -> World {
        let (map, scene) = (map.clone(), scene.clone());
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<Image>>();
        world
            .run_system_once(
                move |mut commands: Commands,
                      mut meshes: ResMut<Assets<Mesh>>,
                      mut materials: ResMut<Assets<StandardMaterial>>,
                      mut images: ResMut<Assets<Image>>| {
                    let assets = super::super::VenueAssets::new(
                        &mut meshes,
                        &mut materials,
                        &mut images,
                        &map,
                    );
                    super::super::spawn(&mut commands, &mut meshes, &assets, &map, Some(&scene));
                },
            )
            .unwrap();
        world
    }

    /// A scene with a leaf of its own gets no plain bars, and the crypt, all
    /// of it modelled, nothing grey at all.
    #[test]
    fn the_crypts_models_take_the_place_of_everything_plain() {
        let map = arena_map::built_in("candle-crypt").unwrap().map.clone();
        let mut scene = Scene::of("candle-crypt").unwrap().clone();
        let drawn = |scene: &Scene| {
            let mut world = spawned(&map, scene);
            world.query::<&Mesh3d>().iter(&world).count()
        };
        assert_eq!(drawn(&scene), 0);
        scene.models.retain(|model| model.file != "leaf");
        assert!(drawn(&scene) > 4 * 8);
    }

    /// A scene's models stand in for exactly the parts they name, and the
    /// camera meets the same things whatever is drawn.
    #[test]
    fn a_scene_takes_the_place_of_what_it_has_and_the_camera_sees_no_change() {
        use crate::arena_scene::Scene;
        use bevy::ecs::system::RunSystemOnce;
        let map = cathedral();
        let count = |wanted: Part| {
            let all = boxes(&map, &map.walls.unwrap());
            let drawn = all.iter().filter(|p| p.collision != Collision::Barrier);
            drawn.filter(|p| part(&map, p) == wanted).count()
        };
        for (wanted, pieces) in [
            // Plinth, shaft, bands at 12 and 24 m, crown.
            (Part::Pillars, 8 * 5),
            (Part::LowCovers, 2),
            (Part::Floor, 2),
            (Part::Water, map.water.len()),
            // Cut round a gate: a piece on each side and one over it.
            (Part::NorthWall, 3),
            (Part::SouthWall, 3),
            (Part::WestWall, 1),
            (Part::EastWall, 1),
            (Part::Rooms, 2 * 4),
            (Part::RoomFloors, 2),
        ] {
            assert_eq!(count(wanted), pieces, "{wanted:?}");
        }
        let mut scene = Scene::of("drowned-cathedral").unwrap().clone();
        let mut seen = |replaces: &str| {
            scene.models =
                serde_json::from_str(&format!(r#"[{{ "file": "a", "replaces": [{replaces}] }}]"#))
                    .unwrap();
            let (map, scene) = (map.clone(), scene.clone());
            let mut world = World::new();
            for init in [
                World::init_resource::<Assets<Mesh>>,
                World::init_resource::<Assets<StandardMaterial>>,
                World::init_resource::<Assets<Image>>,
            ] {
                init(&mut world);
            }
            world
                .run_system_once(
                    move |mut commands: Commands,
                          mut meshes: ResMut<Assets<Mesh>>,
                          mut materials: ResMut<Assets<StandardMaterial>>,
                          mut images: ResMut<Assets<Image>>| {
                        let assets = super::super::VenueAssets::new(
                            &mut meshes,
                            &mut materials,
                            &mut images,
                            &map,
                        );
                        let scene = Some(&scene);
                        super::super::spawn(&mut commands, &mut meshes, &assets, &map, scene);
                    },
                )
                .unwrap();
            let drawn = world.query::<&Mesh3d>().iter(&world).count();
            let mut solid: Vec<_> = world
                .query::<(&crate::camera::Obstacle, &Transform)>()
                .iter(&world)
                .map(|(_, at)| format!("{at:?}"))
                .collect();
            solid.sort();
            (drawn, solid)
        };
        let (all, solid) = seen("");
        assert_eq!(solid.len(), obstacles(&map).len());
        let (some, same) = seen(r#""pillars", "low-covers""#);
        assert_eq!((all - some, &same), (8 * 5 + 2, &solid));
        let (none, same) = seen(
            r#""pillars", "low-covers", "floor", "water", "north-wall", "south-wall",
               "west-wall", "east-wall", "rooms", "room-floors""#,
        );
        assert_eq!((none, &same), (0, &solid));
    }

    /// From anywhere a fighter stands and wherever they look, zoomed out as
    /// far as it goes: the eye stays over the floor or in the room, never
    /// past a wall, however low the wall is.
    #[test]
    fn the_camera_never_leaves_the_floor_or_the_room() {
        let map = cathedral();
        let obstacles = obstacles(&map);
        let far = crate::camera::FARTHEST_BOOM;
        let inside = |p: Vec3| {
            let room = map.layout.rooms.iter().zip(&map.rooms).any(|(room, look)| {
                let along = (p.x - mm(room.offset)).abs() < mm(room.width) * 0.5;
                let out = if room.edge == Edge::South { p.z } else { -p.z };
                along && (0.0..32.0 + mm(room.depth)).contains(&out) && p.y < look.ceiling
            });
            (p.x.abs() < 44.0 && p.z.abs() < 32.0) || room
        };
        let mut stands: Vec<Vec3> = map
            .layout
            .spawns(0)
            .into_iter()
            .chain(map.layout.spawns(1))
            .map(crate::world)
            .collect();
        for x in [-43.0, -30.0, -20.0, 5.0, 21.0, 43.0] {
            for z in [-31.0, -9.0, 8.0, 31.0] {
                stands.push(Vec3::new(x, 0.0, z));
            }
        }
        for stand in stands {
            let focus = stand + Vec3::Y * 1.5;
            for turn in 0..36 {
                for pitch in [0.1f32, 0.5, 1.0, 1.4] {
                    let yaw = turn as f32 * std::f32::consts::TAU / 36.0;
                    let away = Vec3::new(
                        yaw.sin() * pitch.cos(),
                        pitch.sin(),
                        yaw.cos() * pitch.cos(),
                    );
                    let reach = crate::camera::resolve_distance(
                        focus,
                        away,
                        far,
                        far,
                        0.0,
                        obstacles.iter().copied(),
                    );
                    let eye = focus + away * reach;
                    assert!(inside(eye), "from {stand} looking {yaw} {pitch}: {eye}");
                }
            }
        }
    }
}
