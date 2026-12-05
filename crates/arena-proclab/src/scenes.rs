//! The lab's two scenes, built with the client's scenery generators
//! (`arena_client::scenery`): a town corner, and four ways to build the
//! same stretch of wall.

use arena_client::builder::{Builder, cloud};
use arena_client::scenery::{Kit, Surface};
use bevy::prelude::*;

/// A scene as named surfaces: the client's surface names, plus the lab's own
/// for the comparison (`look::recipe` knows them all).
pub type Parts = Vec<(String, Builder)>;

fn parts(kit: Kit) -> Parts {
    kit.into_parts()
        .into_iter()
        .map(|(surface, builder)| (name(surface).to_string(), builder))
        .collect()
}

fn name(surface: Surface) -> &'static str {
    surface.texture().unwrap_or(match surface {
        Surface::Glass => "glass",
        _ => "cloth",
    })
}

fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A town corner: gatehouse, curtain walls, corner towers, an inn against
/// the wall, paving and a few props.
pub fn town(seed: u32) -> Parts {
    let mut kit = Kit::new(seed);
    let wall_z = -14.0;
    let west_x = -23.0;
    let east_x = 26.0;
    let house = (Vec3::new(8.2, 0.0, -5.4), 8.4, 6.4);
    kit.gatehouse(
        Vec3::new(0.0, 0.0, wall_z + 1.2),
        Vec3::X,
        11.0,
        11.2,
        false,
    );
    kit.wall(
        Vec3::new(west_x + 2.5, 0.0, wall_z),
        Vec3::X,
        -5.5 - (west_x + 2.5),
        8.4,
    );
    kit.wall(
        Vec3::new(5.5, 0.0, wall_z),
        Vec3::X,
        east_x - 2.5 - 5.5,
        8.4,
    );
    kit.wall(
        Vec3::new(west_x, 0.0, 30.0),
        Vec3::NEG_Z,
        30.0 - (wall_z + 2.5),
        8.4,
    );
    kit.wall(
        Vec3::new(east_x, 0.0, wall_z + 2.5),
        Vec3::Z,
        30.0 - (wall_z + 2.5),
        8.4,
    );
    kit.tower(
        Vec3::new(west_x - 0.6, 0.0, wall_z - 0.6),
        3.9,
        12.6,
        Surface::Slate,
    );
    kit.tower(
        Vec3::new(east_x + 0.6, 0.0, wall_z - 0.6),
        3.9,
        12.6,
        Surface::Slate,
    );
    kit.house(house.0, house.1, house.2, Surface::RoofTiles);

    let near = |distance: f32, reach: f32| 0.58 + 0.42 * smooth(0.0, reach, distance);
    let shade = move |p: Vec3| {
        let mut value = near(p.z - wall_z, 1.8)
            .min(near(p.x - west_x, 1.8))
            .min(near(east_x - p.x, 1.8));
        let gate = Vec2::new(p.x.abs() - 5.5, p.z - (wall_z + 1.2))
            .max(Vec2::ZERO)
            .length();
        value = value.min(near(gate, 1.6));
        let (corner, width, depth) = house;
        let outside = Vec2::new(
            (corner.x - p.x).max(p.x - (corner.x + width)),
            (corner.z - depth - p.z).max(p.z - (corner.z + 0.45)),
        )
        .max(Vec2::ZERO)
        .length();
        value = value.min(near(outside, 1.4));
        for x in [west_x - 0.6, east_x + 0.6] {
            let tower = Vec2::new(p.x - x, p.z - (wall_z - 0.6)).length() - 4.1;
            value = value.min(near(tower, 1.8));
        }
        value
    };
    kit.paving(
        Vec2::new(west_x - 0.5, wall_z - 1.5),
        Vec2::new(east_x + 0.5, 34.0),
        (-3.2, 3.2),
        &shade,
    );

    // Props by the inn door.
    let by = Vec3::new(7.0, 0.0, -4.4);
    kit.barrel(by, 0.42, 1.02);
    kit.barrel(by + Vec3::new(-0.95, 0.0, 0.35), 0.4, 0.98);
    kit.barrel(by + Vec3::new(-0.4, 0.0, 1.1), 0.36, 0.86);
    kit.crate_box(by + Vec3::new(0.2, 0.0, 2.3), 0.95, 0.3);
    kit.crate_box(by + Vec3::new(-1.0, 0.0, 2.6), 0.8, -0.2);
    kit.crate_box(by + Vec3::new(0.15, 0.95, 2.35), 0.7, 0.7);
    parts(kit)
}

/// Four ways to build the same stretch of wall, side by side, each 4 m
/// wide: colour only, full texture maps, maps with parallax, and modelled
/// stones.
pub fn comparison(seed: u32) -> Parts {
    let height = 4.0;
    let tile = Surface::Masonry.tile();
    let slab = |x: f32| {
        let mut builder = Builder::default();
        let face = [
            Vec3::new(x, 0.0, 0.0),
            Vec3::new(x + 4.0, 0.0, 0.0),
            Vec3::new(x + 4.0, height, 0.0),
            Vec3::new(x, height, 0.0),
        ];
        builder.panel(face, Vec3::Z, (Vec3::X, Vec3::Y), tile, [Vec3::ONE; 4]);
        // A top and ends, so each slab reads as a wall.
        let top = [
            Vec3::new(x, height, 0.0),
            Vec3::new(x + 4.0, height, 0.0),
            Vec3::new(x + 4.0, height, -0.6),
            Vec3::new(x, height, -0.6),
        ];
        builder.panel(top, Vec3::Y, (Vec3::X, Vec3::NEG_Z), tile, [Vec3::ONE; 4]);
        for (edge, normal) in [(x, Vec3::NEG_X), (x + 4.0, Vec3::X)] {
            let end = [
                Vec3::new(edge, 0.0, -0.6),
                Vec3::new(edge, 0.0, 0.0),
                Vec3::new(edge, height, 0.0),
                Vec3::new(edge, height, -0.6),
            ];
            builder.panel(end, normal, (Vec3::Z, Vec3::Y), tile, [Vec3::ONE; 4]);
        }
        builder
    };
    let mut kit = Kit::new(seed);
    kit.masonry_sample(Vec3::new(4.3, 0.0, 0.0), Vec3::X, 4.0, height);
    let mut ground = Builder::default();
    ground.sheet(
        Vec3::new(-14.0, 0.0, -4.0),
        Vec3::X * 28.0,
        Vec3::Z * 14.0,
        Vec3::Y,
        2.0,
        3.6,
        &|p| {
            Vec3::splat(
                (0.86 + 0.28 * cloud(Vec2::new(p.x, p.z) * 0.11))
                    * (0.7 + 0.3 * smooth(0.0, 1.2, p.z)),
            )
        },
    );
    let mut scene = parts(kit);
    scene.push(("masonry-colour-only".into(), slab(-8.6)));
    scene.push(("masonry-no-parallax".into(), slab(-4.3)));
    scene.push(("masonry".into(), slab(0.0)));
    scene.push(("flagstones".into(), ground));
    scene
}
