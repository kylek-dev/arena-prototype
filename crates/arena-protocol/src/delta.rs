//! Lossless delta codec for [`Snapshot`] streams.
//!
//! A field-mask + timer-decay-predicted delta of one snapshot against the
//! previous one. Matches use it offline only (`arena-bot` measures what it
//! would save); hub worlds send it live inside
//! [`crate::ServerMessage::WorldDelta`] (ADR 0057's last step), where a
//! world's snapshots, filtered per player, are the larger stream.

use serde::{Deserialize, Serialize};

use crate::cooldowns::{CooldownList, take_cooldown_list};
use crate::{
    DecodeError, FighterScore, FighterState, MAX_EVENTS, MAX_MATCH_FIGHTERS, MAX_SERVER_FRAME,
    MAX_WORLD_FIGHTERS, Snapshot, TickEvent, WireAnchors, WireAreas, WireAuras, WireBufferedCast,
    WireCast, WireClass, WireDiminishing, WireLockouts, WireMotion, WireResources, WireResult,
    WireRoster, WireStats, WireTempo, valid_snapshot,
};

/// Bitmask flags for [`FighterDelta`]. Most frequently changing fields occupy
/// bits 0..=6 so ordinary ground-combat ticks encode the mask as 1 varint byte.
pub const MASK_DX: u32 = 1 << 0;
pub const MASK_DZ: u32 = 1 << 1;
pub const MASK_DFACING: u32 = 1 << 2;
/// Any resource changed: the whole resource list follows (ADR 0094).
pub const MASK_RESOURCE: u32 = 1 << 3;
pub const MASK_HEALTH: u32 = 1 << 4;
pub const MASK_GCD: u32 = 1 << 5;
pub const MASK_COOLDOWNS: u32 = 1 << 6;
pub const MASK_ACTIVE_CAST: u32 = 1 << 7;
pub const MASK_DHEIGHT: u32 = 1 << 8;
pub const MASK_DVEL: u32 = 1 << 9;
pub const MASK_DMOMENTUM: u32 = 1 << 10;
/// The lockouts differ from the previous snapshot's after plain countdown
/// (an interrupt locked a school; the whole list follows, ADR 0107,
/// protocol 29).
pub const MASK_LOCKOUT: u32 = 1 << 11;
pub const MASK_CONNECTED_FLIP: u32 = 1 << 12;
pub const MASK_BUFFERED_CAST: u32 = 1 << 13;
/// Auras differ from the previous snapshot's after plain decay (ADR 0064).
pub const MASK_AURAS: u32 = 1 << 14;
/// The class changed (a hub slot holding someone new, ADR 0095); encoded
/// first, before the fields it gives meaning to.
pub const MASK_CLASS: u32 = 1 << 15;
/// Diminishing returns differ from the previous snapshot's after plain
/// decay (ADR 0098, protocol 20; the mask became a `u32`, whose varint is
/// byte for byte the old `u16`'s below this bit).
pub const MASK_DR: u32 = 1 << 16;
/// The swing timer did not simply count down (a swing restarted it;
/// ADR 0099, protocol 21).
pub const MASK_SWING: u32 = 1 << 17;
/// The enemy the fighter's weapon is engaged with changed (ADR 0099,
/// protocol 21).
pub const MASK_ENGAGED: u32 = 1 << 18;
/// The telegraphs and zones differ from the previous snapshot's after plain
/// countdown (one acted, began, ended, or its slots changed; ADR 0102,
/// protocol 24).
pub const MASK_AREAS: u32 = 1 << 19;
/// The timed move differs from the previous snapshot's after plain
/// countdown (one began, ended early or changed; ADR 0106, protocol 28).
pub const MASK_MOTION: u32 = 1 << 20;
/// The resource timing differs from the previous snapshot's after plain
/// countdown (a hold restarted, a beat began or ended early; ADR 0108,
/// protocol 30).
pub const MASK_TEMPO: u32 = 1 << 21;
/// A summon's own state changed, or the fighter became or stopped being one
/// (ADR 0110, protocol 32).
pub const MASK_UNIT: u32 = 1 << 22;
/// The fighter became or stopped being hidden from the recipient (a
/// stealthed enemy beyond its detection radius, ADR 0112, protocol 35):
/// the flag flips; its fields change as any field does.
pub const MASK_HIDDEN_FLIP: u32 = 1 << 23;
/// The ground anchors differ from the previous snapshot's after plain
/// countdown (one opened, closed or began to flare; ADR 0117, protocol
/// 38).
pub const MASK_ANCHORS: u32 = 1 << 24;
/// The stat points changed (ADR 0168, protocol 54).
pub const MASK_STATS: u32 = 1 << 25;
/// The wall it raised changed (ADR 0232): raised, struck or gone. Its ticks
/// are the arena's own, so a standing one costs nothing.
pub const MASK_WALL: u32 = 1 << 26;
/// Every bit a mask may set.
const MASK_ALL: u32 = (MASK_WALL << 1) - 1;

/// Per-field change counters accumulated across consecutive snapshots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldChangeCounts {
    /// Total fighter-ticks compared against a prior snapshot.
    pub fighter_ticks: u64,
    pub position_changed: u64,
    pub facing_changed: u64,
    pub vertical_or_momentum_changed: u64,
    pub health_changed: u64,
    pub resource_changed: u64,
    /// Fighter-ticks where any timer (GCD/lockout/cooldown) changed raw value.
    pub timers_raw_changed: u64,
    /// Fighter-ticks where any timer deviated from normal `-tick_delta` decay.
    pub timers_unexpected_changed: u64,
    /// Fighter-ticks where `active_cast` changed raw value (including tickdown).
    pub active_cast_raw_changed: u64,
    /// Fighter-ticks where `active_cast` deviated from normal `-tick_delta` decay.
    pub active_cast_unexpected_changed: u64,
    pub connected_changed: u64,
}

impl FieldChangeCounts {
    pub fn merge(&mut self, other: Self) {
        self.fighter_ticks += other.fighter_ticks;
        self.position_changed += other.position_changed;
        self.facing_changed += other.facing_changed;
        self.vertical_or_momentum_changed += other.vertical_or_momentum_changed;
        self.health_changed += other.health_changed;
        self.resource_changed += other.resource_changed;
        self.timers_raw_changed += other.timers_raw_changed;
        self.timers_unexpected_changed += other.timers_unexpected_changed;
        self.active_cast_raw_changed += other.active_cast_raw_changed;
        self.active_cast_unexpected_changed += other.active_cast_unexpected_changed;
        self.connected_changed += other.connected_changed;
    }
}

/// Exact `postcard` byte-size breakdown of one encoded [`SnapshotDelta`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeltaSize {
    /// Total wire bytes of the `SnapshotDelta` frame (including `hash` and `events`).
    pub total_bytes: usize,
    /// Portion of `total_bytes` spent encoding the 64-bit state `hash`.
    pub hash_bytes: usize,
    /// Portion of `total_bytes` spent encoding `events` (including length prefix).
    pub events_bytes: usize,
}

/// Lossless delta for one fighter relative to `prev` after `tick_delta` ticks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FighterDelta {
    pub mask: u32,
    pub class: WireClass,
    pub dx: i32,
    pub dz: i32,
    pub dfacing: i32,
    /// Every resource value, sent whole when any changed.
    pub resources: WireResources,
    pub health: u32,
    pub gcd_remaining: u32,
    /// `(spell index, ticks)` for every cooldown that did not simply count
    /// down, in index order (a cooldown list on the wire, ADR 0093).
    pub cooldown_changes: Vec<(usize, u32)>,
    pub active_cast: Option<WireCast>,
    pub dheight: i32,
    pub dvel: i32,
    pub dmomentum: [i32; 2],
    pub lockouts: WireLockouts,
    pub buffered_cast: Option<WireBufferedCast>,
    pub auras: WireAuras,
    pub diminishing: WireDiminishing,
    pub swing_remaining: u32,
    pub engaged: Option<crate::WireEngaged>,
    pub areas: WireAreas,
    pub motion: Option<WireMotion>,
    pub tempo: WireTempo,
    pub unit: Option<crate::WireUnit>,
    pub anchors: WireAnchors,
    pub stats: WireStats,
    pub wall: Option<crate::WireWall>,
}

/// Lossless delta for one [`Snapshot`] relative to a prior snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotDelta {
    pub tick_delta: u64,
    pub ack_delta: u32,
    pub queued: u8,
    pub hash: u64,
    pub result_changed: Option<Option<WireResult>>,
    pub scoreboard_changed: Option<Option<Vec<FighterScore>>>,
    /// A hub world's roster, when it changed (someone came, went or fell).
    pub roster_changed: Option<Option<WireRoster>>,
    pub fighters: Vec<FighterDelta>,
    pub events: Vec<TickEvent>,
}

/// Zero-allocation `postcard` serializer flavor that counts exact output bytes.
#[derive(Default)]
struct CountingFlavor {
    count: usize,
}

impl postcard::ser_flavors::Flavor for CountingFlavor {
    type Output = usize;

    fn try_push(&mut self, _data: u8) -> postcard::Result<()> {
        self.count += 1;
        Ok(())
    }

    fn try_extend(&mut self, data: &[u8]) -> postcard::Result<()> {
        self.count += data.len();
        Ok(())
    }

    fn finalize(self) -> postcard::Result<Self::Output> {
        Ok(self.count)
    }
}

fn postcard_len<T: Serialize + ?Sized>(value: &T) -> usize {
    postcard::serialize_with_flavor(value, CountingFlavor::default())
        .expect("counting flavor never fails")
}

/// Expected timer value after `tick_delta` ticks of normal countdown decay.
fn expected_timer(prev: u32, tick_delta: u64) -> u32 {
    prev.saturating_sub(u32::try_from(tick_delta).unwrap_or(u32::MAX))
}

/// Expected `active_cast` after `tick_delta` ticks if uninterrupted.
fn expected_cast(prev: Option<WireCast>, tick_delta: u64) -> Option<WireCast> {
    let cast = prev?;
    let dt = u32::try_from(tick_delta).unwrap_or(u32::MAX);
    let remaining = cast.remaining_ticks.saturating_sub(dt);
    (remaining > 0).then_some(WireCast {
        remaining_ticks: remaining,
        ..cast
    })
}

/// `prev`'s auras after `tick_delta` ticks of plain decay: an aura at `r`
/// survives while `r >= tick_delta`, `tick_delta` ticks shorter (ADR 0064).
fn expected_auras(prev: WireAuras, tick_delta: u64) -> WireAuras {
    let mut auras = prev.0;
    let dt = u32::try_from(tick_delta).unwrap_or(u32::MAX);
    auras.remove_where(|aura| aura.remaining_ticks < dt);
    let decayed: Vec<_> = auras
        .iter()
        .map(|aura| arena_sim::auras::Aura {
            remaining_ticks: aura.remaining_ticks - dt,
            ..*aura
        })
        .collect();
    WireAuras(arena_sim::auras::Auras::from_list(&decayed).unwrap_or_default())
}

/// `prev`'s telegraphs and zones after `tick_delta` ticks of plain
/// countdown (ADR 0102): each `tick_delta` shorter, those that would reach
/// 0 gone (what they became is sent).
fn expected_areas(prev: &WireAreas, tick_delta: u64) -> WireAreas {
    let dt = u32::try_from(tick_delta).unwrap_or(u32::MAX);
    WireAreas(
        prev.0
            .iter()
            .filter(|area| area.remaining_ticks > dt)
            .map(|area| arena_sim::zones::GroundArea {
                remaining_ticks: area.remaining_ticks - dt,
                ..*area
            })
            .collect(),
    )
}

/// `prev`'s ground anchors after `tick_delta` ticks of plain countdown
/// (ADR 0117): an idle anchor's lifetime, a flaring one's flare, each
/// `tick_delta` shorter, those that would reach 0 gone (what closing them
/// did is sent).
fn expected_anchors(prev: &WireAnchors, tick_delta: u64) -> WireAnchors {
    let dt = u32::try_from(tick_delta).unwrap_or(u32::MAX);
    WireAnchors(
        prev.0
            .iter()
            .filter_map(|anchor| match anchor.flare {
                // `then`, not `then_some`: the subtraction must wait for
                // the test, or a move or flare ending this tick underflows.
                Some(flare) => (flare.remaining_ticks > dt).then(|| arena_sim::anchors::Anchor {
                    flare: Some(arena_sim::anchors::Flare {
                        remaining_ticks: flare.remaining_ticks - dt,
                        ..flare
                    }),
                    ..*anchor
                }),
                None => (anchor.remaining_ticks > dt).then(|| arena_sim::anchors::Anchor {
                    remaining_ticks: anchor.remaining_ticks - dt,
                    ..*anchor
                }),
            })
            .collect(),
    )
}

/// `prev`'s timed move after `tick_delta` ticks of plain countdown
/// (ADR 0106): `tick_delta` shorter, gone once it would reach 0 (a move
/// that ends early, on arrival or at a wall, is sent).
fn expected_motion(prev: Option<WireMotion>, tick_delta: u64) -> Option<WireMotion> {
    let motion = prev?;
    let dt = u32::try_from(tick_delta).unwrap_or(u32::MAX);
    (motion.remaining_ticks > dt).then(|| WireMotion {
        remaining_ticks: motion.remaining_ticks - dt,
        ..motion
    })
}

/// `prev`'s resource timing after `tick_delta` ticks of plain countdown
/// (ADR 0108): every hold `tick_delta` shorter (not below 0), the beat
/// too, gone once it would reach 0.
fn expected_tempo(prev: WireTempo, tick_delta: u64) -> WireTempo {
    WireTempo(prev.0.after(tick_delta))
}

/// `prev`'s lockouts after `tick_delta` ticks of plain countdown
/// (ADR 0107): each `tick_delta` shorter, those that would reach 0 gone.
fn expected_lockouts(prev: WireLockouts, tick_delta: u64) -> WireLockouts {
    let dt = u32::try_from(tick_delta).unwrap_or(u32::MAX);
    let mut locks = arena_sim::schools::Lockouts::EMPTY;
    for (school, ticks) in prev.0.active() {
        locks.set(school, ticks.saturating_sub(dt));
    }
    WireLockouts(locks)
}

/// `prev`'s diminishing returns after `tick_delta` ticks of plain decay: a
/// window at `t` runs on while `t > tick_delta`, `tick_delta` shorter, and
/// resets otherwise (ADR 0098).
fn expected_diminishing(prev: WireDiminishing, tick_delta: u64) -> WireDiminishing {
    let mut dr = arena_sim::diminishing::Diminishing::EMPTY;
    let dt = u32::try_from(tick_delta).unwrap_or(u32::MAX);
    for (kind, entry) in prev.0.active() {
        if entry.ticks_left > dt {
            dr.set(
                kind,
                arena_sim::diminishing::DrEntry {
                    ticks_left: entry.ticks_left - dt,
                    ..entry
                },
            );
        }
    }
    WireDiminishing(dr)
}

impl SnapshotDelta {
    /// Builds a lossless delta from `prev` to `curr` and returns per-field
    /// change counts. Returns `None` if `curr.tick < prev.tick`, the roster
    /// size changed, one is a hub world's and the other not, or the fighter
    /// count is out of bounds (`2..=MAX_MATCH_FIGHTERS` for a match, its
    /// summons included, `1..=MAX_WORLD_FIGHTERS` for a world) — caller must
    /// send a full keyframe instead.
    pub fn from_pair(prev: &Snapshot, curr: &Snapshot) -> Option<(Self, FieldChangeCounts)> {
        let count = curr.fighters.len();
        let world = curr.roster.is_some();
        let bounded = if world {
            (1..=MAX_WORLD_FIGHTERS).contains(&count)
        } else {
            (2..=MAX_MATCH_FIGHTERS).contains(&count)
        };
        if curr.tick < prev.tick
            || prev.roster.is_some() != world
            || count != prev.fighters.len()
            || !bounded
        {
            return None;
        }
        let tick_delta = curr.tick - prev.tick;
        let ack_delta = curr.ack.wrapping_sub(prev.ack);
        let result_changed = (curr.result != prev.result).then_some(curr.result);
        let scoreboard_changed =
            (curr.scoreboard != prev.scoreboard).then(|| curr.scoreboard.clone());
        let roster_changed = (curr.roster != prev.roster).then(|| curr.roster.clone());

        let mut counts = FieldChangeCounts::default();
        let mut fighters = Vec::with_capacity(curr.fighters.len());
        for (p, c) in prev.fighters.iter().zip(&curr.fighters) {
            counts.fighter_ticks += 1;
            let mut d = FighterDelta::default();
            if c.class != p.class {
                d.mask |= MASK_CLASS;
                d.class = c.class;
            }
            if c.x != p.x {
                d.mask |= MASK_DX;
                d.dx = c.x.wrapping_sub(p.x);
            }
            if c.z != p.z {
                d.mask |= MASK_DZ;
                d.dz = c.z.wrapping_sub(p.z);
            }
            if c.x != p.x || c.z != p.z {
                counts.position_changed += 1;
            }
            if c.facing != p.facing {
                d.mask |= MASK_DFACING;
                // Shortest signed wrap-around delta in `[-32768, 32767]`.
                d.dfacing = i32::from(c.facing.wrapping_sub(p.facing) as i16);
                counts.facing_changed += 1;
            }
            if c.resources != p.resources {
                d.mask |= MASK_RESOURCE;
                d.resources = c.resources;
                counts.resource_changed += 1;
            }
            if c.health != p.health {
                d.mask |= MASK_HEALTH;
                d.health = c.health;
                counts.health_changed += 1;
            }

            // Both snapshots hold one cooldown per spell of the same data.
            if c.cooldowns.0.len() != p.cooldowns.0.len() {
                return None;
            }
            let raw_timer_changed = c.gcd_remaining != p.gcd_remaining
                || c.lockouts != p.lockouts
                || c.cooldowns != p.cooldowns;
            if raw_timer_changed {
                counts.timers_raw_changed += 1;
            }
            let mut unexpected_timer = false;
            if c.gcd_remaining != expected_timer(p.gcd_remaining, tick_delta) {
                d.mask |= MASK_GCD;
                d.gcd_remaining = c.gcd_remaining;
                unexpected_timer = true;
            }
            if c.lockouts != expected_lockouts(p.lockouts, tick_delta) {
                d.mask |= MASK_LOCKOUT;
                d.lockouts = c.lockouts;
                unexpected_timer = true;
            }
            for (idx, (&now, &before)) in c.cooldowns.0.iter().zip(&p.cooldowns.0).enumerate() {
                if now != expected_timer(before, tick_delta) {
                    d.cooldown_changes.push((idx, now));
                }
            }
            if !d.cooldown_changes.is_empty() {
                d.mask |= MASK_COOLDOWNS;
                unexpected_timer = true;
            }
            if unexpected_timer {
                counts.timers_unexpected_changed += 1;
            }

            if c.active_cast != p.active_cast {
                counts.active_cast_raw_changed += 1;
            }
            if c.active_cast != expected_cast(p.active_cast, tick_delta) {
                d.mask |= MASK_ACTIVE_CAST;
                d.active_cast = c.active_cast;
                counts.active_cast_unexpected_changed += 1;
            }

            let mut vert_or_mom = false;
            if c.height != p.height {
                d.mask |= MASK_DHEIGHT;
                d.dheight = c.height.wrapping_sub(p.height);
                vert_or_mom = true;
            }
            if c.vertical_velocity != p.vertical_velocity {
                d.mask |= MASK_DVEL;
                d.dvel = c.vertical_velocity.wrapping_sub(p.vertical_velocity);
                vert_or_mom = true;
            }
            if c.momentum != p.momentum {
                d.mask |= MASK_DMOMENTUM;
                d.dmomentum = [
                    c.momentum[0].wrapping_sub(p.momentum[0]),
                    c.momentum[1].wrapping_sub(p.momentum[1]),
                ];
                vert_or_mom = true;
            }
            if vert_or_mom {
                counts.vertical_or_momentum_changed += 1;
            }
            if c.buffered_cast != p.buffered_cast {
                d.mask |= MASK_BUFFERED_CAST;
                d.buffered_cast = c.buffered_cast;
            }
            if c.auras != expected_auras(p.auras, tick_delta) {
                d.mask |= MASK_AURAS;
                d.auras = c.auras;
            }
            if c.diminishing != expected_diminishing(p.diminishing, tick_delta) {
                d.mask |= MASK_DR;
                d.diminishing = c.diminishing;
            }
            if c.swing_remaining != expected_timer(p.swing_remaining, tick_delta) {
                d.mask |= MASK_SWING;
                d.swing_remaining = c.swing_remaining;
            }
            if c.engaged != p.engaged {
                d.mask |= MASK_ENGAGED;
                d.engaged = c.engaged;
            }
            if c.areas != expected_areas(&p.areas, tick_delta) {
                d.mask |= MASK_AREAS;
                d.areas = c.areas.clone();
            }
            if c.motion != expected_motion(p.motion, tick_delta) {
                d.mask |= MASK_MOTION;
                d.motion = c.motion;
            }
            if c.tempo != expected_tempo(p.tempo, tick_delta) {
                d.mask |= MASK_TEMPO;
                d.tempo = c.tempo;
            }
            if c.unit != p.unit {
                d.mask |= MASK_UNIT;
                d.unit = c.unit;
            }
            if c.anchors != expected_anchors(&p.anchors, tick_delta) {
                d.mask |= MASK_ANCHORS;
                d.anchors = c.anchors.clone();
            }
            if c.stats != p.stats {
                d.mask |= MASK_STATS;
                d.stats = c.stats;
            }
            if c.wall != p.wall {
                d.mask |= MASK_WALL;
                d.wall = c.wall;
            }
            if c.connected != p.connected {
                d.mask |= MASK_CONNECTED_FLIP;
                counts.connected_changed += 1;
            }
            if c.hidden != p.hidden {
                d.mask |= MASK_HIDDEN_FLIP;
            }
            fighters.push(d);
        }

        Some((
            Self {
                tick_delta,
                ack_delta,
                queued: curr.queued,
                hash: curr.hash,
                result_changed,
                scoreboard_changed,
                roster_changed,
                fighters,
                events: curr.events.clone(),
            },
            counts,
        ))
    }

    /// Encodes this delta into compact `postcard` bytes with a leading message
    /// variant byte (`1u32`) matching `ServerMessage::Snapshot`'s framing cost.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(32 + self.fighters.len() * 8 + self.events.len() * 10);
        out = postcard::to_extend(
            &(
                1u32,
                self.tick_delta,
                self.ack_delta,
                self.queued,
                self.hash,
                self.result_changed,
                &self.scoreboard_changed,
                &self.roster_changed,
                self.fighters.len() as u8,
            ),
            out,
        )
        .expect("delta header always encodes");
        for f in &self.fighters {
            out = postcard::to_extend(&f.mask, out).expect("mask encodes");
            if f.mask & MASK_CLASS != 0 {
                out = postcard::to_extend(&f.class, out).expect("class encodes");
            }
            if f.mask & MASK_DX != 0 {
                out = postcard::to_extend(&f.dx, out).expect("dx encodes");
            }
            if f.mask & MASK_DZ != 0 {
                out = postcard::to_extend(&f.dz, out).expect("dz encodes");
            }
            if f.mask & MASK_DFACING != 0 {
                out = postcard::to_extend(&f.dfacing, out).expect("dfacing encodes");
            }
            if f.mask & MASK_RESOURCE != 0 {
                out = postcard::to_extend(&f.resources, out).expect("resources encode");
            }
            if f.mask & MASK_HEALTH != 0 {
                out = postcard::to_extend(&f.health, out).expect("health encodes");
            }
            if f.mask & MASK_GCD != 0 {
                out = postcard::to_extend(&f.gcd_remaining, out).expect("gcd encodes");
            }
            if f.mask & MASK_COOLDOWNS != 0 {
                out = postcard::to_extend(&CooldownList(&f.cooldown_changes), out)
                    .expect("cooldowns encode");
            }
            if f.mask & MASK_ACTIVE_CAST != 0 {
                out = postcard::to_extend(&f.active_cast, out).expect("cast encodes");
            }
            if f.mask & MASK_DHEIGHT != 0 {
                out = postcard::to_extend(&f.dheight, out).expect("dheight encodes");
            }
            if f.mask & MASK_DVEL != 0 {
                out = postcard::to_extend(&f.dvel, out).expect("dvel encodes");
            }
            if f.mask & MASK_DMOMENTUM != 0 {
                out = postcard::to_extend(&f.dmomentum, out).expect("dmomentum encodes");
            }
            if f.mask & MASK_LOCKOUT != 0 {
                out = postcard::to_extend(&f.lockouts, out).expect("lockouts encode");
            }
            if f.mask & MASK_BUFFERED_CAST != 0 {
                out = postcard::to_extend(&f.buffered_cast, out).expect("buffered cast encodes");
            }
            if f.mask & MASK_AURAS != 0 {
                out = postcard::to_extend(&f.auras, out).expect("auras encode");
            }
            if f.mask & MASK_DR != 0 {
                out = postcard::to_extend(&f.diminishing, out).expect("DR encodes");
            }
            if f.mask & MASK_SWING != 0 {
                out = postcard::to_extend(&f.swing_remaining, out).expect("swing encodes");
            }
            if f.mask & MASK_ENGAGED != 0 {
                out = postcard::to_extend(&f.engaged, out).expect("engagement encodes");
            }
            if f.mask & MASK_AREAS != 0 {
                out = postcard::to_extend(&f.areas, out).expect("areas encode");
            }
            if f.mask & MASK_MOTION != 0 {
                out = postcard::to_extend(&f.motion, out).expect("motion encodes");
            }
            if f.mask & MASK_TEMPO != 0 {
                out = postcard::to_extend(&f.tempo, out).expect("tempo encodes");
            }
            if f.mask & MASK_UNIT != 0 {
                out = postcard::to_extend(&f.unit, out).expect("unit encodes");
            }
            if f.mask & MASK_ANCHORS != 0 {
                out = postcard::to_extend(&f.anchors, out).expect("anchors encode");
            }
            if f.mask & MASK_STATS != 0 {
                out = postcard::to_extend(&f.stats, out).expect("stats encode");
            }
            if f.mask & MASK_WALL != 0 {
                out = postcard::to_extend(&f.wall, out).expect("wall encodes");
            }
        }
        postcard::to_extend(&self.events, out).expect("events encode")
    }

    /// Computes exact [`Self::encode`] wire size without allocating a frame buffer.
    pub fn encoded_size(&self) -> DeltaSize {
        let mut total = postcard_len(&(
            1u32,
            self.tick_delta,
            self.ack_delta,
            self.queued,
            self.hash,
            self.result_changed,
            &self.scoreboard_changed,
            &self.roster_changed,
            self.fighters.len() as u8,
        ));
        let hash_bytes = postcard_len(&self.hash);
        for f in &self.fighters {
            total += postcard_len(&f.mask);
            if f.mask & MASK_CLASS != 0 {
                total += postcard_len(&f.class);
            }
            if f.mask & MASK_DX != 0 {
                total += postcard_len(&f.dx);
            }
            if f.mask & MASK_DZ != 0 {
                total += postcard_len(&f.dz);
            }
            if f.mask & MASK_DFACING != 0 {
                total += postcard_len(&f.dfacing);
            }
            if f.mask & MASK_RESOURCE != 0 {
                total += postcard_len(&f.resources);
            }
            if f.mask & MASK_HEALTH != 0 {
                total += postcard_len(&f.health);
            }
            if f.mask & MASK_GCD != 0 {
                total += postcard_len(&f.gcd_remaining);
            }
            if f.mask & MASK_COOLDOWNS != 0 {
                total += postcard_len(&CooldownList(&f.cooldown_changes));
            }
            if f.mask & MASK_ACTIVE_CAST != 0 {
                total += postcard_len(&f.active_cast);
            }
            if f.mask & MASK_DHEIGHT != 0 {
                total += postcard_len(&f.dheight);
            }
            if f.mask & MASK_DVEL != 0 {
                total += postcard_len(&f.dvel);
            }
            if f.mask & MASK_DMOMENTUM != 0 {
                total += postcard_len(&f.dmomentum);
            }
            if f.mask & MASK_LOCKOUT != 0 {
                total += postcard_len(&f.lockouts);
            }
            if f.mask & MASK_BUFFERED_CAST != 0 {
                total += postcard_len(&f.buffered_cast);
            }
            if f.mask & MASK_AURAS != 0 {
                total += postcard_len(&f.auras);
            }
            if f.mask & MASK_DR != 0 {
                total += postcard_len(&f.diminishing);
            }
            if f.mask & MASK_SWING != 0 {
                total += postcard_len(&f.swing_remaining);
            }
            if f.mask & MASK_ENGAGED != 0 {
                total += postcard_len(&f.engaged);
            }
            if f.mask & MASK_MOTION != 0 {
                total += postcard_len(&f.motion);
            }
            if f.mask & MASK_TEMPO != 0 {
                total += postcard_len(&f.tempo);
            }
            if f.mask & MASK_UNIT != 0 {
                total += postcard_len(&f.unit);
            }
            if f.mask & MASK_AREAS != 0 {
                total += postcard_len(&f.areas);
            }
            if f.mask & MASK_ANCHORS != 0 {
                total += postcard_len(&f.anchors);
            }
            if f.mask & MASK_STATS != 0 {
                total += postcard_len(&f.stats);
            }
            if f.mask & MASK_WALL != 0 {
                total += postcard_len(&f.wall);
            }
        }
        let events_bytes = postcard_len(&self.events);
        total += events_bytes;
        DeltaSize {
            total_bytes: total,
            hash_bytes,
            events_bytes,
        }
    }

    /// Decodes a delta frame and reconstructs the exact [`Snapshot`] against
    /// `prev`, enforcing the same decode invariants as [`crate::ServerMessage::decode`].
    pub fn apply(prev: &Snapshot, frame: &[u8]) -> Result<Snapshot, DecodeError> {
        if frame.is_empty() {
            return Err(DecodeError::Empty);
        }
        if frame.len() > MAX_SERVER_FRAME {
            return Err(DecodeError::Oversized);
        }
        let (
            (
                variant,
                tick_delta,
                ack_delta,
                queued,
                hash,
                result_changed,
                scoreboard_changed,
                roster_changed,
                count,
            ),
            mut rest,
        ) = postcard::take_from_bytes::<(
            u32,
            u64,
            u32,
            u8,
            u64,
            Option<Option<WireResult>>,
            Option<Option<Vec<FighterScore>>>,
            Option<Option<WireRoster>>,
            u8,
        )>(frame)
        .map_err(|_| DecodeError::Malformed)?;
        if variant != 1 {
            return Err(DecodeError::Malformed);
        }
        let count = usize::from(count);
        let limit = if prev.roster.is_some() {
            MAX_WORLD_FIGHTERS
        } else {
            MAX_MATCH_FIGHTERS
        };
        if count != prev.fighters.len() || count > limit {
            return Err(DecodeError::OverLimit);
        }
        let roster = roster_changed.unwrap_or_else(|| prev.roster.clone());
        // A world stays a world, and a match a match.
        if roster.is_some() != prev.roster.is_some() {
            return Err(DecodeError::Malformed);
        }
        let tick = prev
            .tick
            .checked_add(tick_delta)
            .ok_or(DecodeError::OverLimit)?;
        let ack = prev.ack.wrapping_add(ack_delta);
        let result = result_changed.unwrap_or(prev.result);
        let scoreboard = scoreboard_changed.unwrap_or_else(|| prev.scoreboard.clone());

        let mut fighters = Vec::with_capacity(count);
        for base in &prev.fighters {
            let (mask, next) =
                postcard::take_from_bytes::<u32>(rest).map_err(|_| DecodeError::Malformed)?;
            rest = next;
            // Every bit up to `MASK_WALL` names a field; a higher one is
            // not a mask this protocol writes.
            if mask & !MASK_ALL != 0 {
                return Err(DecodeError::Malformed);
            }
            let mut f = FighterState {
                gcd_remaining: expected_timer(base.gcd_remaining, tick_delta),
                lockouts: expected_lockouts(base.lockouts, tick_delta),
                cooldowns: crate::WireCooldowns(
                    base.cooldowns
                        .0
                        .iter()
                        .map(|&cd| expected_timer(cd, tick_delta))
                        .collect(),
                ),
                active_cast: expected_cast(base.active_cast, tick_delta),
                auras: expected_auras(base.auras, tick_delta),
                diminishing: expected_diminishing(base.diminishing, tick_delta),
                swing_remaining: expected_timer(base.swing_remaining, tick_delta),
                areas: expected_areas(&base.areas, tick_delta),
                motion: expected_motion(base.motion, tick_delta),
                tempo: expected_tempo(base.tempo, tick_delta),
                anchors: expected_anchors(&base.anchors, tick_delta),
                ..base.clone()
            };
            if mask & MASK_CLASS != 0 {
                let (class, next) = postcard::take_from_bytes::<WireClass>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.class = class;
            }
            if mask & MASK_DX != 0 {
                let (dx, next) =
                    postcard::take_from_bytes::<i32>(rest).map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.x = f.x.wrapping_add(dx);
            }
            if mask & MASK_DZ != 0 {
                let (dz, next) =
                    postcard::take_from_bytes::<i32>(rest).map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.z = f.z.wrapping_add(dz);
            }
            if mask & MASK_DFACING != 0 {
                let (dfacing, next) =
                    postcard::take_from_bytes::<i32>(rest).map_err(|_| DecodeError::Malformed)?;
                rest = next;
                if !(-32_768..=32_767).contains(&dfacing) {
                    return Err(DecodeError::Malformed);
                }
                f.facing = f.facing.wrapping_add(dfacing as i16 as u16);
            }
            if mask & MASK_RESOURCE != 0 {
                let (resources, next) = postcard::take_from_bytes::<WireResources>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.resources = resources;
            }
            if mask & MASK_HEALTH != 0 {
                let (health, next) =
                    postcard::take_from_bytes::<u32>(rest).map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.health = health;
            }
            if mask & MASK_GCD != 0 {
                let (gcd, next) =
                    postcard::take_from_bytes::<u32>(rest).map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.gcd_remaining = gcd;
            }
            if mask & MASK_COOLDOWNS != 0 {
                // Bounded by the base's spells; the bit means at least one.
                let (count, next) = take_cooldown_list(rest, &mut f.cooldowns.0, true)?;
                if count == 0 {
                    return Err(DecodeError::Malformed);
                }
                rest = next;
            }
            if mask & MASK_ACTIVE_CAST != 0 {
                let (cast, next) = postcard::take_from_bytes::<Option<WireCast>>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.active_cast = cast;
            }
            if mask & MASK_DHEIGHT != 0 {
                let (dheight, next) =
                    postcard::take_from_bytes::<i32>(rest).map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.height = f.height.wrapping_add(dheight);
            }
            if mask & MASK_DVEL != 0 {
                let (dvel, next) =
                    postcard::take_from_bytes::<i32>(rest).map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.vertical_velocity = f.vertical_velocity.wrapping_add(dvel);
            }
            if mask & MASK_DMOMENTUM != 0 {
                let (dmom, next) = postcard::take_from_bytes::<[i32; 2]>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.momentum = [
                    f.momentum[0].wrapping_add(dmom[0]),
                    f.momentum[1].wrapping_add(dmom[1]),
                ];
            }
            if mask & MASK_LOCKOUT != 0 {
                let (lockouts, next) = postcard::take_from_bytes::<WireLockouts>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.lockouts = lockouts;
            }
            if mask & MASK_BUFFERED_CAST != 0 {
                let (buffered, next) = postcard::take_from_bytes::<Option<WireBufferedCast>>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.buffered_cast = buffered;
            }
            if mask & MASK_AURAS != 0 {
                let (auras, next) = postcard::take_from_bytes::<WireAuras>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.auras = auras;
            }
            if mask & MASK_DR != 0 {
                let (dr, next) = postcard::take_from_bytes::<WireDiminishing>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.diminishing = dr;
            }
            if mask & MASK_SWING != 0 {
                let (swing, next) =
                    postcard::take_from_bytes::<u32>(rest).map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.swing_remaining = swing;
            }
            if mask & MASK_ENGAGED != 0 {
                let (engaged, next) = postcard::take_from_bytes::<Option<crate::WireEngaged>>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.engaged = engaged;
            }
            if mask & MASK_AREAS != 0 {
                let (areas, next) = postcard::take_from_bytes::<WireAreas>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.areas = areas;
            }
            if mask & MASK_MOTION != 0 {
                let (motion, next) = postcard::take_from_bytes::<Option<WireMotion>>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.motion = motion;
            }
            if mask & MASK_TEMPO != 0 {
                let (tempo, next) = postcard::take_from_bytes::<WireTempo>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.tempo = tempo;
            }
            if mask & MASK_UNIT != 0 {
                let (unit, next) = postcard::take_from_bytes::<Option<crate::WireUnit>>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.unit = unit;
            }
            if mask & MASK_ANCHORS != 0 {
                let (anchors, next) = postcard::take_from_bytes::<WireAnchors>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.anchors = anchors;
            }
            if mask & MASK_STATS != 0 {
                let (stats, next) = postcard::take_from_bytes::<WireStats>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.stats = stats;
            }
            if mask & MASK_WALL != 0 {
                let (wall, next) = postcard::take_from_bytes::<Option<crate::WireWall>>(rest)
                    .map_err(|_| DecodeError::Malformed)?;
                rest = next;
                f.wall = wall;
            }
            if mask & MASK_CONNECTED_FLIP != 0 {
                f.connected = !f.connected;
            }
            if mask & MASK_HIDDEN_FLIP != 0 {
                f.hidden = !f.hidden;
            }
            fighters.push(f);
        }

        let (events, trailing) = postcard::take_from_bytes::<Vec<TickEvent>>(rest)
            .map_err(|_| DecodeError::Malformed)?;
        if !trailing.is_empty() {
            return Err(DecodeError::Malformed);
        }
        if events.len() > MAX_EVENTS {
            return Err(DecodeError::OverLimit);
        }
        let snapshot = Snapshot {
            tick,
            ack,
            queued,
            hash,
            result,
            fighters,
            scoreboard,
            roster,
            events,
        };
        if !valid_snapshot(&snapshot) {
            return Err(DecodeError::OverLimit);
        }
        Ok(snapshot)
    }
}

/// Computes exact `postcard` wire byte length of `ServerMessage::Snapshot(snapshot)`
/// without allocating a frame buffer. Useful for rate-reduction comparisons.
pub fn full_snapshot_encoded_len(snapshot: &Snapshot) -> usize {
    // Variant 1 (`ServerMessage::Snapshot`) followed by `Snapshot` fields.
    postcard_len(&(1u32, snapshot))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ServerMessage, WireEvent};
    use arena_sim::arena::{ActorInput, Arena, Axes, CastAction};
    use arena_sim::spells::SpellId;

    /// A timed move with fewer ticks left than the delta's step is simply
    /// expected gone; computing what it would hold must not underflow (a
    /// Gladiator bot's leap ending between two snapshots once did).
    /// An anchor, or its flare, with fewer ticks left than the step is
    /// expected gone (or closed) without underflowing; one that outlives
    /// the step is expected that much shorter.
    #[test]
    fn an_anchor_or_flare_ending_within_the_step_is_expected_gone() {
        use arena_sim::anchors::{Anchor, AnchorKind, Flare};
        let anchor = Anchor {
            kind: AnchorKind::named("test_tear").expect("the fixture anchor"),
            centre: arena_sim::arena::Position { x: 0, z: 0 },
            remaining_ticks: 1,
            flare: None,
        };
        let flaring = Anchor {
            remaining_ticks: 90,
            flare: Some(Flare {
                spell: SpellId::named("test_collapse"),
                remaining_ticks: 1,
            }),
            ..anchor
        };
        let lasting = Anchor {
            remaining_ticks: 90,
            ..anchor
        };
        let expected = expected_anchors(&WireAnchors(vec![anchor, flaring, lasting]), 2);
        assert_eq!(
            expected.0,
            [Anchor {
                remaining_ticks: 88,
                ..lasting
            }]
        );
    }

    #[test]
    fn a_move_ending_within_the_step_is_expected_gone() {
        let motion = WireMotion {
            kind: crate::WireDisplacement::Leap,
            spell: crate::WireSpell::named("vaulting_strike"),
            goal: crate::WireMotionGoal::Point([0, 0]),
            step_mm: 100,
            remaining_ticks: 1,
            untargetable: false,
        };
        assert_eq!(expected_motion(Some(motion), 2), None);
        assert_eq!(
            expected_motion(Some(motion), 0).map(|motion| motion.remaining_ticks),
            Some(1)
        );
    }

    #[test]
    fn lossless_delta_round_trips_full_combat_and_matches_zero_alloc_size() {
        let layout = arena_map::colosseum().layout;
        let mut arena = Arena::practice(layout, 3).unwrap();
        let connected = [true, true, true, true, false, true];
        // Actor 2's view (ADR 0109): its held Mend is sent, others concealed.
        let mut prev = Snapshot::capture(&arena, 0, Vec::new(), &connected).view(Some(2));
        let mut prev_every_2 = prev.clone();
        let mut total_full = 0usize;
        let mut total_delta = 0usize;
        let mut total_counts = FieldChangeCounts::default();
        let mut buffered_ticks = 0;

        for step in 1u32..=120 {
            let mut slots = [ActorInput::default(); crate::MAX_FIGHTERS];
            for (actor, slot) in slots.iter_mut().enumerate() {
                slot.movement = Some(Axes {
                    x: if actor % 2 == 0 { 600 } else { -600 },
                    z: if actor % 2 == 0 { -800 } else { 800 },
                });
                slot.facing = Some((step as u16).wrapping_mul(300).wrapping_add(actor as u16));
                if step == 10 && actor == 0 {
                    slot.jump = true;
                }
                if step == 20 && actor == 0 {
                    slot.movement = Some(Axes { x: 0, z: 0 });
                    slot.action = Some(CastAction::Cast {
                        spell: SpellId::named("rift_bolt"),
                        target: Some(1),
                    });
                }
                if (21..=66).contains(&step) && actor == 0 {
                    slot.movement = Some(Axes { x: 0, z: 0 });
                }
                if step == 35 && actor == 1 {
                    slot.action = Some(CastAction::Cast {
                        spell: SpellId::named("quell"),
                        target: Some(0),
                    });
                }
                if step == 80 && actor == 2 {
                    slot.action = ActorInput::pulse(3);
                }
                // Actor 2 stands to channel Mend on itself from step 70 and
                // presses Pulse 12 ticks before Mend lands: Pulse is held for
                // 12 snapshots, then fires on Mend's completion tick.
                if (69..=120).contains(&step) && actor == 2 {
                    slot.movement = Some(Axes { x: 0, z: 0 });
                }
                if step == 70 && actor == 2 {
                    slot.action = Some(CastAction::Cast {
                        spell: SpellId::named("mend"),
                        target: Some(2),
                    });
                }
                if step == 103 && actor == 2 {
                    slot.action = ActorInput::pulse(3);
                    slot.cast_buffer_ticks = 12;
                }
            }
            let tick = arena.tick();
            let raw_events = arena.advance(&slots);
            let events: Vec<TickEvent> = raw_events
                .iter()
                .filter_map(|e| WireEvent::for_recipient(e, 0))
                .map(|event| TickEvent { tick, event })
                .collect();
            let mut conn = connected;
            if step >= 50 {
                conn[4] = true;
            }
            let curr = Snapshot::capture(&arena, step, events, &conn).view(Some(2));
            buffered_ticks += usize::from(curr.fighters[2].buffered_cast.is_some());

            // Verify zero-alloc full size helper equals `ServerMessage::encode`.
            let full_frame = ServerMessage::Snapshot(curr.clone()).encode();
            assert_eq!(full_snapshot_encoded_len(&curr), full_frame.len());
            total_full += full_frame.len();

            // Verify 30 Hz delta round-trip and exact size match.
            let (delta, counts) = SnapshotDelta::from_pair(&prev, &curr).expect("valid delta");
            let encoded = delta.encode();
            let size = delta.encoded_size();
            assert_eq!(size.total_bytes, encoded.len());
            assert!(size.hash_bytes >= 1 && size.hash_bytes <= 10);
            let rebuilt = SnapshotDelta::apply(&prev, &encoded).expect("lossless decode");
            assert_eq!(rebuilt, curr);
            total_delta += encoded.len();
            total_counts.merge(counts);

            // Verify 15 Hz (2-tick stride) delta also round-trips losslessly.
            if step % 2 == 0 {
                let (delta2, _) =
                    SnapshotDelta::from_pair(&prev_every_2, &curr).expect("valid 2-tick delta");
                let encoded2 = delta2.encode();
                assert_eq!(delta2.encoded_size().total_bytes, encoded2.len());
                let rebuilt2 =
                    SnapshotDelta::apply(&prev_every_2, &encoded2).expect("lossless 15 Hz decode");
                assert_eq!(rebuilt2, curr);
                prev_every_2 = curr.clone();
            }

            prev = curr;
        }
        assert!(total_delta < total_full, "{total_delta} vs {total_full}");
        assert_eq!(buffered_ticks, 12, "the held Mend rode 12 snapshots");
        assert!(total_counts.fighter_ticks == 120 * 6);
        assert!(total_counts.connected_changed == 1);
    }

    #[test]
    fn timer_and_cast_decay_prediction_omits_steady_countdown_fields() {
        let layout = arena_map::colosseum().layout;
        let arena = Arena::practice(layout, 1).unwrap();
        let mut prev = Snapshot::capture(&arena, 1, Vec::new(), &[true, true]).view(Some(0));
        prev.tick = 10;
        prev.fighters[0].gcd_remaining = 20;
        // Two schools locked (ADR 0107), one running out this tick.
        let bolt = SpellId::named("rift_bolt").spell().school.unwrap();
        let mend = SpellId::named("mend").spell().school.unwrap();
        prev.fighters[0].lockouts.0.set(bolt, 50);
        prev.fighters[0].lockouts.0.set(mend, 1);
        prev.fighters[0].cooldowns.0[..4].copy_from_slice(&[30, 60, 180, 90]);
        prev.fighters[0].cooldowns.0[SpellId::named("bulwark").index()] = 300;
        prev.fighters[1].auras = WireAuras(
            arena_sim::auras::Auras::from_list(&[
                arena_sim::auras::Aura {
                    spell: SpellId::named("blight"),
                    effect: 0,
                    caster: 0,
                    remaining_ticks: 100,
                    amount: 0,
                },
                arena_sim::auras::Aura {
                    spell: SpellId::named("hobble"),
                    effect: 0,
                    caster: 0,
                    remaining_ticks: 0,
                    amount: 0,
                },
            ])
            .unwrap(),
        );
        prev.fighters[0].active_cast = Some(WireCast {
            spell: SpellId::named("rift_bolt").into(),
            target: Some(1),
            point: None,
            remaining_ticks: 40,
            total_ticks: 45,
        });

        let mut curr = prev.clone();
        curr.tick = 11;
        curr.ack = 2;
        curr.fighters[0].gcd_remaining = 19;
        curr.fighters[0].lockouts.0.set(bolt, 49);
        curr.fighters[0].lockouts.0.set(mend, 0);
        curr.fighters[0].cooldowns.0[..4].copy_from_slice(&[29, 59, 179, 89]);
        curr.fighters[0].cooldowns.0[SpellId::named("bulwark").index()] = 299;
        // The expired Hobble is gone and Blight ticked down: plain decay.
        curr.fighters[1].auras = WireAuras(
            arena_sim::auras::Auras::from_list(&[arena_sim::auras::Aura {
                spell: SpellId::named("blight"),
                effect: 0,
                caster: 0,
                remaining_ticks: 99,
                amount: 0,
            }])
            .unwrap(),
        );
        curr.fighters[0].active_cast = Some(WireCast {
            spell: SpellId::named("rift_bolt").into(),
            target: Some(1),
            point: None,
            remaining_ticks: 39,
            total_ticks: 45,
        });

        let (delta, counts) = SnapshotDelta::from_pair(&prev, &curr).unwrap();
        assert_eq!(
            delta.fighters[0].mask, 0,
            "steady decay should emit zero mask bits"
        );
        assert_eq!(counts.timers_raw_changed, 1);
        assert_eq!(counts.timers_unexpected_changed, 0);
        assert_eq!(counts.active_cast_raw_changed, 1);
        assert_eq!(counts.active_cast_unexpected_changed, 0);
        let bytes = delta.encode();
        assert_eq!(SnapshotDelta::apply(&prev, &bytes), Ok(curr.clone()));

        // A new lock (an interrupt) sends the whole list, and round-trips.
        let mut locked = prev.clone();
        locked.tick = 11;
        locked.fighters[0] = curr.fighters[0].clone();
        locked.fighters[1] = curr.fighters[1].clone();
        locked.fighters[0].lockouts.0.set(mend, 90);
        let (lock_delta, _) = SnapshotDelta::from_pair(&prev, &locked).unwrap();
        assert_eq!(lock_delta.fighters[0].mask, MASK_LOCKOUT);
        assert_eq!(lock_delta.fighters[0].lockouts, locked.fighters[0].lockouts);
        assert_eq!(
            SnapshotDelta::apply(&prev, &lock_delta.encode()),
            Ok(locked)
        );

        // Several auras expiring across a multi-tick gap need no bits either.
        let gap = |held: &[(usize, u32)]| {
            WireAuras(
                arena_sim::auras::Auras::from_list(
                    &held
                        .iter()
                        .map(|&(caster, remaining_ticks)| arena_sim::auras::Aura {
                            spell: SpellId::named("blight"),
                            effect: 0,
                            caster,
                            remaining_ticks,
                            amount: 0,
                        })
                        .collect::<Vec<_>>(),
                )
                .unwrap(),
            )
        };
        assert_eq!(
            expected_auras(gap(&[(0, 0), (1, 2), (2, 3), (3, 9)]), 3),
            gap(&[(2, 0), (3, 6)])
        );
        assert_eq!(expected_auras(gap(&[(0, 0), (1, 1)]), 1), gap(&[(1, 0)]));

        // A new or refreshed aura is sent whole, and round-trips.
        let mut refreshed = curr.clone();
        refreshed.tick += 1;
        refreshed.fighters[0].gcd_remaining -= 1;
        refreshed.fighters[0].lockouts.0.decay();
        for cd in &mut refreshed.fighters[0].cooldowns.0 {
            *cd = cd.saturating_sub(1);
        }
        refreshed.fighters[0]
            .active_cast
            .as_mut()
            .unwrap()
            .remaining_ticks -= 1;
        refreshed.fighters[1].auras = WireAuras(
            arena_sim::auras::Auras::from_list(&[arena_sim::auras::Aura {
                spell: SpellId::named("blight"),
                effect: 0,
                caster: 0,
                remaining_ticks: 179,
                amount: 0,
            }])
            .unwrap(),
        );
        let (aura_delta, _) = SnapshotDelta::from_pair(&curr, &refreshed).unwrap();
        assert_eq!(aura_delta.fighters[0].mask, 0);
        assert_eq!(aura_delta.fighters[1].mask, MASK_AURAS);
        assert_eq!(
            SnapshotDelta::apply(&curr, &aura_delta.encode()),
            Ok(refreshed)
        );

        // Natural cast completion (`remaining_ticks == 1` decaying to `None`) also needs zero mask bits.
        let mut completing_prev = prev.clone();
        completing_prev.fighters[0].active_cast = Some(WireCast {
            spell: SpellId::named("rift_bolt").into(),
            target: Some(1),
            point: None,
            remaining_ticks: 1,
            total_ticks: 45,
        });
        let mut completed_curr = completing_prev.clone();
        completed_curr.tick += 1;
        completed_curr.fighters[0].gcd_remaining = completing_prev.fighters[0].gcd_remaining - 1;
        completed_curr.fighters[0].lockouts.0.decay();
        for cd in &mut completed_curr.fighters[0].cooldowns.0 {
            *cd = cd.saturating_sub(1);
        }
        completed_curr.fighters[1].auras = expected_auras(completing_prev.fighters[1].auras, 1);
        completed_curr.fighters[0].active_cast = None;
        let (done_delta, done_counts) =
            SnapshotDelta::from_pair(&completing_prev, &completed_curr).unwrap();
        assert_eq!(done_delta.fighters[0].mask, 0);
        assert_eq!(done_counts.active_cast_raw_changed, 1);
        assert_eq!(done_counts.active_cast_unexpected_changed, 0);
        assert_eq!(
            SnapshotDelta::apply(&completing_prev, &done_delta.encode()),
            Ok(completed_curr)
        );
    }

    #[test]
    fn delta_rejects_rewinds_mismatched_rosters_and_corrupted_frames() {
        let layout = arena_map::colosseum().layout;
        let a1 = Arena::practice(layout.clone(), 1).unwrap();
        let a2 = Arena::practice(layout, 2).unwrap();
        let mut s1 = Snapshot::capture(&a1, 1, Vec::new(), &[true, true]).view(Some(0));
        s1.tick = 5;
        let mut rewind = s1.clone();
        rewind.tick = 4;
        assert!(SnapshotDelta::from_pair(&s1, &rewind).is_none());

        let s2 = Snapshot::capture(&a2, 1, Vec::new(), &[true; 4]).view(Some(0));
        assert!(SnapshotDelta::from_pair(&s1, &s2).is_none());

        // Oversized or empty rosters are refused by `from_pair` (a match's
        // summons may make its roster odd, ADR 0110).
        let mut oversized = s1.clone();
        oversized.fighters = vec![FighterState::default(); MAX_MATCH_FIGHTERS + 1];
        assert!(SnapshotDelta::from_pair(&oversized, &oversized).is_none());
        let mut empty = s1.clone();
        empty.fighters = Vec::new();
        assert!(SnapshotDelta::from_pair(&empty, &empty).is_none());

        // Snapshots whose fighters hold different cooldown counts (data
        // with another spell list) are not diffed: the sender falls back to
        // a full snapshot, which still encodes.
        let mut fewer = s1.clone();
        fewer.tick = 6;
        fewer.fighters[1].cooldowns.0.pop();
        assert!(SnapshotDelta::from_pair(&s1, &fewer).is_none());
        let mut more = s1.clone();
        more.tick = 6;
        more.fighters[0].cooldowns.0.push(0);
        assert!(SnapshotDelta::from_pair(&s1, &more).is_none());
        assert!(full_snapshot_encoded_len(&fewer) > 0);
        assert!(SnapshotDelta::from_pair(&s1, &s1).is_some());

        assert_eq!(SnapshotDelta::apply(&s1, &[]), Err(DecodeError::Empty));
        assert_eq!(
            SnapshotDelta::apply(&s1, &vec![0u8; MAX_SERVER_FRAME + 1]),
            Err(DecodeError::Oversized)
        );
        // Wrong leading variant (!= 1).
        let (good, _) = SnapshotDelta::from_pair(&s1, &s1).unwrap();
        let mut bad_variant = good.encode();
        bad_variant[0] = 2;
        assert_eq!(
            SnapshotDelta::apply(&s1, &bad_variant),
            Err(DecodeError::Malformed)
        );
        // Mismatched fighter count against `prev`.
        let (good2, _) = SnapshotDelta::from_pair(&s2, &s2).unwrap();
        assert_eq!(
            SnapshotDelta::apply(&s1, &good2.encode()),
            Err(DecodeError::OverLimit)
        );
        // `prev.tick + tick_delta` u64 overflow.
        let mut overflow_delta = good.clone();
        overflow_delta.tick_delta = u64::MAX;
        assert_eq!(
            SnapshotDelta::apply(&s1, &overflow_delta.encode()),
            Err(DecodeError::OverLimit)
        );
        // Out-of-range `dfacing` (`32_768` and `-32_769`).
        for bad_dfacing in [32_768, -32_769] {
            let mut d = good.clone();
            d.fighters[0].mask = MASK_DFACING;
            d.fighters[0].dfacing = bad_dfacing;
            assert_eq!(
                SnapshotDelta::apply(&s1, &d.encode()),
                Err(DecodeError::Malformed)
            );
        }
        // A class change travels under its bit (a PlagueDoctor holds the
        // same resources as the default class, so the state stays valid).
        let mut reclassed = s1.clone();
        reclassed.tick += 1;
        reclassed.fighters[0].class = crate::WireClass(arena_sim::classes::Class::PlagueDoctor);
        let (change, _) = SnapshotDelta::from_pair(&s1, &reclassed).unwrap();
        assert_eq!(change.fighters[0].mask, MASK_CLASS);
        assert_eq!(change.fighters[1].mask, 0);
        assert_eq!(SnapshotDelta::apply(&s1, &change.encode()), Ok(reclassed));
        // Every mask bit is in use since the class bit (protocol 18): a
        // class byte past the last class is malformed, and a class the
        // data cannot seat (or whose resources differ: the Gladiator's Rage,
        // now that every roster class is playable) fails validation.
        let mut bad = good.clone();
        bad.fighters[0].mask = MASK_CLASS;
        bad.fighters[0].class = crate::WireClass(arena_sim::classes::Class::Gladiator);
        let mut frame = bad.encode();
        assert_eq!(
            SnapshotDelta::apply(&s1, &frame),
            Err(DecodeError::OverLimit)
        );
        // The class byte follows fighter 0's mask.
        let mask = postcard::to_allocvec(&MASK_CLASS).unwrap();
        let at = frame
            .windows(mask.len())
            .position(|window| window == mask)
            .expect("fighter 0's mask")
            + mask.len();
        assert_eq!(frame[at], arena_sim::classes::Class::Gladiator.index());
        frame[at] = u8::try_from(arena_sim::classes::Class::ALL.len()).unwrap();
        assert_eq!(
            SnapshotDelta::apply(&s1, &frame),
            Err(DecodeError::Malformed)
        );
        // Cooldown lists (ADR 0093): an index past the data's spells, and
        // an empty list under the cooldown bit.
        let mut bad_cd = good.clone();
        bad_cd.fighters[0].mask = MASK_COOLDOWNS;
        bad_cd.fighters[0].cooldown_changes = vec![(SpellId::count(), 5)];
        assert_eq!(
            SnapshotDelta::apply(&s1, &bad_cd.encode()),
            Err(DecodeError::Malformed)
        );
        bad_cd.fighters[0].cooldown_changes = Vec::new();
        assert_eq!(
            SnapshotDelta::apply(&s1, &bad_cd.encode()),
            Err(DecodeError::Malformed)
        );
        // The last spell may change, and so may every one at once.
        let mut last = good.clone();
        last.fighters[0].mask = MASK_COOLDOWNS;
        last.fighters[0].cooldown_changes = vec![(SpellId::count() - 1, 5)];
        let applied = SnapshotDelta::apply(&s1, &last.encode()).unwrap();
        assert_eq!(applied.fighters[0].cooldowns.0[SpellId::count() - 1], 5);
        last.fighters[0].cooldown_changes = (0..SpellId::count()).map(|i| (i, 7)).collect();
        let applied = SnapshotDelta::apply(&s1, &last.encode()).unwrap();
        assert!(applied.fighters[0].cooldowns.0.iter().all(|&cd| cd == 7));
        // Invalid `result_changed` (`Won { team: 2 }`).
        let mut bad_result = good.clone();
        bad_result.result_changed = Some(Some(WireResult::Won { team: 2 }));
        assert_eq!(
            SnapshotDelta::apply(&s1, &bad_result.encode()),
            Err(DecodeError::OverLimit)
        );
        // Events over `MAX_EVENTS`.
        let mut too_many_events = good.clone();
        too_many_events.events = vec![
            TickEvent {
                tick: 5,
                event: WireEvent::Jumped { actor: 0 },
            };
            MAX_EVENTS + 1
        ];
        assert_eq!(
            SnapshotDelta::apply(&s1, &too_many_events.encode()),
            Err(DecodeError::OverLimit)
        );
        // Adversarial truncated varint events length prefix (promises huge Vec).
        let mut huge_events = good.encode();
        huge_events.pop(); // remove empty events length byte 0x00
        huge_events.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
        assert_eq!(
            SnapshotDelta::apply(&s1, &huge_events),
            Err(DecodeError::Malformed)
        );
        // Trailing bytes rejected.
        let mut trailing = good.encode();
        trailing.push(0);
        assert_eq!(
            SnapshotDelta::apply(&s1, &trailing),
            Err(DecodeError::Malformed)
        );
        // Invalid health (> max_health(arena_sim::classes::Class::DEFAULT)) rejected by `valid_snapshot`.
        let mut invalid_hp = good;
        invalid_hp.fighters[0].mask = MASK_HEALTH;
        invalid_hp.fighters[0].health =
            arena_sim::arena::max_health(arena_sim::classes::Class::DEFAULT) + 1;
        assert_eq!(
            SnapshotDelta::apply(&s1, &invalid_hp.encode()),
            Err(DecodeError::OverLimit)
        );
    }

    #[test]
    fn delta_round_trips_finished_snapshot_with_scoreboard() {
        let layout = arena_map::colosseum().layout;
        let arena = Arena::practice(layout, 1).unwrap();
        let prev = Snapshot::capture(&arena, 1, Vec::new(), &[true, true]).view(Some(0));
        let mut finished = prev.clone();
        finished.tick = 42;
        finished.ack = 40;
        finished.result = Some(WireResult::Won { team: 0 });
        finished.fighters[1].health = 0;
        finished.scoreboard = Some(vec![
            FighterScore {
                damage_done: 100,
                damage_taken: 25,
                healing_done: 30,
                healing_received: 30,
                killing_blows: 1,
            },
            FighterScore {
                damage_done: 25,
                damage_taken: 100,
                healing_done: 0,
                healing_received: 0,
                killing_blows: 0,
            },
        ]);

        let (delta, _) = SnapshotDelta::from_pair(&prev, &finished).unwrap();
        let bytes = delta.encode();
        assert_eq!(delta.encoded_size().total_bytes, bytes.len());
        assert_eq!(SnapshotDelta::apply(&prev, &bytes), Ok(finished));
    }

    /// A change to a later resource alone (Toxicity, slot 1) travels and
    /// lands in its own slot, the others untouched (ADR 0094).
    #[test]
    fn a_change_to_the_second_resource_alone_round_trips() {
        let layout = arena_map::colosseum().layout;
        let arena = Arena::practice(layout, 1).unwrap();
        let prev = Snapshot::capture(&arena, 1, Vec::new(), &[true, true]).view(Some(0));
        assert!(
            prev.fighters[1].resources.0.len() >= 2,
            "the class has two resources"
        );
        let mut next = prev.clone();
        next.tick += 1;
        next.fighters[1].resources.0.as_mut_slice()[1] += 7;
        let (delta, counts) = SnapshotDelta::from_pair(&prev, &next).unwrap();
        assert_eq!(counts.resource_changed, 1);
        assert_eq!(counts.health_changed, 0);
        let bytes = delta.encode();
        assert_eq!(delta.encoded_size().total_bytes, bytes.len());
        let applied = SnapshotDelta::apply(&prev, &bytes).unwrap();
        assert_eq!(applied, next);
        assert_eq!(
            applied.fighters[1].resources.0.as_slice()[0],
            prev.fighters[1].resources.0.as_slice()[0]
        );
    }

    /// Health past 16 bits (70,000) is written whole in a snapshot and a
    /// delta: the full snapshot round-trips through postcard, and the delta
    /// is read to the end and then refused only because the embedded data's
    /// pool (30,000) is smaller, never misread as a truncated `u16`. A pool
    /// of 70,000 itself is covered by the rules' `from_sources` tests, since
    /// the wire checks against the embedded data.
    #[test]
    fn health_past_sixteen_bits_travels_whole() {
        let layout = arena_map::colosseum().layout;
        let arena = Arena::practice(layout, 1).unwrap();
        let prev = Snapshot::capture(&arena, 1, Vec::new(), &[true, true]).view(Some(0));
        let mut big = prev.clone();
        big.tick += 1;
        big.fighters[1].health = 70_000;
        let bytes = postcard::to_allocvec(&big).unwrap();
        let back: Snapshot = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(back.fighters[1].health, 70_000);

        let (delta, counts) = SnapshotDelta::from_pair(&prev, &big).unwrap();
        assert_eq!(counts.health_changed, 1);
        let frame = delta.encode();
        assert_eq!(delta.encoded_size().total_bytes, frame.len());
        // 70,000 as a varint is three bytes; a `u16` could not hold it.
        assert!(frame.windows(3).any(|w| w == [0xF0, 0xA2, 0x04]));
        assert_eq!(
            SnapshotDelta::apply(&prev, &frame),
            Err(DecodeError::OverLimit)
        );

        // The largest health the data allows round-trips through a delta.
        let mut full = prev.clone();
        full.tick += 1;
        full.fighters[0].health = arena_sim::arena::max_health(arena_sim::classes::Class::DEFAULT);
        full.fighters[1].health =
            arena_sim::arena::max_health(arena_sim::classes::Class::DEFAULT) - 1;
        let (delta, _) = SnapshotDelta::from_pair(&prev, &full).unwrap();
        assert_eq!(SnapshotDelta::apply(&prev, &delta.encode()), Ok(full));
    }

    /// The swing timer travels in a delta only when a swing restarted it
    /// (ADR 0099): counting down costs nothing, and a timer the fighter's
    /// class cannot hold is refused.
    #[test]
    fn the_swing_timer_travels_only_when_a_swing_restarts_it() {
        use arena_sim::classes::Class;
        let layout = arena_map::colosseum().layout;
        let arena = Arena::seated(layout, &[Class::TestMelee, Class::Test]).unwrap();
        let swing = arena_sim::spells::class_kit(Class::TestMelee)
            .auto_attack
            .unwrap()
            .swing_ticks;
        let mut prev = Snapshot::capture(&arena, 1, Vec::new(), &[true, true]).view(Some(0));
        prev.fighters[0].swing_remaining = 10;
        let mut decayed = prev.clone();
        decayed.tick += 4;
        decayed.fighters[0].swing_remaining = 6;
        let (delta, _) = SnapshotDelta::from_pair(&prev, &decayed).unwrap();
        assert!(delta.fighters.iter().all(|f| f.mask & MASK_SWING == 0));
        assert_eq!(SnapshotDelta::apply(&prev, &delta.encode()), Ok(decayed));

        let mut restarted = prev.clone();
        restarted.tick += 4;
        restarted.fighters[0].swing_remaining = swing;
        let (delta, _) = SnapshotDelta::from_pair(&prev, &restarted).unwrap();
        assert_eq!(delta.fighters[0].mask & MASK_SWING, MASK_SWING);
        let frame = delta.encode();
        assert_eq!(delta.encoded_size().total_bytes, frame.len());
        assert_eq!(SnapshotDelta::apply(&prev, &frame), Ok(restarted.clone()));

        for (fighter, timer) in [(0, swing + 1), (1, 1)] {
            let mut bad = restarted.clone();
            bad.fighters[fighter].swing_remaining = timer;
            let (delta, _) = SnapshotDelta::from_pair(&prev, &bad).unwrap();
            assert!(SnapshotDelta::apply(&prev, &delta.encode()).is_err());
        }

        // The engagement travels when it changes; one on a friend or on a
        // fighter without a weapon is refused.
        let mut engaged = restarted.clone();
        engaged.fighters[0].engaged = Some(crate::WireEngaged {
            actor: 1,
            chosen: true,
        });
        let (delta, _) = SnapshotDelta::from_pair(&restarted, &engaged).unwrap();
        assert_eq!(delta.fighters[0].mask & MASK_ENGAGED, MASK_ENGAGED);
        assert_eq!(delta.fighters[1].mask & MASK_ENGAGED, 0);
        let frame = delta.encode();
        assert_eq!(delta.encoded_size().total_bytes, frame.len());
        assert_eq!(
            SnapshotDelta::apply(&restarted, &frame),
            Ok(engaged.clone())
        );
        for (fighter, actor) in [(0, 0), (1, 0)] {
            let mut bad = engaged.clone();
            bad.fighters[fighter].engaged = Some(crate::WireEngaged {
                actor,
                chosen: false,
            });
            let (delta, _) = SnapshotDelta::from_pair(&restarted, &bad).unwrap();
            assert!(SnapshotDelta::apply(&restarted, &delta.encode()).is_err());
        }
    }

    /// Diminishing returns travel in a delta only when they differ from
    /// plain decay (ADR 0098): a window counting down costs nothing, a new
    /// application or a reset before its time sets `MASK_DR`, and a mask
    /// bit past `MASK_DR` is refused.
    #[test]
    fn diminishing_returns_travel_only_when_they_differ_from_decay() {
        use arena_sim::diminishing::{DrEntry, DrKind};
        let layout = arena_map::colosseum().layout;
        let arena = Arena::practice(layout, 1).unwrap();
        let mut prev = Snapshot::capture(&arena, 1, Vec::new(), &[true, true]).view(Some(0));
        prev.fighters[1].diminishing.0.set(
            DrKind::Stun,
            DrEntry {
                applications: 1,
                ticks_left: 10,
            },
        );
        // Plain decay: four ticks later the window reads 6; then it resets.
        let mut decayed = prev.clone();
        decayed.tick += 4;
        decayed.fighters[1].diminishing = expected_diminishing(prev.fighters[1].diminishing, 4);
        assert_eq!(
            decayed.fighters[1]
                .diminishing
                .0
                .entry(DrKind::Stun)
                .ticks_left,
            6
        );
        let (delta, _) = SnapshotDelta::from_pair(&prev, &decayed).unwrap();
        assert!(delta.fighters.iter().all(|f| f.mask & MASK_DR == 0));
        assert_eq!(SnapshotDelta::apply(&prev, &delta.encode()), Ok(decayed));
        let mut reset = prev.clone();
        reset.tick += 10;
        reset.fighters[1].diminishing = expected_diminishing(prev.fighters[1].diminishing, 10);
        assert!(reset.fighters[1].diminishing.0.is_empty());

        // A second application (and a new kind) travels whole.
        let mut again = prev.clone();
        again.tick += 1;
        again.fighters[1].diminishing.0.set(
            DrKind::Stun,
            DrEntry {
                applications: 2,
                ticks_left: 600,
            },
        );
        again.fighters[1].diminishing.0.set(
            DrKind::Displacement,
            DrEntry {
                applications: 1,
                ticks_left: 600,
            },
        );
        let (delta, _) = SnapshotDelta::from_pair(&prev, &again).unwrap();
        assert_eq!(delta.fighters[1].mask & MASK_DR, MASK_DR);
        let frame = delta.encode();
        assert_eq!(delta.encoded_size().total_bytes, frame.len());
        assert_eq!(SnapshotDelta::apply(&prev, &frame), Ok(again.clone()));

        // A state the rules could not hold is refused (three landed stuns
        // with two landing steps).
        let mut impossible = again.clone();
        impossible.fighters[1].diminishing.0.set(
            DrKind::Stun,
            DrEntry {
                applications: 3,
                ticks_left: 600,
            },
        );
        let (delta, _) = SnapshotDelta::from_pair(&prev, &impossible).unwrap();
        assert!(SnapshotDelta::apply(&prev, &delta.encode()).is_err());

        // A mask bit no field names.
        let (mut delta, _) = SnapshotDelta::from_pair(&prev, &again).unwrap();
        delta.fighters[0].mask |= MASK_WALL << 1;
        assert_eq!(
            SnapshotDelta::apply(&prev, &delta.encode()),
            Err(DecodeError::Malformed)
        );
    }
}

#[cfg(test)]
mod tempo_tests {
    use super::*;
    use arena_sim::resources::{Beat, Tempo};

    /// The resource timing (ADR 0108) travels only when it did not simply
    /// count down, and round-trips when it does.
    #[test]
    fn tempo_travels_only_when_it_differs_from_countdown() {
        let arena = arena_sim::arena::Arena::seated(
            arena_map::colosseum().layout,
            &[arena_sim::classes::Class::TestMelee; 2],
        )
        .unwrap();
        let prev =
            Snapshot::capture(&arena, 1, Vec::new(), &[true; crate::MAX_FIGHTERS]).view(Some(0));
        let school = arena_sim::spells::SpellId::named("test_cone")
            .spell()
            .school
            .unwrap();
        let mut curr = prev.clone();
        curr.tick += 3;
        for fighter in &mut curr.fighters {
            fighter.tempo = WireTempo(fighter.tempo.0.after(3));
        }
        let (delta, _) = SnapshotDelta::from_pair(&prev, &curr).unwrap();
        assert!(delta.fighters.iter().all(|f| f.mask & MASK_TEMPO == 0));
        // A hold restarted and a beat began.
        curr.fighters[1].tempo = WireTempo(Tempo {
            beat: Some(Beat {
                school,
                ticks_left: 20,
            }),
            ..prev.fighters[1].tempo.0
        });
        let (delta, _) = SnapshotDelta::from_pair(&prev, &curr).unwrap();
        assert_eq!(delta.fighters[1].mask & MASK_TEMPO, MASK_TEMPO);
        let frame = delta.encode();
        assert_eq!(delta.encoded_size().total_bytes, frame.len());
        let applied = SnapshotDelta::apply(&prev, &frame).unwrap();
        assert_eq!(applied.fighters, curr.fighters);
    }
}
