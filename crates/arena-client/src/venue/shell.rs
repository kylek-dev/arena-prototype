//! A map with plain walls instead of the Colosseum's stands ([ADR 0201]):
//! four walls of their own heights, the starting rooms behind them, water
//! and the pillars, in untextured grey. This is a layout to play and judge
//! before a map gets its art.
//!
//! A wall may be lower than the camera flies, so what stops the camera is an
//! undrawn barrier at the floor's edge, whatever is drawn there.
//!
//! [ADR 0201]: ../../../../docs/decisions/0201-one-map-at-a-time.md
use super::{Collision, Piece, Plan, Surface, bounds, mm, pillars, subtract};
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
    pieces
}

#[cfg(test)]
mod tests {
    use super::super::{bounds, obstacles};
    use super::*;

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
