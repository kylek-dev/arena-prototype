use crate::weapon_glow::dress::LAMP_OUTER;
use crate::weapon_glow::motion::LAG_MOST;
use crate::weapon_glow::part::AURA_SLICES;
use std::collections::HashSet;

use arena_sim::classes::Class;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};

use super::*;
use crate::Practice;
use crate::appearance::Desired;
use crate::held_weapon::Hand;
use crate::spell_vfx::blades::LONGEST;
use crate::spell_vfx::fx::Fx;
use crate::spell_vfx::glows::{AirForm, MAX_STUDS};
use crate::spell_vfx::registry::Registry;
use crate::spell_vfx::weapon_tint::GlowShape;
use crate::weapon_glow::dress::{is_glow, wanted};
use crate::weapon_glow::motion::{EDGES, flash, lamp_way, struck, studs, swing_speed};
use crate::weapon_glow::part::{aura_mesh, blade_mesh};

/// A sword along +Y in two meshes, as a model marks it: a grip below
/// 0.1 m, and its `Glow`, a blade 0.1 to 0.5 m, 4 cm wide (±Z) and 1 cm
/// thick (±X).
fn boxed(low: Vec3, high: Vec3) -> Mesh {
    // A primitive's mesh is centred on the origin.
    Mesh::from(Cuboid::from_corners(low, high)).translated_by((low + high) * 0.5)
}

fn blade() -> Mesh {
    boxed(Vec3::new(-0.005, 0.1, -0.02), Vec3::new(0.005, 0.5, 0.02))
}

fn blade_coordinates(mesh: &Mesh) -> &[[f32; 2]] {
    let Some(bevy::mesh::VertexAttributeValues::Float32x2(blade)) =
        mesh.attribute(Mesh::ATTRIBUTE_UV_0)
    else {
        panic!("no blade coordinates");
    };
    blade
}

#[test]
fn a_glowing_part_is_named_glow_or_glow_and_more() {
    for name in ["Glow", "Glow.001", "Glow.Dawn swept blade"] {
        assert!(is_glow(name), "{name}");
    }
    for name in [
        "Glower",
        "glow",
        "Greatsword",
        "Greatsword Glow.Greatsword",
        "Glow twin",
        "",
    ] {
        assert!(!is_glow(name), "{name}");
    }
}

#[test]
fn the_glowing_part_is_measured_from_itself_and_drawn_whole() {
    let part = Part::measure([(&blade(), Mat4::IDENTITY)]).unwrap();
    assert!(part.heel.distance(Vec3::Y * 0.1) < 1e-5, "{part:?}");
    assert!(part.tip.distance(Vec3::Y * 0.5) < 1e-5, "{part:?}");
    assert!((part.length() - 0.4).abs() < 1e-5);
    let mesh = blade_mesh(&blade(), Mat4::IDENTITY, &part).unwrap();
    // Every triangle of the part, none cut away.
    assert_eq!(
        mesh.indices().unwrap().len(),
        blade().indices().unwrap().len()
    );
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
    let positions = positions.as_float3().unwrap();
    for (p, [along, edge]) in positions.iter().zip(blade_coordinates(&mesh)) {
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
    // Measured in the weapon's space: a part hung 5 cm lower has its
    // heel and tip 5 cm lower, and the same coordinates.
    let lowered = Mat4::from_translation(Vec3::Y * -0.05);
    let low = Part::measure([(&blade(), lowered)]).unwrap();
    assert!(low.heel.distance(Vec3::Y * 0.05) < 1e-5, "{low:?}");
    assert!(low.tip.distance(Vec3::Y * 0.45) < 1e-5, "{low:?}");
    let mesh = blade_mesh(&blade(), lowered, &low).unwrap();
    for (p, [along, _]) in positions.iter().zip(blade_coordinates(&mesh)) {
        assert!((along - (p[1] - 0.1) / 0.4).abs() < 1e-4, "{p:?} {along}");
    }
    // Several meshes are one part; none is nothing.
    let two = Part::measure([
        (&blade(), Mat4::IDENTITY),
        (&blade(), Mat4::from_translation(Vec3::Y * 0.4)),
    ])
    .unwrap();
    assert!(two.tip.distance(Vec3::Y * 0.9) < 1e-5, "{two:?}");
    assert!(Part::measure(std::iter::empty()).is_none());
}

#[test]
fn a_double_blade_glows_from_its_grip_out_to_both_tips() {
    // Blades along ±X out from a grip at the origin.
    let dawn = boxed(Vec3::new(0.2, -0.01, -0.05), Vec3::new(1.0, 0.01, 0.05));
    let dusk = boxed(Vec3::new(-1.0, -0.01, -0.05), Vec3::new(-0.2, 0.01, 0.05));
    let part = Part::measure([(&dawn, Mat4::IDENTITY), (&dusk, Mat4::IDENTITY)]).unwrap();
    assert!((part.length() - 0.8).abs() < 1e-5);
    // Its aura runs from one tip to the other.
    assert!((part.tip.x.abs() - 1.0).abs() < 1e-5);
    assert!((part.end + part.tip).length() < 1e-4, "{part:?}");
    for mesh in [&dawn, &dusk] {
        let made = blade_mesh(mesh, Mat4::IDENTITY, &part).unwrap();
        let positions = made.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        for (p, [along, _]) in positions
            .as_float3()
            .unwrap()
            .iter()
            .zip(blade_coordinates(&made))
        {
            assert!((along - (p[0].abs() - 0.2) / 0.8).abs() < 1e-4, "{p:?}");
        }
    }
}

/// The names of a GLB's mesh nodes that glow.
fn glow_parts(path: &std::path::Path) -> Vec<String> {
    let data = std::fs::read(path).unwrap();
    assert_eq!(&data[..4], b"glTF", "{}", path.display());
    let size = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
    let document: serde_json::Value = serde_json::from_slice(&data[20..20 + size]).unwrap();
    document["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|node| node.get("mesh").is_some())
        .filter_map(|node| node["name"].as_str())
        .filter(|name| is_glow(name))
        .map(str::to_owned)
        .collect()
}

/// Every weapon marks the part that glows (the user's decision of
/// 2026-12-21): each finished weapon, and every model a class holds.
/// Weapons built from other exports are checked by
/// tests/unit/test_prepare_weapon.py.
#[test]
fn every_weapon_marks_the_part_that_glows() {
    let weapons = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/weapons");
    let mut finished = Vec::new();
    for folder in std::fs::read_dir(&weapons).unwrap() {
        let folder = folder.unwrap().path();
        let id = folder.file_name().unwrap().to_str().unwrap().to_owned();
        let parts = glow_parts(&folder.join(format!("{id}.glb")));
        assert!(
            !parts.is_empty(),
            "{id} marks no `Glow` part: run scripts/weapons/mark_glow.py"
        );
        finished.push(format!("weapons/{id}.glb"));
    }
    let registry = Registry::embedded();
    for class in Class::ALL {
        for model in [registry.weapon(class), registry.weapon_left(class)]
            .into_iter()
            .flatten()
        {
            assert!(finished.iter().any(|path| path == model), "{model}");
        }
    }
}

#[test]
fn the_part_knows_its_sides_and_where_its_edges_are() {
    let part = Part::measure([(&blade(), Mat4::IDENTITY)]).unwrap();
    let mesh = blade_mesh(&blade(), Mat4::IDENTITY, &part).unwrap();
    let Some(bevy::mesh::VertexAttributeValues::Float32x2(sizes)) =
        mesh.attribute(Mesh::ATTRIBUTE_UV_1)
    else {
        panic!("no sides");
    };
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
    for (p, [_, side]) in positions.as_float3().unwrap().iter().zip(sizes) {
        // -2 cm is one edge, +2 cm the other: signed, unlike `edge`.
        assert!((side - p[2] / 0.02).abs() < 1e-4, "{p:?} {side}");
    }
    // Halfway up, on either edge, and straight out of it.
    let (at, out) = part.edge_point(0.5, 1.0);
    assert!(at.distance(Vec3::new(0.0, 0.3, 0.02)) < 1e-4, "{at:?}");
    assert_eq!(out, Vec3::Z);
    let (at, out) = part.edge_point(0.5, -1.0);
    assert!(at.distance(Vec3::new(0.0, 0.3, -0.02)) < 1e-4, "{at:?}");
    assert_eq!(out, Vec3::NEG_Z);
}

/// The air's light is one quad a weapon, along the line from guard to
/// tip, whatever the blade's outline (ADR 0180).
#[test]
fn a_weapon_says_which_edge_cuts_and_that_it_has_two_prongs() {
    let blade = blade();
    let part = Part::measure([(&blade, Mat4::IDENTITY)]).unwrap();
    let mut high = part.heel.lerp(part.tip, 0.5);
    high[part.wide] = part.width_at(0.5).unwrap().1;
    assert!((part.side(high) - 1.0).abs() < 1e-3);
    let scythe = part.shaped(GlowShape {
        low_edge: true,
        ..default()
    });
    assert!((scythe.side(high) + 1.0).abs() < 1e-3);
    assert_eq!(scythe.counts(-1.0), 1.0);
    // Two prongs, 4 cm wide each, 4 cm apart.
    let prongs =
        [-0.06, 0.02].map(|z| boxed(Vec3::new(-0.005, 0.3, z), Vec3::new(0.005, 1.0, z + 0.04)));
    let part = Part::measure(prongs.iter().map(|mesh| (mesh, Mat4::IDENTITY)))
        .unwrap()
        .shaped(GlowShape {
            prongs: true,
            ..default()
        });
    for (z, side) in [
        (-0.06, 1.0),
        (-0.04, 0.0),
        (-0.02, -1.0),
        (0.02, -1.0),
        (0.06, 1.0),
    ] {
        let at = part.side(Vec3::new(0.0, 0.7, z));
        assert!((at - side).abs() < 0.02, "{at} at {z}, not {side}");
    }
}

#[test]
fn what_a_hollow_head_sheds_is_born_on_its_own_line() {
    let head = boxed(Vec3::new(-0.05, 0.3, -0.1), Vec3::new(0.05, 0.6, 0.3));
    let ends = [[0.01, 0.35, 0.0], [0.0, 0.5, 0.2]];
    let part = Part::measure([(&head, Mat4::IDENTITY)])
        .unwrap()
        .shaped(GlowShape {
            vent: Some(ends),
            ..default()
        });
    let mut across = Vec3::ZERO;
    across[part.wide] = 1.0;
    for (end, at) in ends.iter().zip(part.vent().unwrap()) {
        let p = part.heel
            + (part.tip - part.heel) * at.x
            + across * at.y
            + part.way().cross(across) * at.z;
        assert!(p.distance(Vec3::from(*end)) < 1e-4, "{p} for {end:?}");
    }
}

#[test]
fn the_aura_is_one_quad_in_slices_along_the_blades_line() {
    let part = Part::measure([(&blade(), Mat4::IDENTITY)]).unwrap();
    let quad = aura_mesh(&part);
    assert_eq!(quad.indices().unwrap().len(), 6 * usize::from(AURA_SLICES));
    let of = |attribute| quad.attribute(attribute).unwrap().as_float3().unwrap();
    for (at, line) in of(Mesh::ATTRIBUTE_POSITION)
        .iter()
        .zip(of(Mesh::ATTRIBUTE_NORMAL))
    {
        assert!(Vec3::from(*at).distance(Vec3::Y * 0.1) < 1e-5, "{at:?}");
        assert!(Vec3::from(*line).distance(Vec3::Y * 0.4) < 1e-5, "{line:?}");
    }
    for corners in blade_coordinates(&quad).chunks(4) {
        assert_eq!(corners, [[0.0, -1.0], [1.0, -1.0], [1.0, 1.0], [0.0, 1.0]]);
    }
    // Together the slices are the whole light, from behind the blade to
    // before it.
    let Some(bevy::mesh::VertexAttributeValues::Float32x2(slices)) =
        quad.attribute(Mesh::ATTRIBUTE_UV_1)
    else {
        panic!("no slices");
    };
    let share: f32 = slices.iter().step_by(4).map(|s| s[0]).sum();
    assert!((share - 1.0).abs() < 1e-5);
    assert!(slices.windows(2).all(|w| w[0][1] <= w[1][1]));
    assert!(slices.iter().all(|s| (0.0..=1.0).contains(&s[1])));
}

/// A glow's light casts no shadow, so none of it may go toward its
/// bearer (ADR 0180, 2026-12-23).
#[test]
fn a_glows_light_never_shines_through_its_bearer() {
    let feet = Vec3::new(4.0, 0.0, -7.0);
    for turn in 0..16 {
        let out = Quat::from_rotation_y(turn as f32 * 0.4) * Vec3::X;
        let blade = feet + out * 0.35 + Vec3::Y * 0.9;
        let way = lamp_way(blade, feet);
        assert!((way.length() - 1.0).abs() < 1e-5);
        // Their middle, their far leg and arm, their head: all outside.
        for (across, height) in [(0.0, 0.9), (-0.15, 0.3), (-0.3, 1.2), (0.0, 1.7)] {
            let to = (feet + out * across + Vec3::Y * height - blade).normalize();
            assert!(way.dot(to) < LAMP_OUTER.cos(), "{across} {height}");
        }
        // The floor beside them is lit.
        assert!(way.dot(Vec3::NEG_Y) > LAMP_OUTER.cos());
    }
    // Over their middle there is no side to choose: down.
    assert_eq!(lamp_way(feet + Vec3::Y, feet), Vec3::NEG_Y);
}

#[test]
fn a_vivid_colour_keeps_its_brightness_and_loses_its_grey() {
    let c = vivid(Vec3::new(0.5, 0.125, 0.0), 1.5);
    assert!((c - Vec3::new(0.5, 0.0625, 0.0)).length() < 1e-5, "{c:?}");
    assert_eq!(vivid(Vec3::ONE, 1.5), Vec3::ONE);
}

/// A tapering blade of two long faces, with corners only at its ends:
/// how near the edge a point is must follow the taper between them.
#[test]
fn a_long_faces_edge_is_known_between_its_corners() {
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [0.0, 0.1, -0.04],
            [0.0, 0.1, 0.04],
            [0.0, 0.5, 0.02],
            [0.0, 0.5, -0.02],
        ],
    )
    .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
    let part = Part::measure([(&mesh, Mat4::IDENTITY)]).unwrap();
    // Halfway up it is 3 cm to either side.
    assert!((part.side(Vec3::new(0.0, 0.3, 0.03)) - 1.0).abs() < 0.05);
    assert!((part.side(Vec3::new(0.0, 0.3, -0.015)) + 0.5).abs() < 0.05);
    assert!(part.side(Vec3::new(0.0, 0.3, 0.0)).abs() < 0.05);
}

#[test]
fn crystals_stand_on_both_edges_unevenly_and_lean_toward_the_tip() {
    let registry = &Registry::with_old_infusions().1;
    let geode = &registry.glows()[usize::from(registry.glow_named("glow-geodeheart").unwrap())];
    let spec = geode.studs.as_ref().unwrap();
    let part = Part::measure([(&blade(), Mat4::IDENTITY)]).unwrap();
    let (studs, count) = studs(geode, &part, 7);
    assert_eq!(count, spec.count);
    let [from, to] = spec.span;
    let mut gaps = Vec::new();
    for (k, (at, out)) in studs.iter().take(count).enumerate() {
        let along = (at.y - 0.1) / 0.4;
        assert!(along >= from - 0.1 && along <= to + 0.1, "{k}: {along}");
        // Sides in turn, on the edge, out of it and toward the tip.
        assert!((at.z.abs() - 0.02).abs() < 1e-4, "{k}: {at:?}");
        assert_eq!(at.z.signum(), if k % 2 == 0 { 1.0 } else { -1.0 });
        assert!(
            out.z.signum() == at.z.signum() && out.y > 0.0,
            "{k}: {out:?}"
        );
        assert!((out.length() - 1.0).abs() < 1e-4);
        if k > 0 {
            gaps.push(at.y - studs[k - 1].0.y);
        }
    }
    // Up the blade, but not evenly apart.
    assert!(gaps.iter().all(|gap| *gap > 0.0), "{gaps:?}");
    let (low, high) = gaps
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, h), g| (l.min(*g), h.max(*g)));
    assert!(high - low > 0.005, "{gaps:?}");
    // A glow with none has none.
    let ember = &registry.glows()[usize::from(registry.glow_named("glow-ember-temper").unwrap())];
    assert_eq!(crate::weapon_glow::motion::studs(ember, &part, 7).1, 0);
}

/// A storm's light flashes with its bolts, at odd moments and seldom.
#[test]
fn a_storms_light_flashes_now_and_then() {
    for id in [3, 700] {
        let lit: Vec<f32> = (0..3_600).map(|k| struck(k as f32 / 60.0, id)).collect();
        assert!(lit.iter().all(|x| (0.0..=1.0).contains(x)));
        assert!(lit.iter().any(|x| *x > 0.9), "{id}: never struck");
        let bright = lit.iter().filter(|x| **x > 0.3).count();
        assert!((20..720).contains(&bright), "{id}: {bright} frames of 3600");
    }
    assert_eq!(flash(0.205), 1.0);
    assert!(flash(0.38) < 0.02 && flash(0.41) > 0.4);
}

/// Loose matter is left behind a moving blade and comes back to one held
/// still.
#[test]
fn matter_lags_behind_a_blade_and_settles() {
    let mut lag = Lag::default();
    let still = lag.pack(5);
    assert_eq!(still, 5 | 63 << 10 | 63 << 17 | 63 << 24);
    for k in 0..12 {
        lag.step(1.0 / 60.0, Vec3::X * k as f32 * 0.1);
    }
    assert!(lag.by.x < -0.15 && lag.by.x >= -LAG_MOST, "{:?}", lag.by);
    for _ in 0..40 {
        lag.step(1.0 / 60.0, Vec3::X * 1.1);
    }
    assert_eq!(lag.pack(5), still);
}

/// The aura knows where its blade's edges are.
#[test]
fn the_aura_knows_the_blades_edges() {
    let part = Part::measure([(&blade(), Mat4::IDENTITY)]).unwrap();
    assert!((part.thick - 0.005).abs() < 1e-5);
    let quad = aura_mesh(&part);
    for (attribute, at) in [(ATTRIBUTE_LOW, -0.02), (ATTRIBUTE_HIGH, 0.02)] {
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(edges)) = quad.attribute(attribute)
        else {
            panic!("no edges");
        };
        for edge in edges.iter().flatten() {
            assert!((edge - at).abs() < 1e-4, "{edge}");
        }
    }
}

/// One glowing blade standing still in the world, along +Y from 1 m up.
fn wake(registry: &Registry, id: &str) -> GlowWake {
    let part = Part::measure([(&blade(), Mat4::IDENTITY)]).unwrap();
    let glow = registry.glow_named(id).unwrap();
    let (local, count) = studs(&registry.glows()[usize::from(glow)], &part, 3);
    let lift = Vec3::Y * 1.0;
    let mut placed = [(Vec3::ZERO, Vec3::Y); MAX_STUDS];
    for (slot, (at, out)) in placed.iter_mut().zip(local).take(count) {
        *slot = (at + lift, out);
    }
    GlowWake {
        actor: 0,
        glow,
        seed: 3,
        scale: part.length(),
        trail: Trail::default(),
        heel: part.heel + lift,
        tip: part.tip + lift,
        worn: None,
        carved: None,
        vent: None,
        clear: 0.0,
        across: Vec3::Z,
        through: Vec3::X,
        studs: placed,
        stud_count: count,
    }
}

/// `seconds` of `id` on [`wake`]'s blade: the most particles alive at
/// once and where any were, the most sprites and meshes a frame, and
/// how many frames drew a strike's ribbon.
fn run(id: &str, seconds: f32) -> (usize, Vec<Vec3>, usize, usize, usize) {
    let registry = &Registry::with_old_infusions().1;
    let blade = wake(registry, id);
    let mut fx = Fx::new(2_400, 384, 96);
    let (mut most, mut sprites, mut meshes, mut struck) = (0, 0, 0, 0);
    let mut seen = Vec::new();
    let dt = 1.0 / 60.0;
    let strikes: Vec<u16> = registry.glows()[usize::from(blade.glow)]
        .strike
        .as_ref()
        .map_or(Vec::new(), |strike| strike.emit.clone());
    for frame in 0..(seconds / dt) as usize {
        fx.update(dt, registry.emitters(), |_, _, _, _| Some(Vec3::ZERO));
        shed(
            &mut fx,
            registry,
            &blade,
            (dt, frame as f32 * dt),
            Vec3::ZERO,
        );
        most = most.max(fx.particles().count());
        seen.extend(fx.particles().map(|p| p.position()));
        let (s, m) = fx.draws();
        sprites = sprites.max(s);
        meshes = meshes.max(m);
        if fx.particles().any(|p| strikes.contains(&p.emitter())) {
            struck += 1;
        }
    }
    (most, seen, sprites, meshes, struck)
}

#[test]
fn what_a_blade_sheds_holds_and_strikes_is_drawn_round_it() {
    // Sparks shed from the blade: born on it, never many.
    let (most, seen, _, _, _) = run("glow-ember-temper", 2.0);
    assert!(most > 2 && most < 60, "{most}");
    let first = seen.first().unwrap();
    assert!(
        first.x.abs() < 0.1 && first.y > 1.05 && first.y < 1.55,
        "{first:?}"
    );
    // Crystals: a mesh on each edge, every frame.
    let (_, _, _, meshes, _) = run("glow-geodeheart", 0.5);
    assert_eq!(meshes, 7);
    // Moons: a tumbling lump each, and the dust they leave.
    let (dust, seen, sprites, meshes, _) = run("glow-wandering-moons", 1.0);
    assert_eq!((sprites, meshes), (0, 4));
    assert!(dust > 6, "{dust}");
    assert!(
        seen.iter().all(|p| Vec2::new(p.x, p.z).length() < 0.4),
        "close to the blade"
    );
    // An arc to the ground now and then, never all the time.
    let (_, _, _, _, struck) = run("glow-thunder-vein", 12.0);
    assert!(struck > 0 && struck < 12 * 60 / 2, "{struck}");
}

#[test]
fn every_infusion_moves_its_own_way_and_the_rare_ones_light_the_scene() {
    use crate::spell_vfx::glows::Pattern;
    let registry = Registry::embedded();
    let glows = registry.glows();
    assert!(glows.len() >= 16, "{}", glows.len());
    let catalogue: serde_json::Value = serde_json::from_str(include_str!(
        "../../../arena-world/src/economy/catalogue.json"
    ))
    .unwrap();
    let rarity = |id: &str| {
        catalogue["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == id)
            .and_then(|item| item["rarity"].as_str())
            .unwrap()
            .to_owned()
    };
    let common = registry.glow_named("glow-whetstone-gleam").unwrap();
    let glint = glows[usize::from(common)].light.unwrap().brightness;
    // How it moves: its pattern and what it sheds, holds and strikes.
    let mut motions = HashSet::new();
    for glow in glows {
        let motion = (
            glow.air.form,
            glow.pattern,
            glow.shed
                .iter()
                .flat_map(|(list, ..)| list.clone())
                .collect::<Vec<_>>(),
            glow.studs.is_some(),
            glow.orbit.is_some(),
            glow.strike.is_some(),
        );
        assert!(motions.insert(motion), "{} moves like another", glow.id);
        // Every one lights the hand, arm and floor.
        assert!(
            glow.light.is_some_and(|light| light.brightness > 0.0),
            "{}",
            glow.id
        );
        let busy = !glow.shed.is_empty()
            || glow.studs.is_some()
            || glow.orbit.is_some()
            || glow.air.form != AirForm::Haze;
        if matches!(rarity(&glow.id).as_str(), "epic" | "legendary") {
            assert!(
                busy,
                "{} is {} and sheds nothing",
                glow.id,
                rarity(&glow.id)
            );
            // Brighter than the common one's glint, even the dark ones'.
            let light = glow.light.unwrap();
            assert!(light.brightness > glint, "{}", glow.id);
        }
    }
    // At least ten ways to move.
    let patterns: HashSet<Pattern> = glows.iter().map(|glow| glow.pattern).collect();
    assert!(patterns.len() >= 10, "{patterns:?}");
}

#[test]
fn a_light_gutters_unevenly_and_never_like_a_wave() {
    let seen: Vec<f32> = (0..600).map(|k| gutter(k as f32 / 60.0, 5)).collect();
    assert!(seen.iter().all(|x| (0.0..=1.0).contains(x)));
    assert!(seen.windows(2).all(|w| (w[0] - w[1]).abs() < 0.1), "smooth");
    // Its peaks are neither as high as each other nor evenly apart.
    let peaks: Vec<usize> = (1..599)
        .filter(|&k| seen[k] > seen[k - 1] && seen[k] >= seen[k + 1])
        .collect();
    assert!(peaks.len() > 4, "{peaks:?}");
    let gaps: Vec<usize> = peaks.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.iter().max().unwrap() > &(gaps.iter().min().unwrap() * 2));
    let highs: Vec<f32> = peaks.iter().map(|&k| seen[k]).collect();
    let most = highs.iter().copied().fold(0.0, f32::max);
    assert!(highs.iter().any(|high| *high < most - 0.2), "{highs:?}");
}

fn at(x: f32) -> Option<(Vec3, Vec3)> {
    Some((Vec3::X * x, Vec3::new(x, 0.3, 0.0)))
}

/// Carried at a run a blade leaves nothing, however fast; swung, on the
/// run or standing, it does (the user, 2026-12-24: "reduce the weapon
/// trails", ADR 0196).
#[test]
fn a_blade_carried_at_a_run_leaves_no_trail() {
    let registry = Registry::embedded();
    for glow in registry.glows() {
        let speed = glow.trail_speed;
        let mut trail = Trail::default();
        let mut feet = 0.0;
        // 9 m/s, an arm's swing of 2 m/s on top.
        for k in 0..60 {
            feet += 0.15;
            let arm = if k % 40 < 20 { 0.033 } else { -0.033 };
            trail.step(1.0 / 60.0, at(feet + arm), Vec3::X * feet, speed);
        }
        assert!(trail.edges().is_empty(), "{}", glow.id);
        for k in 1..=6 {
            feet += 0.15;
            let swing = k as f32 * 0.2;
            trail.step(1.0 / 60.0, at(feet + swing), Vec3::X * feet, speed);
        }
        // 12 m/s: an infusion may ask for more, and so for none.
        assert_eq!(trail.edges().len() >= 2, speed < 12.0, "{}", glow.id);
    }
}

/// A swing's trail breaks up into the infusion's own sparks, chips or
/// drops: more of them come off a blade while it swings.
#[test]
fn a_swing_tears_more_off_the_blade() {
    let registry = &Registry::with_old_infusions().1;
    let shed_by = |id: &str, pace: f32| {
        let mut blade = wake(registry, id);
        let mut fx = Fx::new(2_400, 384, 96);
        let dt = 1.0 / 60.0;
        for frame in 0..20 {
            blade
                .trail
                .step(dt, at(frame as f32 * dt * pace), Vec3::ZERO, 7.5);
            fx.update(dt, registry.emitters(), |_, _, _, _| Some(Vec3::ZERO));
            shed(
                &mut fx,
                registry,
                &blade,
                (dt, frame as f32 * dt),
                Vec3::ZERO,
            );
        }
        fx.particles().count()
    };
    for id in [
        "glow-ember-temper",
        "glow-hoarfrost-creep",
        "glow-ashen-shroud",
    ] {
        let (still, swung) = (shed_by(id, 0.0), shed_by(id, 12.0));
        assert!(swung >= still * 2 + 2, "{id}: {still} still, {swung} swung");
    }
}

/// Off a blade on a back none of it goes into the body.
#[test]
fn fog_off_a_worn_blade_stays_out_of_the_back() {
    let registry = Registry::embedded();
    let deepest = |worn: Option<Vec3>| {
        let mut blade = wake(registry, "glow-hoarfrost-creep");
        blade.worn = worn;
        let start = blade.heel.x;
        let mut fx = Fx::new(2_400, 384, 96);
        let mut deepest = 0.0_f32;
        for k in 0..90 {
            let dt = 1.0 / 60.0;
            fx.update(dt, registry.emitters(), |_, _, _, _| Some(Vec3::ZERO));
            let now = 1.0 + k as f32 * dt;
            shed(&mut fx, registry, &blade, (dt, now), Vec3::ZERO);
            for p in fx.particles() {
                deepest = deepest.min(p.position().x - start);
            }
        }
        deepest
    };
    let (held, worn) = (deepest(None), deepest(Some(Vec3::X)));
    assert!(held < -0.02 && worn > -0.001, "{held} held, {worn} worn");
}

/// Fog lies over the whole way of a swing, not in a tuft where each frame
/// drew the blade, and goes most of the way with a bearer who runs.
#[test]
fn fog_is_smeared_by_a_swing_and_goes_with_its_bearer() {
    let registry = &Registry::with_old_infusions().1;
    let dt = 1.0 / 60.0;
    let mut blade = wake(registry, "glow-hoarfrost-creep");
    let mut fx = Fx::new(2_400, 384, 96);
    // One frame's long step, from one side to the other.
    for x in [0.0, 1.0] {
        let to = (Vec3::new(x, 1.0, 0.0), Vec3::new(x, 1.4, 0.0));
        (blade.heel, blade.tip) = to;
        blade.trail.step(dt, Some(to), Vec3::ZERO, 7.5);
    }
    for k in 0..12 {
        shed(
            &mut fx,
            registry,
            &blade,
            (dt, 1.0 + k as f32 * dt),
            Vec3::ZERO,
        );
    }
    let at: Vec<Vec3> = fx.particles().map(|p| p.position()).collect();
    for third in 0..3 {
        let from = third as f32 / 3.0;
        let here = at.iter().filter(|p| (from..from + 0.34).contains(&p.x));
        assert!(here.count() > at.len() / 8, "third {third} of {}", at.len());
    }
    // Its bearer runs on 0.1 m; the fog (its first cloud) goes most of that
    // with them.
    let before = at[0];
    let ran = Vec3::X * 0.1;
    fx.update(1e-5, registry.emitters(), |_, _, _, _| Some(ran));
    let moved = fx.particles().next().unwrap().position() - before;
    assert!((0.07..0.095).contains(&moved.x), "{moved}");
    // A leap through space leaves it.
    fx.update(1e-5, registry.emitters(), |_, _, _, _| {
        Some(ran + Vec3::X * 9.0)
    });
    let leapt = fx.particles().next().unwrap().position() - before;
    assert!(leapt.x < 0.1, "{leapt}");
}

#[test]
fn a_longer_blade_must_swing_faster_to_leave_a_trail() {
    assert_eq!(swing_speed(7.5, 0.3), 7.5);
    assert_eq!(swing_speed(7.5, 0.1), 7.5);
    assert!((13.0..15.0).contains(&swing_speed(7.5, 1.0)));
}

/// What a swing leaves is short, narrow and broken.
#[test]
fn every_trail_is_a_brief_torn_rag() {
    let registry = Registry::embedded();
    for glow in registry.glows() {
        assert!(glow.trail_speed >= 6.0, "{}", glow.id);
        for &emitter in &glow.trail {
            let e = &registry.emitters()[usize::from(emitter)];
            assert!(e.life[1] <= 0.2, "{}", glow.id);
            for k in 0..=10 {
                let t = k as f32 / 10.0;
                assert!(e.size.at(t) <= 0.75, "{}", glow.id);
                assert!(e.dissolve.at(t) >= 0.15, "{}", glow.id);
            }
        }
    }
}

#[test]
fn a_blade_held_still_leaves_no_trail_and_a_moving_one_does_until_it_fades() {
    let mut trail = Trail::default();
    for _ in 0..30 {
        trail.step(0.016, at(0.0), Vec3::ZERO, 2.0);
    }
    assert!(trail.edges().is_empty());
    // Slower than 2 m/s: still nothing.
    for k in 0..10 {
        trail.step(0.016, at(k as f32 * 0.016), Vec3::ZERO, 2.0);
    }
    assert!(trail.edges().is_empty());
    // Faster: it begins where the blade was.
    let start = 9.0 * 0.016;
    for k in 1..=20 {
        trail.step(0.016, at(start + k as f32 * 0.1), Vec3::ZERO, 2.0);
    }
    let edges = trail.edges();
    assert!(edges.len() >= 2 && edges.len() <= EDGES);
    assert_eq!(edges.last().unwrap().age, 0.0);
    assert!((edges.last().unwrap().tip.x - (start + 2.0)).abs() < 1e-5);
    assert!(edges.windows(2).all(|pair| pair[0].age >= pair[1].age));
    // It stops: the trail stays where it was and is gone once old.
    let stopped = start + 2.0;
    for _ in 0..10 {
        trail.step(0.016, at(stopped), Vec3::ZERO, 2.0);
    }
    assert!(
        trail
            .edges()
            .iter()
            .all(|edge| edge.tip.x <= stopped + 1e-5)
    );
    trail.step(LONGEST, at(stopped), Vec3::ZERO, 2.0);
    assert!(trail.edges().is_empty());
    // Hidden, it forgets everything.
    trail.step(0.016, at(5.0), Vec3::ZERO, 2.0);
    trail.step(0.016, at(6.0), Vec3::ZERO, 2.0);
    assert!(!trail.edges().is_empty());
    trail.step(0.016, None, Vec3::ZERO, 2.0);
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
fn the_shipped_glows_are_owned_items_and_the_player_may_try_them() {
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
    let catalogue: serde_json::Value = serde_json::from_str(include_str!(
        "../../../arena-world/src/economy/catalogue.json"
    ))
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
}
