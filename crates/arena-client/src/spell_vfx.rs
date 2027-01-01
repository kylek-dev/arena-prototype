//! Spell visuals (ADR 0122): every spell's look comes from the registry
//! (`assets/data/visuals/`, [`registry`]) by its data `vfx_id`, or its
//! school's default. Presentation only: the rules have already resolved
//! everything drawn here, and nothing feeds back into the simulation.
//!
//! Two sources drive it. Events start short effects kept in [`Effects`]:
//! a spell landing on a unit (a hit or heal, an aura or control it lays,
//! an interrupt; drawn once a tick however many of these it sends) flies a
//! projectile or bursts, a hit may draw the lightning beam
//! ([`crate::lightning`]), an instant cast flashes on the caster's hand and
//! a teleport leaves a streak, a strain's jump threads from the carrier to
//! its new host (ADR 0116), a link moving health pulses from the unit that
//! moved it to the one that received it (ADR 0113: Kinbond, Communion of
//! Blood, Exchanged Hearts), and a cast paid in health bleeds on its caster
//! (the registry's `costs`, ADR 0108). An aura its caster did not just cast (a zone's,
//! a reactive proc's on the unit that set it off, a jumped copy) only
//! flares on its bearer, a proc's in the registry's `procs` look. The
//! server's state drives the lasting parts each frame: a cast glow while a
//! unit casts or channels, motes while it bears an aura, a glyph in each
//! ground area (and in a timed cast's circle at its ground point while it
//! runs: Brimwater), a trail while a unit is moved, and the registry's
//! `tempo.beat` motes under a fighter while its beat is open (ADR 0108:
//! the Tidesinger's Call and Response). Every effect list has a
//! fixed capacity from the registry's limits (the oldest goes first), and
//! all of it is written into one additive, unlit mesh rebuilt in reused
//! buffers: no entity or allocation churn, no lights, one draw. (The
//! second generation, `fx`, has a few lights and a second mesh of its own.)
//!
//! A look may also sweep a weapon's arc around its caster, tint itself
//! apart from its school and ask the caster's character for a clip
//! (ADR 0127); a class's weapon swings draw their own look the same way,
//! and so do a summoned unit's (its claw), with a burst as it rises and
//! motes marking its body while it stands (the registry's `units`); a
//! companion's order shows as a sign above it to everyone, and to its
//! owner also as motes on the unit the order marks and a burst as each
//! order is given (ADR 0111). An instant zone spell that neither hits nor
//! heals itself gestures on its zone's first pulse; each later pulse
//! bursts like a pulse over time, with no flash or gesture from its caster.
//!
//! Hiding (ADR 0109, 0112): nothing is drawn for a unit this player must
//! not see. The server already drops events naming a hidden unit; here a
//! projectile and a beam also need their caster shown (both ways, for one
//! that returns), an impact its unit, and a cast glow, swing, aura or trail
//! its unit. A ground glyph follows its area's ring: everyone sees a ground
//! area where it was placed, a hidden owner's included (ADR 0112). So do
//! ground anchors (ADR 0117): an anchor's look's motes about it, and a
//! flaring anchor's spell glyph round it (the Riftcaller's Tears).
pub(crate) mod blades;
pub(crate) mod candles;
mod drawing;
mod edges;
mod effects;
mod events;
pub(crate) mod flames;
mod frame_build;
pub(crate) mod fx;
pub(crate) mod fx_data;
mod geometry;
pub(crate) mod glows;
pub(crate) mod palms;
pub(crate) mod registry;
pub(crate) mod skin;
#[cfg(test)]
mod tests;
pub(crate) mod tow;
pub(crate) mod visual_files;
pub(crate) mod walls;
pub(crate) mod weapon_tint;

#[cfg(test)]
pub(crate) use drawing::step_for_tests;
pub(crate) use drawing::{Drawn, View, draw, spawn};
use effects::push_capped;
pub(crate) use effects::{Effects, Gesture, Guest, Of, Spot};
use events::aura_look;
pub(crate) use events::{
    on_applied, on_blow, on_broken, on_completed, on_despawned, on_dispelled, on_displaced,
    on_interrupt, on_opened, on_parried, on_refreshed, on_spread, on_struck, on_summoned,
    on_swapped, on_transferred, purges, push_zap, stance as swaps, transfers,
};
pub(crate) use frame_build::circle;
use frame_build::{aura_seed, borne_salt, ground_seed, on, phase_light, place_seed};

/// How far ground glyphs sit above the floor: over the ground areas'
/// decals (ADR 0102), under the reticle.
const GLYPH_LIFT: f32 = 0.018;
/// Points a movement trail keeps (one sampled per few centimetres moved).
const TRAIL_POINTS: usize = 16;
