//! The wake of a blade (ADR 0144): a strip between where a weapon's edge
//! was over the last moments, drawn by ribbon emitters like any other
//! effect. `spell_vfx::blades` says where the blade was; nothing here knows
//! about weapons.
use bevy::prelude::*;

use super::{Emitter, Fx, FxGeometry, Paint, Registry, look, noise_origin, tiled, torn};

/// Where a blade was: its end at the guard, its tip, and how long ago (s).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Edge {
    pub heel: Vec3,
    pub tip: Vec3,
    pub age: f32,
}

/// Wakes a frame may have, and the edges of all of them together: the
/// swings' and the weapon glows' trails (ADR 0150).
const WAKES: usize = 64;
const EDGES: usize = WAKES * 24;
/// Drawn between two edges, so a fast cut seen a few times stays round, and
/// lanes across it: its guard end goes a shorter way than its tip, and a few
/// large faces would shear what is painted on them.
const STEPS: usize = 8;
const LANES: usize = 6;

/// One emitter's wake this frame: its edges are a run of [`Wakes::edges`].
#[derive(Clone, Copy, Debug)]
struct Wake {
    emitter: u16,
    middle: Vec3,
    first: usize,
    len: usize,
    colors: [Vec3; 3],
    seed: u32,
    /// What its emitters' sizes and offsets are in: metres for a swing's,
    /// the blade's length for a glow's trail.
    scale: f32,
}

/// This frame's wakes.
#[derive(Clone, Debug)]
pub(super) struct Wakes {
    list: Vec<Wake>,
    edges: Vec<Edge>,
}

impl Default for Wakes {
    fn default() -> Self {
        Self {
            list: Vec::with_capacity(WAKES),
            edges: Vec::with_capacity(EDGES),
        }
    }
}

impl Wakes {
    pub(super) fn clear(&mut self) {
        self.list.clear();
        self.edges.clear();
    }

    /// Each wake's number, its emitter and where it is.
    pub(super) fn elements(&self) -> impl Iterator<Item = (u32, u16, Vec3)> + '_ {
        self.list
            .iter()
            .enumerate()
            .map(|(n, wake)| (n as u32, wake.emitter, wake.middle))
    }

    pub(super) fn emitter(&self, n: u32) -> u16 {
        self.list[n as usize].emitter
    }

    /// Writes wake `n` into `out`: across the blade, its middle `offset`
    /// (its second number) from the tip toward the guard when below 0, as
    /// wide and as coloured as its emitter's curves say from now back to
    /// its `life`. It begins in a point `tip` metres long. A torn one turns
    /// toward `eye` where the blade was seen end on ([`torn::turned`]).
    pub(super) fn draw(&self, n: u32, e: &Emitter, eye: Vec3, out: &mut FxGeometry) {
        let wake = &self.list[n as usize];
        let edges = &self.edges[wake.first..wake.first + wake.len];
        let life = e.life[0].max(0.02);
        // From the newest that is gone, so the end fades instead of jumping
        // from one edge to the next.
        let from = edges
            .iter()
            .rposition(|edge| edge.age >= life)
            .unwrap_or_default();
        let mut edges = &edges[from..];
        let torn = e.paint == Paint::Torn;
        let all = edges.len();
        if torn {
            edges = &edges[..torn::stroke_of(edges)];
        }
        if edges.len() < 2 {
            return;
        }
        let hot = e.hot.resolve(&wake.colors);
        let noise = noise_origin(wake.seed);
        let scale = wake.scale;
        let tiles = if e.uv_metres > 0.0 {
            1.0 / e.uv_metres
        } else {
            e.uv_tile[0]
        };
        let base = out.positions.len() as u32;
        let (mut gone, mut last) = (0.0, edges[0].tip);
        let count = (edges.len() - 1) * STEPS + 1;
        // As far as its tip went, near enough: a chord from edge to edge.
        let whole: f32 = if torn {
            let chords = edges.windows(2).map(|two| two[0].tip.distance(two[1].tip));
            chords.sum::<f32>().max(1e-3)
        } else {
            0.0
        };
        let thin = torn::slender(e, whole / scale);
        let (side, rooms) = if torn {
            (
                torn::side(edges, eye),
                torn::rooms(edges, edges.len() < all),
            )
        } else {
            (1.0, [0.0; torn::MOST])
        };
        for k in 0..count {
            let edge = between(edges, k as f32 / STEPS as f32);
            let t = (edge.age / life).clamp(0.0, 1.0);
            gone += edge.tip.distance(last);
            last = edge.tip;
            let taper = if e.tip > 0.0 {
                (gone / (e.tip * scale)).min(1.0).sqrt()
            } else {
                1.0
            };
            let along = (edge.tip - edge.heel).normalize_or(Vec3::Y);
            let centre = edge.tip + along * e.offset.y * scale;
            let half = along * e.size.at(t) * scale * taper * 0.5;
            let mut shown = look(e, e.color_at(&wake.colors, t), hot, (edge.age, t), 1.0);
            // How far along it is, from its tail to its head.
            let (mut at, mut across) = (0.0, half);
            if torn {
                at = (gone / whole).min(1.0);
                let x = k as f32 / STEPS as f32;
                let turned = torn::turned(along, way(edges, x), eye - edge.tip, side);
                let wide = half.dot(along) * torn::width(e, at, thin);
                across = turned * wide.min(torn::room(&rooms, x) * 0.5);
                shown.params[1] =
                    1.0 - (1.0 - shown.params[1]) * (1.0 - e.tail_dissolve * (1.0 - at));
            }
            for lane in 0..=LANES {
                let v = lane as f32 / LANES as f32;
                // A torn one narrows toward the line its outer edge took.
                let (place, uv, streaked) = if torn {
                    let (uv, streaked) = torn::uvs(e, at, gone, v);
                    (centre + half - across * 2.0 * v, uv, streaked)
                } else {
                    (
                        centre + half * (1.0 - 2.0 * v),
                        Vec2::new(gone * tiles, v * e.uv_tile[1]),
                        Vec2::new(gone * 0.5, v) * e.noise_scale,
                    )
                };
                out.positions.push(place.to_array());
                out.uvs.push(uv.to_array());
                out.noise_uvs.push((noise + streaked).to_array());
                out.bodies.push(shown.body);
                out.hots.push(shown.hot);
                out.params.push(shown.params);
                out.sheets.push(tiled(shown.sheet));
            }
            if k > 0 {
                let row = LANES as u32 + 1;
                for lane in 0..LANES as u32 {
                    let b = base + row * k as u32 + lane;
                    let a = b - row;
                    out.indices
                        .extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
                }
            }
        }
    }
}

/// Which way the tip went `x` edges along `edges`.
pub(super) fn way(edges: &[Edge], x: f32) -> Vec3 {
    let last = (edges.len() - 1) as f32;
    let [a, b] = [x - 0.5, x + 0.5].map(|x| through(edges, x.clamp(0.0, last), |edge| edge.tip));
    b - a
}

/// The edge `x` edges along `edges`, on a smooth curve through them.
fn between(edges: &[Edge], x: f32) -> Edge {
    let n = (x as usize).min(edges.len() - 2);
    let (b, c) = (edges[n].age, edges[n + 1].age);
    Edge {
        heel: through(edges, x, |edge| edge.heel),
        tip: through(edges, x, |edge| edge.tip),
        age: b + (c - b) * (x - n as f32),
    }
}

/// `of` the edges, `x` edges along them, on that curve.
fn through(edges: &[Edge], x: f32, of: impl Fn(&Edge) -> Vec3) -> Vec3 {
    let last = edges.len() - 1;
    let n = (x as usize).min(last - 1);
    let u = x - n as f32;
    let [a, b, c, d] = [n.saturating_sub(1), n, n + 1, (n + 2).min(last)].map(|i| of(&edges[i]));
    ((b * 2.0)
        + (c - a) * u
        + (a * 2.0 - b * 5.0 + c * 4.0 - d) * u * u
        + (b * 3.0 - a - c * 3.0 + d) * u * u * u)
        * 0.5
}

impl Fx {
    /// Queues the wake of a blade that was at `edges` (the oldest first)
    /// for each emitter of `list`, its sizes and offsets times `scale`.
    pub(crate) fn wake(
        &mut self,
        registry: &Registry,
        list: &[u16],
        edges: &[Edge],
        colors: [Vec3; 3],
        (seed, scale): (u32, f32),
    ) {
        for &emitter in list {
            if registry.emitters().get(usize::from(emitter)).is_none()
                || edges.len() < 2
                || self.wakes.list.len() >= WAKES
                || self.wakes.edges.len() + edges.len() > EDGES
            {
                continue;
            }
            let first = self.wakes.edges.len();
            self.wakes.edges.extend_from_slice(edges);
            self.wakes.list.push(Wake {
                emitter,
                middle: edges[edges.len() / 2].tip,
                first,
                len: edges.len(),
                colors,
                seed: super::hash(seed, u32::from(emitter)),
                scale,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell_vfx::fx_data::Blend;

    /// A blade 0.3 m long swept a quarter of the way round, newest last.
    fn swept(count: usize) -> Vec<Edge> {
        (0..count)
            .map(|k| {
                let angle = k as f32 / (count - 1) as f32 * std::f32::consts::FRAC_PI_2;
                let way = Vec3::new(angle.cos(), 1.0, angle.sin());
                Edge {
                    heel: way * Vec3::new(0.7, 1.0, 0.7),
                    tip: way,
                    age: (count - 1 - k) as f32 * 0.016,
                }
            })
            .collect()
    }

    /// The Nightblade's dark strip, wide and long enough to measure and in
    /// the plain paint, for tests to paint anew.
    fn strip() -> Emitter {
        let registry = Registry::embedded();
        let class = arena_sim::classes::Class::from_id("nightblade").unwrap();
        let moments = registry.swing(class).unwrap().fx.as_ref().unwrap();
        let of = |&index: &u16| registry.emitters()[usize::from(index)];
        let mut wakes = moments.wake.iter().map(of);
        let shipped = wakes.find(|e| e.blend == Blend::Alpha).unwrap();
        Emitter {
            paint: Paint::Sprite,
            profile: 0.0,
            life: [0.36; 2],
            ..shipped
        }
    }

    fn torn_strip() -> Emitter {
        Emitter {
            paint: Paint::Torn,
            profile: 1.0,
            tail_dissolve: 0.6,
            ..strip()
        }
    }

    /// `e`'s wake along `edges`, seen from `eye`.
    fn drawn(e: &Emitter, edges: &[Edge], eye: Vec3) -> FxGeometry {
        let (mut wakes, mut out) = (Wakes::default(), FxGeometry::default());
        wakes.edges.extend_from_slice(edges);
        wakes.list.push(Wake {
            emitter: 0,
            middle: Vec3::ZERO,
            first: 0,
            len: edges.len(),
            colors: [Vec3::ONE; 3],
            seed: 7,
            scale: 1.0,
        });
        wakes.draw(0, e, eye, &mut out);
        out
    }

    const EYE: Vec3 = Vec3::new(0.0, 6.0, 6.0);
    const ROW: usize = LANES + 1;

    #[test]
    fn a_wake_drawn_with_its_sprite_knows_nothing_of_the_torn_paint() {
        let plain = strip();
        let told = Emitter {
            tail_dissolve: 0.9,
            streaks: 3.0,
            lip: 1.0,
            profile: 1.0,
            ..plain
        };
        let [a, b] = [(plain, EYE), (told, -EYE)].map(|(e, eye)| drawn(&e, &swept(20), eye));
        assert!(!a.is_empty());
        assert_eq!(a.positions, b.positions);
        assert_eq!((&a.uvs, &a.noise_uvs), (&b.uvs, &b.noise_uvs));
        assert_eq!((&a.bodies, &a.hots), (&b.bodies, &b.hots));
        assert_eq!((&a.params, &a.sheets), (&b.params, &b.sheets));
        // The shader tells the two apart by a byte no other element sets.
        assert!(a.sheets.iter().all(|sheet| *sheet == [0; 4]));
        let torn = drawn(&torn_strip(), &swept(20), EYE);
        assert!(torn.sheets.iter().all(|s| s[..2] == [0, torn::MODE]));
    }

    #[test]
    fn a_torn_wake_goes_from_its_tail_to_its_head_and_is_gone_after_its_life() {
        let e = torn_strip();
        for aged in [0.0, 0.05, 0.15, 0.3] {
            let mut edges = swept(20);
            edges.iter_mut().for_each(|edge| edge.age += aged);
            let out = drawn(&e, &edges, EYE);
            let rows: Vec<f32> = out.params.chunks(ROW).map(|row| row[0][1]).collect();
            assert!(
                rows.windows(2).all(|two| two[0] >= two[1] - 1e-5),
                "{rows:?}"
            );
            // It begins in a point and is no wider than its emitter says.
            let wide = |row: &[[f32; 3]]| Vec3::from(row[0]).distance(row[LANES].into());
            let rows: Vec<f32> = out.positions.chunks(ROW).map(wide).collect();
            assert!(rows[0] < 0.01, "{rows:?}");
            let most = (0..=10).map(|k| e.size.at(k as f32 / 10.0));
            let most = most.fold(0.0, f32::max);
            assert!(rows.iter().all(|wide| *wide < most + 1e-3), "{rows:?}");
        }
        let mut edges = swept(20);
        edges.iter_mut().for_each(|edge| edge.age += e.life[0]);
        assert!(drawn(&e, &edges, EYE).is_empty());
    }

    #[test]
    fn a_torn_wake_seen_end_on_turns_to_the_eye_and_one_seen_broadly_stays() {
        // A cut straight across, the blade upright: broad from the front,
        // a line from above.
        let edges: Vec<Edge> = (0..12)
            .map(|k| Edge {
                heel: Vec3::new(k as f32 * 0.15, 1.0, 0.0),
                tip: Vec3::new(k as f32 * 0.15, 1.35, 0.0),
                age: (11 - k) as f32 * 0.01,
            })
            .collect();
        let across = |eye: Vec3| {
            let out = drawn(&torn_strip(), &edges, eye);
            let row = out.positions.chunks(ROW).last().unwrap();
            (Vec3::from(row[0]) - Vec3::from(row[LANES])).normalize()
        };
        let front = across(Vec3::new(0.8, 1.3, 40.0));
        assert!(front.y > 0.99, "{front}");
        let above = across(Vec3::new(0.8, 40.0, 0.5));
        assert!(above.y.abs() < 0.3 && above.z.abs() > 0.9, "{above}");
    }

    #[test]
    fn a_torn_wake_ends_in_a_point_where_the_tip_turns_back() {
        let mut edges = swept(16);
        // The bearer runs on: the tip goes back the way it came.
        for k in 0..4 {
            let mut edge = edges[14 - k];
            (edge.tip.y, edge.heel.y, edge.age) = (1.3, 1.0, 0.0);
            edges.push(edge);
        }
        let whole = edges.len();
        assert_eq!(torn::stroke_of(&edges), 16);
        let out = drawn(&torn_strip(), &edges, EYE);
        assert!(out.positions.len() / ROW < (whole - 1) * STEPS);
        let end = out.positions.chunks(ROW).last().unwrap();
        assert!(Vec3::from(end[0]).distance(end[LANES].into()) < 0.03);
        // A blade held still by a hit pause ends nothing.
        let mut held = swept(16);
        held.extend([held[15]; 3]);
        assert_eq!(torn::stroke_of(&held), held.len());
        let out = drawn(&torn_strip(), &held, EYE);
        assert!(out.positions.iter().flatten().all(|x| x.is_finite()));
    }

    /// The CPU cost of six swings at once, as shipped and torn: run with
    /// `--ignored --nocapture`.
    #[test]
    #[ignore = "a timing to read, not a check"]
    fn cost_of_six_swings() {
        let hair = Emitter {
            blend: Blend::Add,
            ..torn_strip()
        };
        for (what, list) in [
            ("shipped", vec![strip(); 3]),
            ("torn", vec![torn_strip(), hair]),
        ] {
            let edges = swept(12);
            let mut out = FxGeometry::default();
            let mut wakes = Wakes::default();
            let start = std::time::Instant::now();
            for _ in 0..2_000 {
                out.clear();
                wakes.clear();
                for seed in 0..6 {
                    for _ in &list {
                        wakes.edges.extend_from_slice(&edges);
                        wakes.list.push(Wake {
                            emitter: 0,
                            middle: Vec3::ZERO,
                            first: wakes.edges.len() - edges.len(),
                            len: edges.len(),
                            colors: [Vec3::ONE; 3],
                            seed,
                            scale: 1.0,
                        });
                    }
                }
                for n in 0..wakes.list.len() {
                    wakes.draw(n as u32, &list[n % list.len()], EYE, &mut out);
                }
            }
            let each = start.elapsed().as_secs_f64() * 1000.0 / 2_000.0;
            println!("{what}: {} vertices, {each:.4} ms", out.positions.len());
        }
    }

    #[test]
    fn a_wake_is_round_between_the_edges_it_was_seen_at() {
        let edges = swept(4);
        for k in 0..=30 {
            let edge = between(&edges, k as f32 / 10.0);
            let reach = edge.tip.xz().length();
            assert!((0.98..1.02).contains(&reach), "{k}: {reach}");
        }
        assert_eq!(between(&edges, 0.0).tip, edges[0].tip);
        assert!(between(&edges, 3.0).tip.abs_diff_eq(edges[3].tip, 1e-5));
    }

    #[test]
    fn a_wake_lies_on_the_blade_and_its_room_never_grows() {
        let registry = Registry::embedded();
        let class = arena_sim::classes::Class::from_id("nightblade").unwrap();
        let moments = registry.swing(class).unwrap().fx.as_ref().unwrap();
        let (mut fx, mut out) = (Fx::new(8, 8, 8), FxGeometry::default());
        let room = (fx.wakes.list.capacity(), fx.wakes.edges.capacity());
        for seed in 0..40 {
            fx.wake(
                registry,
                &moments.wake,
                &swept(24),
                moments.colors,
                (seed, 1.0),
            );
        }
        assert_eq!((fx.wakes.list.capacity(), fx.wakes.edges.capacity()), room);
        assert_eq!(fx.wakes.list.len(), WAKES);
        for (n, emitter, _) in fx.wakes.elements() {
            let e = &registry.emitters()[usize::from(emitter)];
            fx.wakes.draw(n, e, Vec3::new(0.0, 5.0, 6.0), &mut out);
        }
        assert!(!out.is_empty());
        assert!(out.positions.iter().flatten().all(|x| x.is_finite()));
        // On the sweep of its tip, no farther off than its emitters say.
        let off = moments
            .wake
            .iter()
            .map(|&emitter| {
                let e = &registry.emitters()[usize::from(emitter)];
                let widest = (0..=10).map(|k| e.size.at(k as f32 / 10.0));
                e.offset.y.abs() + widest.fold(0.0, f32::max) * 0.5
            })
            .fold(0.0, f32::max);
        for p in &out.positions {
            let reach = Vec2::new(p[0], p[2]).length();
            assert!((reach - 1.0).abs() < off + 0.02, "{reach}");
        }
        // One edge is no wake, and a new frame starts without any.
        fx.update(0.016, registry.emitters(), |_, _, _, _| None);
        fx.wake(
            registry,
            &moments.wake,
            &swept(24)[..1],
            moments.colors,
            (1, 1.0),
        );
        assert_eq!(fx.wakes.elements().count(), 0);
    }
}
