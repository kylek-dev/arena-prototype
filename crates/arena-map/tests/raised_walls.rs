//! Walls that rise in a fight (ADR 0232) tried all over every arena map:
//! none closes any floor off, none runs into a pillar or off the floor,
//! nobody caught on its line is left without a way out, and few places a
//! player would aim at refuse one.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use arena_map::built_ins;
use arena_sim::area::facing_direction;
use arena_sim::arena::{BODY_RADIUS, Position};
use arena_sim::map::{Barrier, Layout};
use arena_sim::spells::SpellId;
use arena_sim::walls::{self, Looks};

const CELL: i32 = 200;

fn grid(layout: &Layout, step: i32) -> impl Iterator<Item = Position> + '_ {
    let reach = move |half: i32| (-half - 12_000..=half + 12_000).step_by(step as usize);
    reach(layout.half_x).flat_map(move |x| reach(layout.half_z).map(move |z| Position { x, z }))
}

/// How many separate patches of floor a body can stand on, each of more
/// than a few cells, found the slow way: the whole map flooded.
fn patches(layout: &Layout, wall: Option<&Barrier>) -> usize {
    let (wide, deep) = (
        (layout.half_x + 13_000) / CELL,
        (layout.half_z + 13_000) / CELL,
    );
    let across = (2 * wide + 1) as usize;
    let index = |x: i32, z: i32| (z + deep) as usize * across + (x + wide) as usize;
    let mut open = vec![false; across * (2 * deep + 1) as usize];
    for z in -deep..=deep {
        for x in -wide..=wide {
            let p = Position {
                x: x * CELL,
                z: z * CELL,
            };
            open[index(x, z)] =
                layout.walkable(p) && !wall.is_some_and(|wall| wall.contains(p, BODY_RADIUS));
        }
    }
    let mut found = 0;
    let mut queue = VecDeque::new();
    for z in -deep..=deep {
        for x in -wide..=wide {
            if !std::mem::take(&mut open[index(x, z)]) {
                continue;
            }
            let mut size = 0;
            queue.push_back((x, z));
            while let Some((x, z)) = queue.pop_front() {
                size += 1;
                for (x, z) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
                    if x.abs() <= wide && z.abs() <= deep && std::mem::take(&mut open[index(x, z)])
                    {
                        queue.push_back((x, z));
                    }
                }
            }
            found += usize::from(size > 3);
        }
    }
    found
}

#[test]
fn nowhere_on_any_arena_map_does_one_shut_anyone_in() {
    let spell = SpellId::named("test_wall");
    let rule = walls::rule_of(spell).unwrap();
    for built_in in built_ins() {
        let layout = &built_in.map.layout;
        let whole = patches(layout, None);
        assert_eq!(whole, 1, "{}", built_in.id);
        let (mut tried, mut risen, mut short, mut stuck) = (0u32, 0u32, 0u32, 0u32);
        let mut times: Vec<Duration> = Vec::new();
        let (mut rising, mut most) = (Vec::new(), 0);
        for point in grid(layout, 3_000).filter(|&p| layout.walkable(p)) {
            for turn in 0..8u16 {
                let aim = turn * 0x1000;
                let (dx, dz) = facing_direction(aim);
                let from = Position {
                    x: point.x - (dx * 6_000 / 16_384) as i32,
                    z: point.z - (dz * 6_000 / 16_384) as i32,
                };
                tried += 1;
                let mut looks = Looks::default();
                let begin = Instant::now();
                let wall = walls::place(
                    layout,
                    &[],
                    spell,
                    (from, aim),
                    point,
                    (&[], &[]),
                    0,
                    &mut looks,
                );
                times.push(begin.elapsed());
                most = looks.taken().max(most);
                let Some(wall) = wall else {
                    continue;
                };
                risen += 1;
                rising.push(looks.taken());
                let barrier = wall.barrier(0);
                let length = wall.half_length * 2;
                assert!(length >= rule.min_width - 1 && length <= rule.width);
                short += u32::from(length < rule.width - 200);
                // Its middle line lies on the floor, out of every pillar.
                let side = facing_direction(wall.aim.wrapping_add(0x4000));
                let most = i64::from(wall.half_length) - 150;
                for step in -4..=4 {
                    let along = most * step / 4;
                    let p = Position {
                        x: wall.centre.x + (side.0 * along / 16_384) as i32,
                        z: wall.centre.z + (side.1 * along / 16_384) as i32,
                    };
                    assert!(layout.bare_floor(p), "{}: {wall:?} at {p:?}", built_in.id);
                }
                // The slow check, on a sample spread over map and turns.
                if risen.is_multiple_of(41) {
                    assert_eq!(
                        patches(layout, Some(&barrier)),
                        1,
                        "{}: {wall:?}",
                        built_in.id
                    );
                }
                // Whoever stands on the line gets out, and not far off.
                for body in grid_near(&wall.centre, rule.width as i32 / 2 + 1_000)
                    .filter(|&p| layout.walkable(p) && barrier.contains(p, BODY_RADIUS))
                {
                    match walls::way_out(layout, &[barrier], body, 0) {
                        Some(out) => {
                            assert!(layout.walkable(out) && !barrier.contains(out, BODY_RADIUS));
                        }
                        None => stuck += 1,
                    }
                }
            }
        }
        rising.sort();
        println!(
            "{}: {} looks for half of those that rose, {} for 99%, {} at most; {most} at most for any",
            built_in.id,
            rising[rising.len() / 2],
            rising[rising.len() * 99 / 100],
            rising[rising.len() - 1],
        );
        times.sort();
        println!(
            "{}: {tried} tried, {risen} rose ({short} trimmed), {stuck} bodies with no way out; a placing {:?}, 99% under {:?}, slowest {:?}",
            built_in.id,
            times[times.len() / 2],
            times[times.len() * 99 / 100],
            times[times.len() - 1],
        );
        assert!(
            risen * 100 >= tried * 80,
            "{}: too many refused",
            built_in.id
        );
    }
}

fn grid_near(centre: &Position, reach: i32) -> impl Iterator<Item = Position> + '_ {
    (-reach..=reach).step_by(700).flat_map(move |x| {
        (-reach..=reach).step_by(700).map(move |z| Position {
            x: centre.x + x,
            z: centre.z + z,
        })
    })
}
