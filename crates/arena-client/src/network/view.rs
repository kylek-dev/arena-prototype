//! What is drawn of a match: others between two snapshots, the player's own
//! fighter as predicted.

use arena_protocol::FighterScore;
use arena_sim::arena::{Combatant, Occupant, RoundResult, Slot};
use bevy::math::Vec3;

use crate::network::events::{Shown, own_cast_event};
use crate::network::{Phase, Session, yaw};
/// Corrections larger than this (metres) snap instead of easing.
pub(super) const CORRECTION_SNAP: f32 = 2.0;
/// Seconds over which a prediction correction fades (time constant).
const CORRECTION_FADE: f64 = 0.08;

/// Beyond this many ticks of error the view clock snaps instead of easing.
const SNAP: f64 = 15.0;

/// The authoritative state to show this frame, in local indices.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The snapshot at or before the view tick: the rules state the HUD
    /// reads (health, cooldowns, range).
    pub tick: u64,
    pub fighters: Vec<Combatant>,
    pub connected: Vec<bool>,
    /// Stealthed enemies the server hides from this player (ADR 0112):
    /// hidden in either snapshot the view spans. Never drawn, targeted or
    /// listed; their `fighters` entry is a hidden form.
    pub hidden: Vec<bool>,
    pub result: Option<RoundResult>,
    /// Authoritative end-of-match per-seat totals in local actor order.
    pub scoreboard: Option<Vec<FighterScore>>,
    /// World positions in metres, interpolated toward the next snapshot.
    pub positions: Vec<Vec3>,
    /// Headings in radians, interpolated the short way round.
    pub facings: Vec<f32>,
    /// Events whose tick the view has just passed, oldest first.
    pub shown: Vec<Shown>,
    /// The combat log's events (ADR 0123) whose tick the view has just
    /// passed, oldest first, with that tick.
    pub logged: Vec<(u64, crate::combat_log::Logged)>,
    /// A hub world's slots in local order and next fighter id (`None` in a
    /// match): who stands where, their teams, and which slots are vacant.
    pub world: Option<(Vec<Slot>, u32)>,
}

impl Session {
    /// Advances the view clock by `dt` seconds and returns what to show.
    pub fn view(&mut self, dt: f64, now: f64) -> Option<View> {
        if let Some(own) = self.own.as_mut() {
            own.offset *= (-dt / CORRECTION_FADE).exp() as f32;
        }
        let rate = self.tick_rate.rate();
        let newest = self.snapshots.back()?;
        let newest_u64 = newest.tick;
        let oldest = self.snapshots.front()?.tick as f64;
        let newest_tick = newest_u64 as f64;
        // Where the view should be: behind the server's estimated clock by the
        // adaptive interpolation delay (ADR 0049).
        let delay = self.interp_delay.delay_ticks();
        let target = (newest_tick + (now - self.newest_at) * rate - delay).max(oldest);
        let mut tick = match self.view_tick {
            Some(tick) if (target - tick).abs() < SNAP => {
                // Run at real time, then ease a tenth of the remaining error
                // per frame so jitter never makes the view jump.
                let advanced = tick + dt * rate;
                advanced + (target - advanced) * 0.1
            }
            _ => target,
        };
        if tick > newest_tick {
            self.stats.underruns += 1;
            if self.phase == Phase::Playing && newest_u64 > 0 {
                self.interp_delay.observe_underrun(newest_u64);
            }
            tick = newest_tick;
        }
        self.view_tick = Some(tick);
        self.stats.delay_ms = (newest_tick + (now - self.newest_at) * rate - tick) / rate * 1000.0;

        let after = self
            .snapshots
            .iter()
            .position(|snapshot| snapshot.tick as f64 > tick);
        let (a, b) = match after {
            Some(0) => (0, 0),
            Some(index) => (index - 1, index),
            None => (self.snapshots.len() - 1, self.snapshots.len() - 1),
        };
        // Older snapshots are no longer needed.
        for _ in 0..a {
            self.snapshots.pop_front();
        }
        let (a, b) = (&self.snapshots[0], &self.snapshots[b - a]);
        if self.phase == Phase::Playing && a.tick > 0 {
            self.last_view_tick = self.last_view_tick.max(a.tick);
        }
        let span = (b.tick - a.tick) as f64;
        let fraction = if span > 0.0 {
            ((tick - a.tick as f64) / span).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        // In a world, a slot that was vacant or held by someone else in the
        // older snapshot is drawn where it is now, never glided across.
        let same_holder = |index: usize| match (&a.world, &b.world) {
            (Some((from, _)), Some((to, _))) => from
                .get(index)
                .zip(to.get(index))
                .is_some_and(|(from, to)| from.occupant != Occupant::Vacant && from.id == to.id),
            _ => true,
        };
        let positions = a
            .fighters
            .iter()
            .zip(&b.fighters)
            .enumerate()
            .map(|(index, (from, to))| {
                // A unit coming out of hiding (ADR 0112) is drawn where it
                // is, never glided from nowhere.
                let same_hiding = a.hidden.get(index) == b.hidden.get(index);
                if same_holder(index) && same_hiding && b.teleported & (1 << index) == 0 {
                    place(from).lerp(place(to), fraction)
                } else {
                    place(to)
                }
            })
            .collect();
        let facings = a
            .fighters
            .iter()
            .zip(&b.fighters)
            .map(|(from, to)| {
                let turn = to.facing.wrapping_sub(from.facing) as i16;
                yaw(from.facing) + f32::from(turn) / 65536.0 * std::f32::consts::TAU * fraction
            })
            .collect();
        // The player's own casts, cooldowns and resource are not drawn in
        // the world, so they skip the interpolation delay: the cast bar and
        // action bar follow the newest snapshot (still the server's state).
        let mut fighters = a.fighters.clone();
        let fresh = (!self.spectator)
            .then(|| self.snapshots.back()?.fighters.first().cloned())
            .flatten();
        if let (Some(fresh), Some(own)) = (fresh, fighters.first_mut()) {
            let merged = with_own_combat(own.clone(), &fresh);
            if merged.is_valid(a.fighters.len()) {
                *own = merged;
            }
        }
        // Events show once the view has passed the tick they happened on;
        // the player's own cast starting or ending shows with the fresh
        // state above, so its bar never vanishes before the ending plays.
        let mut shown = Vec::new();
        let passed = tick.floor() as u64;
        let spectator = self.spectator;
        self.events.retain(|&(at, event)| {
            let due = at < passed || (!spectator && own_cast_event(event));
            if due {
                shown.push(event);
            }
            !due
        });
        let mut logged = Vec::new();
        while self.logged.front().is_some_and(|&(at, _)| at < passed) {
            logged.extend(self.logged.pop_front());
        }
        Some(View {
            tick: a.tick,
            fighters,
            connected: a.connected.clone(),
            hidden: (0..a.fighters.len())
                .map(|index| {
                    a.hidden.get(index).copied().unwrap_or(false)
                        || b.hidden.get(index).copied().unwrap_or(false)
                })
                .collect(),
            result: a.result,
            scoreboard: a.scoreboard.clone(),
            positions,
            facings,
            shown,
            logged,
            world: a.world.clone(),
        })
    }
}

/// `view` with the player's own combat timers and resource taken from
/// `fresh`, the newest snapshot's state of the same fighter.
fn with_own_combat(view: Combatant, fresh: &Combatant) -> Combatant {
    Combatant {
        resources: fresh.resources,
        gcd_remaining: fresh.gcd_remaining,
        lockouts: fresh.lockouts,
        cooldowns: fresh.cooldowns.clone(),
        active_cast: fresh.active_cast,
        buffered_cast: fresh.buffered_cast,
        swing_remaining: fresh.swing_remaining,
        engaged: fresh.engaged,
        ..view
    }
}

/// The visual correction left after a reconcile: a large one snaps, unless
/// the predicted fighter is under a timed move (ADR 0106), whose start the
/// prediction learns a round trip late: that eases, so a knockback, pull,
/// charge, leap or dash slides into place rather than jumping. A teleport
/// leaves no move, so it snaps. A fighter standing on the floor or on a
/// block (ADR 0141) is drawn exactly at that height: a correction never
/// leaves it floating or sinking while the offset fades.
pub(super) fn settle(offset: Vec3, predicted: Option<&Combatant>, grounded: bool) -> Vec3 {
    let moving = predicted.is_some_and(|fighter| fighter.motion.is_some());
    if offset.length() > CORRECTION_SNAP && !moving {
        Vec3::ZERO
    } else if grounded {
        Vec3::new(offset.x, 0.0, offset.z)
    } else {
        offset
    }
}

pub(super) fn place(fighter: &Combatant) -> Vec3 {
    Vec3::new(
        fighter.position.x as f32 / 1000.0,
        fighter.height as f32 / 1000.0,
        fighter.position.z as f32 / 1000.0,
    )
}
