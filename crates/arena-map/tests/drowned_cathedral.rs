//! What the Drowned Cathedral's layout promises: fair by a half turn, no
//! view from gate to gate, everything reachable and nothing to get stuck on.
use arena_map::{MapFile, built_in};
use arena_sim::{
    arena::{BODY_RADIUS, MOVE_PER_TICK, Position},
    map::{Edge, Layout},
};

fn cathedral() -> &'static MapFile {
    &built_in("drowned-cathedral").unwrap().map
}

fn turned(p: Position) -> Position {
    Position { x: -p.x, z: -p.z }
}

fn walkable(layout: &Layout) -> Vec<Position> {
    let reach = |half: i32| (-half - 12_000..=half + 12_000).step_by(500);
    reach(layout.half_x)
        .flat_map(|x| reach(layout.half_z).map(move |z| Position { x, z }))
        .filter(|&p| layout.walkable(p))
        .collect()
}

#[test]
fn turned_half_round_it_is_the_same_place_for_the_other_team() {
    let layout = &cathedral().layout;
    let mut covers: Vec<_> = layout.pillars.iter().collect();
    let mut other: Vec<_> = layout.pillars.clone();
    for cover in &mut other {
        cover.center = turned(cover.center);
    }
    let mut other: Vec<_> = other.iter().collect();
    let order = |list: &mut Vec<&arena_sim::map::Pillar>| {
        list.sort_by_key(|p| (p.center.x, p.center.z, p.half_x, p.half_z));
    };
    order(&mut covers);
    order(&mut other);
    assert_eq!(covers, other);
    let theirs: Vec<_> = layout.spawns(1).into_iter().map(turned).collect();
    assert_eq!(layout.spawns(0), theirs);
    // And every place one can stand has its partner.
    for p in walkable(layout) {
        assert!(layout.walkable(turned(p)), "{p:?}");
    }
}

#[test]
fn the_starts_lie_aside_and_no_line_joins_the_two_gates() {
    let layout = &cathedral().layout;
    let gate = |edge: Edge| -> Vec<Position> {
        let room = layout.rooms.iter().find(|room| room.edge == edge).unwrap();
        assert_ne!(room.offset, 0, "not opposite each other");
        let half = room.width / 2;
        (-half..=half)
            .step_by(250)
            .map(|along| layout.edge_point(edge, room.offset + along, 0))
            .collect()
    };
    let (north, south) = (gate(Edge::North), gate(Edge::South));
    for &from in &south {
        for &to in &north {
            assert!(!layout.line_of_sight(from, to), "{from:?} sees {to:?}");
        }
    }
    for from in layout.spawns(0) {
        for to in layout.spawns(1) {
            assert!(!layout.line_of_sight(from, to));
        }
    }
}

#[test]
fn every_place_is_reachable_and_cover_is_near() {
    let layout = &cathedral().layout;
    let places = walkable(layout);
    assert!(places.len() > 20_000, "{}", places.len());
    assert!(layout.all_reachable(layout.spawns(0)[0], &places));
    // No spot is farther than 19 m from cover: short casts, quick breaks.
    let far = places
        .iter()
        .filter(|p| p.x.abs() <= layout.half_x && p.z.abs() <= layout.half_z)
        .map(|p| {
            let away = |cover: &arena_sim::map::Pillar| {
                p.distance_squared(cover.center).isqrt() - i64::from(cover.half_z)
            };
            layout.pillars.iter().map(away).min().unwrap()
        })
        .max()
        .unwrap();
    assert!(far < 20_000, "{far}");
    // Between any two covers three bodies pass side by side.
    for (i, a) in layout.pillars.iter().enumerate() {
        for b in &layout.pillars[i + 1..] {
            let gap = a.center.distance_squared(b.center).isqrt()
                - i64::from(a.half_x)
                - i64::from(b.half_x);
            assert!(gap > i64::from(6 * BODY_RADIUS), "{gap}");
        }
    }
}

/// Bodies run at every cover from 72 directions and up to 4 m off its
/// middle: none ends up inside one, and whoever is stopped can leave.
#[test]
fn nobody_gets_stuck_on_a_cover() {
    let layout = &cathedral().layout;
    let step = |degrees: f64| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Position {
            x: (cos * f64::from(MOVE_PER_TICK)) as i32,
            z: (sin * f64::from(MOVE_PER_TICK)) as i32,
        }
    };
    let mut stopped = 0;
    for cover in &layout.pillars {
        for turn in 0..72 {
            let degrees = f64::from(turn) * 5.0;
            let way = step(degrees);
            let side = step(degrees + 90.0);
            for off in (-16..=16).step_by(4) {
                // Ten metres out, `off` steps of a quarter metre aside.
                let mut at = Position {
                    x: cover.center.x - way.x * 42 + side.x * off,
                    z: cover.center.z - way.z * 42 + side.z * off,
                };
                if !layout.walkable(at) {
                    continue;
                }
                for _ in 0..100 {
                    let next = layout.step_at(at, way, 0);
                    assert!(layout.walkable(next), "inside at {next:?}");
                    if next == at {
                        break;
                    }
                    at = next;
                }
                if layout.stops(at, way, 0) {
                    stopped += 1;
                    let leaves = [90.0, -90.0].into_iter().any(|turn| {
                        let mut out = at;
                        for _ in 0..30 {
                            out = layout.step_at(out, step(degrees + turn), 0);
                        }
                        out.distance_squared(at) > 3_000 * 3_000
                    });
                    assert!(leaves, "stuck at {at:?} going {degrees}");
                }
            }
        }
    }
    assert!(stopped > 500, "the runs did reach the covers: {stopped}");
}

#[test]
fn only_the_bell_is_low() {
    let map = cathedral();
    for (index, cover) in map.layout.pillars.iter().enumerate() {
        let bell = cover.center == Position { x: 0, z: 0 };
        assert_eq!(map.pillar_height(index) < 10.0, bell);
    }
}
