use crate::spell_vfx::fx::write::FACET_LIGHT;

use super::*;
use crate::spell_vfx::fx::write::Shape;
use crate::spell_vfx::fx_data::{Orient, ShapeName};
use crate::spell_vfx::registry::{EMBEDDED, File};

fn registry() -> &'static Registry {
    Registry::embedded()
}

/// Emitter `id`'s number (they resolve in id order).
fn emitter(id: &str) -> u16 {
    let file: File = toml::from_str(EMBEDDED).unwrap();
    file.emitters.keys().position(|key| key == id).unwrap() as u16
}

fn ctx(seed: u32) -> Ctx {
    let colors = [
        Vec3::ONE,
        Vec3::new(0.2, 0.4, 1.0),
        Vec3::new(0.5, 0.6, 1.0),
    ];
    let mut ctx = Ctx::at(Vec3::new(0.0, 1.2, 0.0), colors, seed);
    ctx.path = (Vec3::new(0.0, 1.0, 6.0), Vec3::new(0.0, 1.0, 0.0));
    ctx
}

fn view() -> View {
    View {
        ground: Default::default(),
        eye: Vec3::new(0.0, 5.0, 10.0),
        right: Vec3::X,
        up: Vec3::Y,
    }
}

/// `seconds` of a lasting moment running `list` at frames of `dt`.
fn stream(fx: &mut Fx, list: &[u16], seconds: f32, dt: f32) {
    let mut now = 0.0;
    while now < seconds - 1e-4 {
        fx.update(dt, registry().emitters(), |_, _, _, _| None);
        fx.run(registry(), list, &ctx(7), (now, now + dt), Run::Lasting);
        now += dt;
    }
}

#[test]
fn the_same_moments_make_the_same_particles_and_geometry() {
    let list = [
        emitter("rb-wake"),
        emitter("rb-gather-sparks"),
        emitter("rb-head"),
    ];
    let run = || {
        let mut fx = Fx::new(1200, 192, 48);
        stream(&mut fx, &list, 0.5, 1.0 / 60.0);
        let mut out = FxGeometry::default();
        fx.write(registry(), &Shapes::default(), &view(), 0.5, &mut out);
        (
            fx.particles().copied().collect::<Vec<_>>(),
            out.positions.clone(),
            out.indices.clone(),
        )
    };
    let (a, b) = (run(), run());
    assert!(!a.0.is_empty());
    assert_eq!(a, b);
    // A different seed scatters them differently.
    let mut fx = Fx::new(1200, 192, 48);
    fx.run(registry(), &list, &ctx(8), (0.0, 0.1), Run::Lasting);
    let other: Vec<Particle> = fx.particles().copied().collect();
    assert_ne!(other.first().map(|p| p.seed), a.0.first().map(|p| p.seed));
}

#[test]
fn a_stream_births_the_same_particles_at_any_frame_rate() {
    // Particle k of a stream is born at k / rate: the frame rate does
    // not change which are alive, only how finely they move.
    let list = [emitter("sl-gather-sparks")];
    let alive = |dt: f32| {
        let mut fx = Fx::new(1200, 192, 48);
        stream(&mut fx, &list, 1.0, dt);
        let mut seeds: Vec<u32> = fx.particles().map(|p| p.seed).collect();
        seeds.sort_unstable();
        seeds
    };
    let (fine, coarse) = (alive(1.0 / 120.0), alive(1.0 / 30.0));
    assert!(fine.len() > 5, "{}", fine.len());
    // At most the one at the frame's edge differs.
    let common = fine.iter().filter(|s| coarse.contains(s)).count();
    assert!(
        common + 1 >= fine.len().max(coarse.len()),
        "{fine:?} {coarse:?}"
    );
}

#[test]
fn a_burst_fires_once_as_its_moment_starts() {
    let list = [emitter("sc-hit-sparks")];
    let burst = registry().emitters()[usize::from(list[0])].burst as usize;
    let mut fx = Fx::new(1200, 192, 48);
    // Before it starts, nothing; its first frame, the burst; then none.
    fx.run(registry(), &list, &ctx(1), (-0.016, 0.0), Run::Once);
    assert_eq!(fx.particle_count(), 0);
    fx.run(registry(), &list, &ctx(1), (0.0, 0.016), Run::Once);
    assert_eq!(fx.particle_count(), burst);
    fx.run(registry(), &list, &ctx(1), (0.016, 0.032), Run::Once);
    assert_eq!(fx.particle_count(), burst);
}

#[test]
fn the_pool_never_grows_and_drops_its_oldest_when_full() {
    let cap = 64;
    let mut fx = Fx::new(cap, 4, 2);
    let before = fx.capacity();
    let list = [emitter("rb-hit-sparks")];
    let mut first = Vec::new();
    for moment in 0..20 {
        fx.update(0.001, registry().emitters(), |_, _, _, _| None);
        fx.run(registry(), &list, &ctx(moment), (0.0, 0.001), Run::Once);
        if moment == 0 {
            first = fx.particles().map(|p| p.seed).collect();
        }
        assert!(fx.particle_count() <= cap);
    }
    assert_eq!(fx.particle_count(), cap);
    // The first burst's particles went first.
    assert!(fx.particles().all(|p| !first.contains(&p.seed)));
    assert_eq!(fx.capacity(), before);
    // Sprites and meshes past their caps a frame are skipped.
    let sprites = [emitter("sr-floor")];
    let meshes = [emitter("sr-seams")];
    for unit in 0..10 {
        fx.run(registry(), &sprites, &ctx(unit), (0.0, 0.1), Run::Lasting);
        fx.run(registry(), &meshes, &ctx(unit), (0.0, 0.1), Run::Lasting);
    }
    assert_eq!(fx.draws(), (4, 2));
    assert_eq!(fx.capacity(), before);
}

#[test]
fn steady_play_reuses_its_buffers() {
    // Once the pool and the geometry have grown to a scene's size, the
    // same scene again allocates nothing more.
    let list = [
        emitter("sr-fire"),
        emitter("sr-embers"),
        emitter("sr-seams"),
        emitter("sr-floor"),
    ];
    let shapes = Shapes::with(
        ShapeName::Beam,
        Shape {
            positions: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
            uvs: vec![Vec2::ZERO, Vec2::X, Vec2::Y],
            flow: Vec::new(),
            normals: Vec::new(),
            indices: vec![0, 1, 2],
            level: false,
        },
    );
    let mut fx = Fx::new(1200, 192, 48);
    let mut out = FxGeometry::default();
    let frame = |fx: &mut Fx, out: &mut FxGeometry, now: f32| {
        fx.update(1.0 / 60.0, registry().emitters(), |_, _, _, _| None);
        fx.run(
            registry(),
            &list,
            &ctx(3),
            (now - 1.0 / 60.0, now),
            Run::Lasting,
        );
        out.clear();
        fx.write(registry(), &shapes, &view(), now, out);
    };
    for i in 1..=120 {
        frame(&mut fx, &mut out, i as f32 / 60.0);
    }
    let grown = (
        out.positions.capacity(),
        out.indices.capacity(),
        fx.capacity(),
    );
    assert!(!out.is_empty());
    for i in 121..=240 {
        frame(&mut fx, &mut out, i as f32 / 60.0);
    }
    // Allow one doubling: the scene's count wavers a little.
    assert!(out.positions.capacity() <= grown.0 * 2);
    assert_eq!(fx.capacity(), grown.2);
}

/// A mesh half through its life at the origin.
fn still() -> Draw {
    Draw {
        emitter: 0,
        at: Vec3::ZERO,
        middle: Vec3::ZERO,
        forward: Vec3::NEG_Z,
        path: (Vec3::ZERO, Vec3::ZERO),
        flight: None,
        t: 0.5,
        age: 0.1,
        clock: 0.1,
        size: 1.0,
        light: 1.0,
        colors: [Vec3::ONE; 3],
        seed: 3,
        stand: None,
    }
}

#[test]
fn faces_catch_the_light_each_their_own_way_and_only_when_asked() {
    // Two faces of one mesh, one to the light and one across it.
    let across = FACET_LIGHT.normalize().any_orthonormal_vector();
    let shape = Shape {
        positions: vec![Vec3::ZERO; 2],
        uvs: vec![Vec2::ZERO; 2],
        flow: Vec::new(),
        normals: vec![FACET_LIGHT.normalize(), across],
        indices: vec![0, 1, 1],
        level: false,
    };
    let shown = |facet: f32| {
        let mut e = registry().emitters()[usize::from(emitter("fs-cage"))];
        (e.facet, e.orient, e.tilt, e.turn, e.phase) = (facet, Orient::Up, 0.0, 0.0, 0.0);
        let d = still();
        let mut out = FxGeometry::default();
        mesh_effect(&mut out, &e, &d, &shape, &view(), 0.0);
        (out.bodies, out.hots)
    };
    let (bodies, hots) = shown(0.0);
    assert!(bodies[0] == bodies[1] && hots[0] == hots[1]);
    let (bodies, hots) = shown(1.0);
    assert!(hots[0][0] > 2.0 * hots[1][0] && bodies[0][0] > bodies[1][0]);
}

/// A mesh with a speed goes its way, slows and falls; one without stays.
#[test]
fn a_mesh_moves_by_its_speed_its_drag_and_its_gravity() {
    let mut e = registry().emitters()[usize::from(emitter("fs-cage"))];
    e.kind = Kind::Mesh;
    (e.speed, e.gravity, e.drag) = ([0.0; 2], 0.0, 0.0);
    e.direction = Direction::Down;
    let ctx = ctx(1);
    assert_eq!(moved(&e, &ctx, 1.0), Vec3::ZERO);
    e.speed = [2.0, 2.0];
    assert!((moved(&e, &ctx, 0.5) - Vec3::NEG_Y).length() < 1e-5);
    // Slowed, it never passes its speed over its drag.
    e.drag = 4.0;
    assert!((moved(&e, &ctx, 50.0) - Vec3::NEG_Y * 0.5).length() < 1e-5);
    (e.speed, e.drag, e.gravity) = ([0.0; 2], 0.0, 10.0);
    assert!((moved(&e, &ctx, 1.0) - Vec3::NEG_Y * 5.0).length() < 1e-5);
    // Only a mesh: a particle's own step moves it.
    e.kind = Kind::Particles;
    assert_eq!(moved(&e, &ctx, 1.0), Vec3::ZERO);
}

/// What crumbles breaks along its faces: those left are whole and
/// stand exactly where they stood, and one that is gone stays gone.
#[test]
fn a_crumbling_mesh_breaks_along_its_faces() {
    // A strip of forty faces.
    let positions: Vec<Vec3> = (0..42)
        .map(|i| Vec3::new((i / 2) as f32 * 0.1, (i % 2) as f32, 0.0))
        .collect();
    let shape = Shape {
        uvs: positions.iter().map(|p| p.truncate()).collect(),
        positions,
        flow: Vec::new(),
        normals: Vec::new(),
        indices: (0..40).flat_map(|i| [i, i + 1, i + 2]).collect(),
        level: false,
    };
    let shown = |crumble: bool, dissolve: f32| {
        let mut e = registry().emitters()[usize::from(emitter("is-snap-one"))];
        (e.crumble, e.dissolve) = (crumble, crate::spell_vfx::fx_data::Curve::new(&[dissolve]));
        (e.copies, e.far) = (1, false);
        let mut out = FxGeometry::default();
        mesh_effect(&mut out, &e, &still(), &shape, &view(), 0.0);
        assert_eq!(out.positions.len(), out.hots.len());
        let face = |k: &[u32]| [0, 1, 2].map(|c| out.positions[k[c] as usize]);
        let faces: Vec<_> = out.indices.chunks(3).map(face).collect();
        (faces, out.params)
    };
    let (whole, _) = shown(false, 0.5);
    assert_eq!(whole.len(), 40);
    let mut left = whole;
    for gone in [0.0, 0.2, 0.5, 0.8, 1.0] {
        let (faces, params) = shown(true, gone);
        assert!(faces.iter().all(|face| left.contains(face)), "{gone}");
        // No hole is eaten in one that is left.
        assert!(params.iter().all(|p| p[1] == 0.0), "{gone}");
        left = faces;
        match gone {
            0.0 => assert_eq!(left.len(), 40),
            0.5 => assert!((8..=32).contains(&left.len()), "{}", left.len()),
            1.0 => assert!(left.is_empty()),
            _ => {}
        }
    }
}

#[test]
fn particles_on_a_unit_go_when_it_is_no_longer_shown() {
    let list = [emitter("is-slivers")];
    let mut fx = Fx::new(1200, 192, 48);
    let transform = GlobalTransform::from_xyz(1.0, 0.0, 2.0);
    let ctx = Ctx::on(
        3,
        &transform,
        (At::Feet, Vec3::ZERO),
        &registry().body,
        ctx(1).colors,
        1,
    );
    fx.run(registry(), &list, &ctx, (0.0, 0.2), Run::Lasting);
    assert!(fx.particle_count() > 0);
    assert!(fx.particles().all(|p| p.unit() == Some(3)));
    // Local particles follow it...
    fx.update(0.01, registry().emitters(), |_, _, _, _| {
        Some(Vec3::new(5.0, 0.0, 2.0))
    });
    assert!(fx.particles().all(|p| (p.position().x - 5.0).abs() < 1.0));
    // ...and go with it.
    fx.update(0.01, registry().emitters(), |_, _, _, _| None);
    assert_eq!(fx.particle_count(), 0);
}
/// The CPU cost of a frame with six fighters who each bear every lasting
/// Nightblade look and are struck by every blow of the class once a
/// second: `cargo test -p arena-client --lib cost_of_six_fighters --
/// --ignored --nocapture`.
#[test]
#[ignore = "a timing to read, not a check"]
fn cost_of_six_fighters() {
    let nightblade = [
        "hiltfall",
        "hollow-rend",
        "twinfang-cut",
        "quiet-severance",
        "dusk-verdict",
        "twilight-reel",
        "severed-word",
        "crescent-toss",
        "pinned-shadows",
        "gloomscar",
        "crossed-blades",
        "moonrun",
    ];
    let gladiator = [
        "sweeping-cut",
        "crowd-pleaser",
        "millwheel",
        "decapitate",
        "pommel-crack",
        "skull-ringer",
        "heel-cutter",
        "broadside",
        "headlong",
        "vaulting-strike",
        "serrated-draw",
        "guardbreaker",
    ];
    cost_of_six("Nightblades", nightblade);
    cost_of_six("Gladiators", gladiator);
}

/// What six fighters of a class cost, everything of `looks` on each at once.
fn cost_of_six(who: &str, looks: [&str; 12]) {
    let file: File = toml::from_str(EMBEDDED).unwrap();
    let (mut auras, mut blows) = (Vec::new(), Vec::new());
    for look in looks.map(|id| &file.fx[id]) {
        let ids = |names: &[String]| names.iter().map(|n| emitter(n)).collect::<Vec<_>>();
        auras.extend(look.aura.iter().flat_map(|a| ids(&a.emit)));
        blows.extend(look.impact.iter().flat_map(|a| ids(&a.emit)));
        auras.extend(look.trail.iter().flat_map(|a| ids(&a.emit)));
        let more = look.impact.iter().filter_map(|a| a.more.as_ref());
        blows.extend(more.flat_map(|a| ids(&a.emit)));
        blows.extend(look.ground_end.iter().flat_map(|a| ids(&a.emit)));
    }
    let limits = registry().limits;
    let mut fx = Fx::new(limits.particles, limits.fx_sprites, limits.fx_meshes);
    // The pour's size, the largest of the shapes these draw.
    let shapes = Shapes {
        shapes: std::array::from_fn(|_| {
            Some(Shape {
                positions: vec![Vec3::ZERO; 135],
                uvs: vec![Vec2::ZERO; 135],
                flow: Vec::new(),
                normals: Vec::new(),
                indices: (0..672).map(|i| i % 135).collect(),
                level: false,
            })
        }),
        ..Shapes::default()
    };
    let mut out = FxGeometry::default();
    let (dt, frames) = (1.0 / 60.0, 600);
    let (mut spent, mut longest, mut most) = (0.0_f64, 0.0_f64, 0);
    for i in 0..180 + frames {
        let now = i as f32 * dt;
        let start = std::time::Instant::now();
        fx.update(dt, registry().emitters(), |_, _, _, _| None);
        for unit in 0..6 {
            let window = (now - dt, now);
            fx.run(registry(), &auras, &ctx(unit), window, Run::Lasting);
            let age = (now + unit as f32 / 6.0) % 1.0;
            let window = (age - dt, age);
            fx.run(registry(), &blows, &ctx(unit), window, Run::Once);
        }
        out.clear();
        fx.write(registry(), &shapes, &view(), now, &mut out);
        if i >= 180 {
            let took = start.elapsed().as_secs_f64() * 1000.0;
            spent += took;
            longest = longest.max(took);
            most = most.max(out.indices.len() / 3);
        }
    }
    println!(
        "six {who}: {} particles, {:?} sprites and meshes, at most {most} triangles: {:.3} ms a frame, {longest:.3} the longest",
        fx.particle_count(),
        fx.draws(),
        spent / f64::from(frames)
    );
}

/// The CPU cost of a frame at every cap: run with `cargo test -p
/// arena-client --lib cost_at_the_caps -- --ignored --nocapture`.
/// Ignored by default: a timing, not a check.
#[test]
#[ignore = "a timing to read, not a check"]
fn cost_at_the_caps() {
    let limits = registry().limits;
    let mut fx = Fx::new(limits.particles, limits.fx_sprites, limits.fx_meshes);
    let streams = [
        emitter("rb-wake"),
        emitter("sr-fire"),
        emitter("ab-rain"),
        emitter("ab-pall"),
        emitter("fl-wake"),
    ];
    let sprites = [emitter("sr-floor"), emitter("br-floor")];
    let meshes = [emitter("sr-seams")];
    let shape = Shape {
        // The beam's size: 256 triangles.
        positions: vec![Vec3::ZERO; 153],
        uvs: vec![Vec2::ZERO; 153],
        flow: Vec::new(),
        normals: Vec::new(),
        indices: (0..768).map(|i| i % 153).collect(),
        level: false,
    };
    let shapes = Shapes::with(ShapeName::Beam, shape);
    let mut out = FxGeometry::default();
    let dt = 1.0 / 60.0;
    let frame = |fx: &mut Fx, out: &mut FxGeometry, now: f32| {
        fx.update(dt, registry().emitters(), |_, _, _, _| None);
        for unit in 0..(limits.particles as u32 / 100) {
            fx.run(
                registry(),
                &streams,
                &ctx(unit),
                (now - dt, now),
                Run::Lasting,
            );
        }
        for unit in 0..(limits.fx_sprites as u32 / 2) {
            fx.run(
                registry(),
                &sprites,
                &ctx(unit),
                (now - dt, now),
                Run::Lasting,
            );
        }
        for unit in 0..limits.fx_meshes as u32 {
            fx.run(
                registry(),
                &meshes,
                &ctx(unit),
                (now - dt, now),
                Run::Lasting,
            );
        }
        out.clear();
        fx.write(registry(), &shapes, &view(), now, out);
    };
    for i in 1..=180 {
        frame(&mut fx, &mut out, i as f32 * dt);
    }
    let frames = 600;
    let start = std::time::Instant::now();
    for i in 181..181 + frames {
        frame(&mut fx, &mut out, i as f32 * dt);
    }
    let per_frame = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
    println!(
        "at the caps: {} particles, {:?} sprites and meshes, {} vertices, {} triangles: {per_frame:.3} ms a frame (update, emit and write)",
        fx.particle_count(),
        fx.draws(),
        out.positions.len(),
        out.indices.len() / 3
    );
    assert_eq!(fx.particle_count(), limits.particles);
}

/// ADR 0221: a furrow lies the way it was ploughed and an edge's flash
/// where the blade went, wherever the eye is.
#[test]
fn what_lies_along_its_way_and_a_crossed_cut_do_not_turn_with_the_eye() {
    use crate::spell_vfx::fx::write::axes;
    use crate::spell_vfx::fx_data::Align;
    let aside = View {
        eye: Vec3::new(10.0, 5.0, 0.0),
        right: Vec3::NEG_Z,
        ..view()
    };
    let way = Vec3::new(3.0, 1.0, 3.0);
    let lying = |view: &View| axes(Align::Along, view, 2.0, 1.0, way, 0.0);
    assert_eq!(lying(&view()), lying(&aside));
    let (along, across) = lying(&view());
    assert!(
        along
            .normalize()
            .distance(Vec3::new(1.0, 0.0, 1.0).normalize())
            < 1e-4
    );
    assert!(across.y == 0.0 && along.dot(across).abs() < 1e-4);
    let turned = |align| axes(align, &view(), 2.0, 0.0, way, 0.0);
    let seen = |align| axes(align, &aside, 2.0, 0.0, way, 0.0);
    assert_ne!(turned(Align::Upright), seen(Align::Upright));
}

/// A `sheer` sheet is whole when the eye faces it, from either side, and
/// gone when it sees only its edge.
#[test]
fn a_sheer_sheet_fades_toward_its_edge() {
    let faced = write::seen(Vec3::Z, Vec3::Z);
    assert_eq!(faced, 1.0);
    assert_eq!(write::seen(Vec3::NEG_Z, Vec3::Z), faced);
    assert_eq!(write::seen(Vec3::X, Vec3::Z), 0.0);
    let turned = write::seen(Vec3::new(1.0, 0.0, 0.4).normalize(), Vec3::Z);
    assert!((0.0..1.0).contains(&turned) && turned > 0.0);
}

/// Water hides what is behind it, its own far side too, so its faces go out
/// from the farthest to the nearest, to within a step, and none is lost.
#[test]
fn water_is_painted_from_its_far_side_to_its_near_one() {
    let e = Registry::embedded()
        .emitters()
        .iter()
        .find(|e| e.mesh == Some(ShapeName::Curl))
        .unwrap();
    let shape = sea::shape(ShapeName::Curl).unwrap();
    let (mut out, view) = (FxGeometry::default(), view());
    write::mesh_effect(&mut out, e, &still(), &shape, &view, 0.0);
    assert_eq!(out.indices.len(), shape.indices.len());
    let far: Vec<f32> = out
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|face| {
            let middle: Vec3 = face
                .iter()
                .map(|k| Vec3::from(out.positions[*k as usize]))
                .sum();
            (middle / 3.0).distance(view.eye)
        })
        .collect();
    let (near, away) = far
        .iter()
        .fold((f32::MAX, 0.0_f32), |(n, a), d| (n.min(*d), a.max(*d)));
    for pair in far.windows(2) {
        assert!(pair[1] <= pair[0] + (away - near) / 40.0, "{pair:?}");
    }
    let mut faces = out.indices.as_chunks::<3>().0.to_vec();
    let mut whole = shape.indices.as_chunks::<3>().0.to_vec();
    faces.sort_unstable();
    whole.sort_unstable();
    assert_eq!(faces, whole);
}
