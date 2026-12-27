//! Tongues of flame (ADR 0171, amended 2026-12-25): strips facing the camera, each along a
//! spine of its own, that `fx.wesl` fills with moving fire worked out from
//! numbers. No sprite: a tongue never repeats, and is as sharp close by as
//! far off. `spell_vfx::flames` says where they burn; they go into the one
//! effect mesh, sorted with everything else in it.
use bevy::prelude::*;

use super::{Fx, FxGeometry, View};

/// Points along a tongue, root to tip.
pub(crate) const SPINE: usize = 9;
/// Tongues a frame may draw: six burning bodies' and some to spare.
pub(super) const TONGUES: usize = 128;
/// What the grid of a vertex's sheet says for a tongue (`FLAME` in
/// `fx.wesl`): no sheet has as many cells a side.
const FLAME: u8 = 64;

/// One tongue this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tongue {
    pub spine: [Vec3; SPINE],
    /// Metres: how wide its strip is (the fire fills about half of it), and
    /// how long the fire in it is.
    pub width: f32,
    pub length: f32,
    /// Its body's and its heart's colour, linear, with their brightness.
    pub body: Vec3,
    pub hot: Vec3,
    /// How strongly it shows, 0 to 1, and how much it hides what is behind.
    pub strength: f32,
    pub cover: f32,
    /// Its own number, and the seconds its fire has run.
    pub seed: f32,
    pub clock: f32,
}

/// This frame's tongues.
#[derive(Clone, Debug)]
pub(super) struct Tongues(Vec<Tongue>);

impl Default for Tongues {
    fn default() -> Self {
        Self(Vec::with_capacity(TONGUES))
    }
}

impl Tongues {
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// Each tongue's number and where it is.
    pub(super) fn elements(&self) -> impl Iterator<Item = (u32, Vec3)> + '_ {
        self.0
            .iter()
            .enumerate()
            .map(|(n, tongue)| (n as u32, tongue.spine[SPINE / 2]))
    }

    /// Writes tongue `n` into `out`: a strip across the eye's line, its UV
    /// -1 to 1 across and 0 at the root to 1 at the tip.
    pub(super) fn draw(&self, n: u32, view: &View, out: &mut FxGeometry) {
        let tongue = &self.0[n as usize];
        let base = out.positions.len() as u32;
        let mut side = view.right;
        for (k, &point) in tongue.spine.iter().enumerate() {
            let below = tongue.spine[k.saturating_sub(1)];
            let above = tongue.spine[(k + 1).min(SPINE - 1)];
            // Seen end on it keeps the last side, and never flips over.
            let turned = (above - below)
                .cross(point - view.eye)
                .try_normalize()
                .unwrap_or(side);
            side = if turned.dot(side) < 0.0 {
                -turned
            } else {
                turned
            };
            for across in [-1.0, 1.0] {
                let at = point + side * across * tongue.width * 0.5;
                out.positions.push(at.to_array());
                out.uvs.push([across, k as f32 / (SPINE - 1) as f32]);
                out.noise_uvs.push([tongue.seed, tongue.clock]);
                out.bodies
                    .push(tongue.body.extend(tongue.strength).to_array());
                out.hots.push(tongue.hot.extend(0.0).to_array());
                out.params
                    .push([0.0, tongue.length, tongue.width, tongue.cover]);
                out.sheets.push([FLAME, 0, 0, 0]);
            }
            if k > 0 {
                let at = base + 2 * k as u32;
                out.indices
                    .extend_from_slice(&[at - 2, at - 1, at + 1, at - 2, at + 1, at]);
            }
        }
    }
}

impl Fx {
    /// Queues a tongue of flame for this frame; none past the cap, nor one
    /// too faint or small to see.
    pub(crate) fn tongue(&mut self, tongue: Tongue) {
        let seen = tongue.strength > 0.01 && tongue.length > 0.02 && tongue.width > 0.005;
        if seen && self.tongues.0.len() < TONGUES {
            self.tongues.0.push(tongue);
        }
    }

    /// The tongues queued this frame.
    #[cfg(test)]
    pub(crate) fn tongues(&self) -> &[Tongue] {
        &self.tongues.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn burning() -> Tongue {
        Tongue {
            spine: std::array::from_fn(|k| Vec3::new(0.0, k as f32 * 0.1, 0.0)),
            width: 0.4,
            length: 0.8,
            body: Vec3::ONE,
            hot: Vec3::ONE,
            strength: 1.0,
            cover: 0.8,
            seed: 0.3,
            clock: 1.0,
        }
    }

    #[test]
    fn a_tongue_is_a_strip_across_the_eyes_line_as_wide_as_it_says() {
        let (mut fx, mut out) = (Fx::new(4, 4, 4), FxGeometry::default());
        fx.tongue(burning());
        let view = View {
            eye: Vec3::new(0.0, 0.4, 5.0),
            right: Vec3::X,
            up: Vec3::Y,
            ground: Default::default(),
        };
        fx.tongues.draw(0, &view, &mut out);
        assert_eq!(out.positions.len(), 2 * SPINE);
        assert_eq!(out.indices.len(), 6 * (SPINE - 1));
        for pair in out.positions.chunks(2) {
            let [a, b] = [pair[0], pair[1]].map(Vec3::from);
            assert!((a.distance(b) - 0.4).abs() < 1e-5);
            assert!((a - b).z.abs() < 1e-5 && (a - b).y.abs() < 1e-5);
        }
        assert!(out.sheets.iter().all(|sheet| sheet[0] == FLAME));
    }

    #[test]
    fn faint_tongues_are_left_out_and_the_list_never_grows() {
        let mut fx = Fx::new(4, 4, 4);
        fx.tongue(Tongue {
            strength: 0.0,
            ..burning()
        });
        assert!(fx.tongues().is_empty());
        let room = fx.tongues.0.capacity();
        for _ in 0..2 * TONGUES {
            fx.tongue(burning());
        }
        assert_eq!(fx.tongues().len(), TONGUES);
        assert_eq!(fx.tongues.0.capacity(), room);
    }
}
