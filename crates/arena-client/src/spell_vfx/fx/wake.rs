//! The wake of a blade (ADR 0144): a strip between where a weapon's edge
//! was over the last moments, drawn by ribbon emitters like any other
//! effect. `spell_vfx::blades` says where the blade was; nothing here knows
//! about weapons.
use bevy::prelude::*;

use super::{Emitter, Fx, FxGeometry, Registry, look, noise_origin, tiled};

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
    /// its `life`. It begins in a point `tip` metres long.
    pub(super) fn draw(&self, n: u32, e: &Emitter, out: &mut FxGeometry) {
        let wake = &self.list[n as usize];
        let edges = &self.edges[wake.first..wake.first + wake.len];
        let life = e.life[0].max(0.02);
        // From the newest that is gone, so the end fades instead of jumping
        // from one edge to the next.
        let from = edges
            .iter()
            .rposition(|edge| edge.age >= life)
            .unwrap_or_default();
        let edges = &edges[from..];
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
            let shown = look(e, e.color_at(&wake.colors, t), hot, (edge.age, t), 1.0);
            for lane in 0..=LANES {
                let v = lane as f32 / LANES as f32;
                out.positions
                    .push((centre + half * (1.0 - 2.0 * v)).to_array());
                out.uvs.push([gone * tiles, v * e.uv_tile[1]]);
                out.noise_uvs
                    .push((noise + Vec2::new(gone * 0.5, v) * e.noise_scale).to_array());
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

/// The edge `x` edges along `edges`, on a smooth curve through them.
fn between(edges: &[Edge], x: f32) -> Edge {
    let last = edges.len() - 1;
    let n = (x as usize).min(last - 1);
    let u = x - n as f32;
    let [a, b, c, d] = [n.saturating_sub(1), n, n + 1, (n + 2).min(last)].map(|i| edges[i]);
    let through = |of: fn(&Edge) -> Vec3| {
        let [a, b, c, d] = [a, b, c, d].map(|edge| of(&edge));
        ((b * 2.0)
            + (c - a) * u
            + (a * 2.0 - b * 5.0 + c * 4.0 - d) * u * u
            + (b * 3.0 - a - c * 3.0 + d) * u * u * u)
            * 0.5
    };
    Edge {
        heel: through(|edge| edge.heel),
        tip: through(|edge| edge.tip),
        age: b.age + (c.age - b.age) * u,
    }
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
            fx.wakes.draw(n, e, &mut out);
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
