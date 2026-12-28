//! Where the blade of a weapon swing has been (ADR 0144), for the wake its
//! look draws behind it (`wake` in assets/data/visuals/).
//!
//! It follows the weapon as it is drawn, so the wake lies where the blade
//! went whatever clip swung it, on the run as standing. Only while the clip
//! cuts ([`SwingClip::cut`]): a blade raised or brought home draws nothing.
//! A clip that does not say when it cuts (the greatsword's) cuts while the
//! tip is fast, just after a blow ([`Blade::fast`]).
//! Presentation only, and nothing for a unit this player must not see.
//!
//! [`SwingClip::cut`]: crate::swing_clip::SwingClip::cut
use bevy::prelude::*;

use super::{fx::Edge, registry::Registry};
use crate::{
    Practice,
    character_animation::Controller,
    held_weapon::{Hand, HeldWeapon},
};

/// Edges kept of one cut, and the least time between two (s).
const EDGES: usize = 24;
const APART: f32 = 1.0 / 90.0;
/// Seconds after which an edge is forgotten; no wake lives longer.
pub(crate) const LONGEST: f32 = 0.6;
/// How long after a blow (ticks) a clip without a cut of its own may still
/// be swinging, and how fast (m/s) the tip then moves beside its bearer.
const SWINGS_FOR: u64 = 15;
const FAST: f32 = 1.8;

/// One unit's blade over its last cut, the oldest edge first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Blade {
    edges: [Edge; EDGES],
    len: usize,
    cutting: bool,
    /// The tip beside its bearer last frame.
    tip: Option<Vec3>,
    /// Seconds until the blade is on its target ([`Controller::until_strike`]).
    pub(crate) until: f32,
}

impl Blade {
    pub(crate) fn edges(&self) -> &[Edge] {
        &self.edges[..self.len]
    }

    /// Whether the tip, now `tip` from its bearer, moved like a swing's in
    /// the last `dt`.
    fn fast(&mut self, dt: f32, tip: Vec3) -> bool {
        let last = self.tip.replace(tip);
        last.is_some_and(|last| dt > 0.0 && last.distance(tip) >= FAST * dt)
    }

    /// `dt` later, the blade's guard and tip being `at` while it cuts.
    pub(super) fn step(&mut self, dt: f32, at: Option<(Vec3, Vec3)>) {
        for edge in &mut self.edges[..self.len] {
            edge.age += dt;
        }
        if at.is_some() && !self.cutting || self.len > 0 && self.edges[self.len - 1].age > LONGEST {
            self.len = 0;
        }
        self.cutting = at.is_some();
        let Some((heel, tip)) = at else {
            return;
        };
        // The newest one is the blade itself; it stays when it is far
        // enough in time from the one before.
        let moves = self.len >= 2 && self.edges[self.len - 2].age < APART;
        if !moves {
            if self.len == EDGES {
                self.edges.copy_within(1.., 0);
                self.len -= 1;
            }
            self.len += 1;
        }
        self.edges[self.len - 1] = Edge {
            heel,
            tip,
            age: 0.0,
        };
    }
}

/// Follows the blades as this frame draws them.
pub(crate) fn follow(
    time: Res<Time>,
    net: Res<crate::Net>,
    mut practice: ResMut<Practice>,
    bodies: Query<&Controller>,
    weapons: Query<(&HeldWeapon, &ChildOf, &GlobalTransform)>,
) {
    let registry = Registry::embedded();
    let practice = &mut *practice;
    let spectates = net
        .session
        .as_ref()
        .is_some_and(crate::network::Session::is_spectator);
    practice.vfx.own = (!spectates).then_some(0);
    let count = practice.arena.fighters().len().min(crate::MAX_ACTORS);
    if practice.vfx.blades.len() < count {
        practice.vfx.blades.resize(count, Blade::default());
    }
    for actor in 0..practice.vfx.blades.len() {
        let wake = practice
            .arena
            .fighters()
            .get(actor)
            .filter(|fighter| fighter.unit.is_none())
            .and_then(|fighter| registry.swing(fighter.class)?.fx.as_ref())
            .filter(|moments| !moments.wake.is_empty());
        let body = bodies
            .iter()
            .find(|body| body.actor() == actor)
            .filter(|_| practice.shows(actor));
        let pose = body.and_then(Controller::swing);
        let tick = practice.arena.tick();
        let late = practice
            .vfx
            .swung(actor)
            .is_some_and(|at| tick.saturating_sub(at) <= SWINGS_FOR);
        let at = wake.and_then(|moments| {
            let hand = match pose {
                Some(pose) => pose.cuts().then_some(pose.swing.hand)?,
                None => (body.is_some() && late).then_some(Hand::Right)?,
            };
            let (_, _, at) = weapons.iter().find(|(weapon, parent, _)| {
                weapon.actor() == actor && weapon.is_in(hand, parent.parent())
            })?;
            let [heel, tip] = moments.blade;
            Some((
                at.transform_point(Vec3::Y * heel),
                at.transform_point(Vec3::Y * tip),
            ))
        });
        // It hangs in the air while the blow holds its body.
        let dt = if practice.vfx.holds(actor) {
            0.0
        } else {
            time.delta_secs()
        };
        let bearer = practice.arena.fighters().get(actor);
        let bearer = bearer.map_or(Vec3::ZERO, |fighter| crate::world(fighter.position));
        let blade = &mut practice.vfx.blades[actor];
        let at = match (pose, at) {
            (None, Some((_, tip))) => at.filter(|_| blade.fast(dt, tip - bearer)),
            _ => {
                blade.tip = None;
                at
            }
        };
        blade.until = body.map_or(0.0, Controller::until_strike);
        blade.step(dt, at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> Option<(Vec3, Vec3)> {
        Some((Vec3::X * x, Vec3::new(x, 0.3, 0.0)))
    }

    #[test]
    fn only_a_fast_tip_swings_when_its_clip_does_not_say() {
        let mut blade = Blade::default();
        assert!(!blade.fast(0.016, Vec3::ZERO), "nothing to measure yet");
        assert!(blade.fast(0.016, Vec3::X * 0.1));
        assert!(!blade.fast(0.016, Vec3::X * 0.11));
    }

    #[test]
    fn a_cut_leaves_its_edges_until_they_are_old_and_the_next_starts_afresh() {
        let mut blade = Blade::default();
        for k in 0..8 {
            blade.step(0.016, at(k as f32));
        }
        assert_eq!(blade.edges().len(), 8);
        assert_eq!(blade.edges()[7].age, 0.0);
        assert!((blade.edges()[0].age - 7.0 * 0.016).abs() < 1e-5);
        // Over: they age where they are.
        blade.step(0.1, None);
        assert_eq!(blade.edges().len(), 8);
        assert!((blade.edges()[7].age - 0.1).abs() < 1e-6);
        // Never joined to the next cut.
        blade.step(0.016, at(50.0));
        assert_eq!(blade.edges().len(), 1);
        blade.step(0.016, None);
        blade.step(LONGEST, None);
        assert!(blade.edges().is_empty());
    }

    #[test]
    fn a_fast_screen_keeps_the_same_stretch_of_the_cut() {
        let mut blade = Blade::default();
        for k in 0..60 {
            blade.step(1.0 / 360.0, at(k as f32));
        }
        let edges = blade.edges();
        assert!(edges.len() <= EDGES);
        assert!(edges[0].age > 0.15, "{}", edges[0].age);
        assert_eq!(edges.last().unwrap().tip.x, 59.0);
        assert!(edges.windows(2).all(|pair| pair[0].age > pair[1].age));
    }
}
