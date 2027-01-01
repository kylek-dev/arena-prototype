//! Match wire protocol (ADR 0044, ADR 0048, `docs/PROTOCOL.md`).
//!
//! Every WebSocket binary frame holds exactly one message encoded with
//! `postcard`. Decoding is strict and bounded: oversized frames, trailing
//! bytes, unknown variants and over-long or out-of-bounds fields are errors,
//! never panics. Clients send intent only; nothing here lets a client name an
//! actor or claim a position, health, resource, cast progress or cooldown.
//! The JSON rendering is for diagnostics and is never accepted on the wire.

pub mod cooldowns;
pub mod delta;
pub mod prediction;

pub use cooldowns::WireCooldowns;

use arena_sim::anchors::{Anchor, AnchorKind, Flare, MAX_FIGHTER_ANCHORS};
use arena_sim::arena::{
    ActiveCastState, ActorInput, Arena, ArenaEvent, AuraRemoval, Axes, BufferedCast, CastAction,
    Combatant, Displacement, Engaged, InterruptReason, Interrupter, MAX_PREPARATION_TICKS,
    MAX_ROSTER, MAX_ROUND_TICKS, Occupant, Position, Rejection, Resisted, Resources, RoundResult,
    Rules, Slot, Source, WallChange, ground_point_in_bounds, max_cast_buffer_ticks,
};
use arena_sim::auras::{Aura, Auras, MAX_AURAS, MAX_SPELL_EFFECTS, aura_spec};
use arena_sim::classes::Class;
use arena_sim::diminishing::{DR_KINDS, Diminishing, DrEntry, DrKind};
use arena_sim::resources::{Beat, Tempo};
use arena_sim::schools::{Lockouts, School};
use arena_sim::spells::{Control, MAX_RESOURCES, SpellEffect, SpellId};
use arena_sim::stats::StatPoints;
use arena_sim::zones::{GroundArea, MAX_FIGHTER_AREAS, Stage};
use serde::{Deserialize, Serialize};

mod versions;
pub use versions::*;
mod identity;
pub use identity::*;
mod client;
pub use client::*;
mod server;
pub use server::*;
mod snapshot;
pub use snapshot::*;
mod fighter;
pub use fighter::*;
mod privacy;
pub use privacy::*;
mod events;
pub use events::*;

/// Largest frame a client may send (2 KiB since protocol 51: a `Hello`
/// carries a ticket of up to [`MAX_TICKET`] and a look).
pub const MAX_CLIENT_FRAME: usize = 2048;
/// Largest frame the server sends (protocol 22, ADR 0100): a full hub
/// world with full kits cooling down was about 17 KiB at worst then, and
/// 30,503 bytes with every fighter's fixture kit of 74 abilities cooling
/// down at protocol 30 (32,291 counting two-byte spell indices). Since
/// protocol 31 only the recipient's own kit is sent (ADR 0109): one
/// player's view of a full world, with a move, every lockable school
/// locked and the longest resource timing on every fighter, is 19,065
/// bytes (20,597 counting two-byte spell indices, measured by
/// `the_largest_world_snapshot_fits_a_frame`); a full 3v3 snapshot is far
/// smaller. At protocol 33 (ADR 0111: an anchor on every area) they are
/// 19,485 (21,017) bytes, and the largest match with summons, a companion
/// on every player among them, 17,715 (19,247). At protocol 38 (ADR 0117:
/// four flaring ground anchors at the far corner on every player) they
/// are 22,704 (24,412) and 18,381 (20,089). At protocol 45 (ADR 0110
/// amended: a world of 64, 20 players, 8 practice posts and 36 pets; each
/// post with a full set of the widest shields, every diminishing-returns
/// window, lockouts, tempo and anchors, at full health and waiting; each
/// pet with what a unit may hold: full shields, every window and a move)
/// the largest world is 28,853 (30,741) bytes, 2,027 under the limit, and
/// the largest match with summons 20,498 (22,206). With a wall on every player (ADR 0232)
/// they are 30,138 (32,036), 732 under the limit, and 21,062 (22,770).
/// The server never sends a larger frame.
pub const MAX_SERVER_FRAME: usize = 32 * 1024;
/// Largest join ticket accepted in `Hello` (and `Restyle`): 1,280 bytes
/// since protocol 51, when tickets began to carry the holder's
/// [`Cosmetics`] (at worst about 1,100 bytes with a glow on both hands of
/// every class; ADR 0151).
pub const MAX_TICKET: usize = 1280;
/// Longest pre-round countdown a server announces: a minute.
pub const MAX_COUNTDOWN_TICKS: u16 = 60 * arena_sim::TICKS_PER_SECOND as u16;
/// Most fighters a match snapshot may describe (3v3).
pub const MAX_FIGHTERS: usize = 6;
const _: () = assert!(MAX_FIGHTERS == arena_sim::map::MAX_TEAM * 2);
/// Most fighters a hub world's snapshot may describe (ADR 0057).
pub const MAX_WORLD_FIGHTERS: usize = MAX_ROSTER;
/// Most fighters a match's snapshot holds (ADR 0110): its players and
/// their summons, within the match roster (44, unchanged when the hub's
/// grew to 64).
pub const MAX_MATCH_FIGHTERS: usize = arena_sim::arena::MAX_MATCH_ROSTER;
const _: () = assert!(MAX_WORLD_FIGHTERS <= u8::MAX as usize);
/// Most events one snapshot may carry; the server sends more snapshots
/// rather than exceed it.
pub const MAX_EVENTS: usize = 256;
/// Maximum byte length of any identifier inside [`WireAppearance`].
pub const MAX_APPEARANCE_ID: usize = 32;
/// Maximum part-group choices inside [`WireAppearance`].
pub const MAX_APPEARANCE_GROUPS: usize = 24;
/// Maximum material-variant choices inside [`WireAppearance`].
pub const MAX_APPEARANCE_VARIANTS: usize = 8;

/// The version of the combat data this build embeds, as [`Welcome::data`]
/// carries it.
pub fn data_version() -> u64 {
    arena_sim::data::CombatData::embedded().version()
}

fn encode<T: Serialize>(message: &T) -> Vec<u8> {
    // Only allocation failure can fail here: every type is plain data.
    // Pre-sizing avoids repeated small reallocations on common frames.
    postcard::to_extend(message, Vec::with_capacity(32)).expect("protocol messages always encode")
}

fn decode<'a, T: Deserialize<'a>>(frame: &'a [u8], limit: usize) -> Result<T, DecodeError> {
    if frame.is_empty() {
        return Err(DecodeError::Empty);
    }
    if frame.len() > limit {
        return Err(DecodeError::Oversized);
    }
    match postcard::take_from_bytes(frame) {
        Ok((message, [])) => Ok(message),
        _ => Err(DecodeError::Malformed),
    }
}

fn debug_json<T: Serialize>(message: &T) -> String {
    serde_json::to_string(message).expect("protocol messages always render as JSON")
}

#[cfg(test)]
mod tests;
