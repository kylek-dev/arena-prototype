//! Networked play against `arena-world` (ADR 0044, Phase 5).
//!
//! The browser's TypeScript runtime owns the WebSocket and greets the server
//! itself on every new socket, so a background tab (whose engine is paused
//! by the browser) keeps its seat. This module owns the rest of the
//! protocol. Each frame it receives the socket's generation (bumped
//! whenever a new socket opens) and any binary frames, and it returns
//! inputs and pings to send. Time is passed in, so the session is testable
//! without a browser.
//!
//! The rest of the client assumes the local player is actor 0. In a match,
//! friends are on even and enemies on odd indices: a session renumbers the
//! server's actors so local 0 is this seat, local `2k` the `k`th friendly
//! seat and local `2k + 1` the `k`th enemy seat. In a hub world (ADR 0057)
//! local 0 is this player's slot and the others follow in slot order
//! (stable, since slots only ever grow), with teams, vacancy and who holds
//! each slot from the snapshot's roster and the `Member` relay. Targets and
//! events are translated at this boundary only.
//!
//! The client never decides outcomes. It renders other fighters' authoritative
//! state a few ticks behind the newest snapshot, interpolating between
//! snapshots, and only sends intent. Its own fighter is predicted
//! (`arena_protocol::prediction`): each input moves it at once, and each
//! snapshot reconciles the guess with the server's state, easing any
//! correction out over a few frames instead of snapping.

pub(crate) mod receive;

use std::collections::{HashMap, VecDeque};

use arena_protocol::prediction::{InterpDelay, Pacer, Predictor, TickRate};
use arena_protocol::{
    ClientMessage, Cosmetics, ErrorCode, FighterScore, FighterState, Handle, InputFrame, Member,
    ServerMessage, Snapshot, Tags, TickEvent, WireAction, WireAnchorChange, WireAppearance,
    WireDespawn, WireDisplacement, WireEvent, WireSpell,
};
use arena_sim::arena::{
    ActorInput, Axes, CastAction, Combatant, InterruptReason, Interrupter, MAX_ROUND_TICKS,
    Occupant, Position, Rejection, RoundResult, Slot, Source,
};
use arena_sim::map::Layout;
use arena_sim::spells::SpellId;
use bevy::math::Vec3;

/// Snapshots kept for interpolation (a little over two seconds).
const BUFFER: usize = 72;
/// Beyond this many ticks of error the view clock snaps instead of easing.
const SNAP: f64 = 15.0;
/// Seconds over which a prediction correction fades (time constant).
const CORRECTION_FADE: f64 = 0.08;
/// Corrections larger than this (metres) snap instead of easing.
const CORRECTION_SNAP: f32 = 2.0;
/// Inputs sent in one rendered frame at most. After a stall (a tab back
/// from the background) the fixed clock catches up with a burst; the rest
/// of the burst is neither sent nor predicted, so both sides agree.
const MAX_INPUTS_PER_FRAME: u32 = 2;

/// What the browser runtime hands over each frame while a match is set up.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Feed {
    /// Bumped by the runtime for every newly opened socket; 0 before the
    /// first one opens. A closed socket keeps its generation until its last
    /// frames (often the server's final `Error`) have been read.
    pub generation: u32,
    pub frames: Vec<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Connecting,
    /// Joined; the match waits for every seat.
    Waiting,
    Playing,
    /// The round has a result; the server closes the match shortly.
    Finished,
    /// The server refused or ended the connection with this error.
    Closed(ErrorCode),
}

/// A finished round's result from this player's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost,
    /// Both teams were eliminated on the same tick.
    Draw,
    /// The round clock expired while both teams still stood.
    TimeLimitDraw,
}

/// Something to show when the view reaches its tick, in local indices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// `actor`'s `spell` opened an anchor (ADR 0117): all that tells of an
    /// instant cast that does nothing else (Score the Air). Never told of
    /// a hidden owner.
    Opened {
        actor: usize,
        spell: SpellId,
    },
    CastStarted {
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
        duration_ticks: u32,
    },
    CastCompleted {
        actor: usize,
        spell: SpellId,
        target: Option<usize>,
    },
    CastInterrupted {
        actor: usize,
        spell: SpellId,
        reason: InterruptReason,
        by: Option<Interrupter>,
    },
    Hit {
        actor: usize,
        target: usize,
        damage: u32,
        source: Source,
        /// It struck critically (ADR 0168).
        critical: bool,
    },
    Healed {
        actor: usize,
        target: usize,
        amount: u32,
        source: Source,
        /// It struck critically (ADR 0168).
        critical: bool,
    },
    /// A shield took `amount` of a blow (ADR 0103); its hit follows.
    Absorbed {
        actor: usize,
        target: usize,
        amount: u32,
        source: Source,
    },
    Jumped {
        actor: usize,
    },
    /// `actor`'s `spell` laid an aura or a control on `target` (or
    /// refreshed one), for its visual (ADR 0122); a stealth aura shows as
    /// [`Shown::Veiled`] instead. A purge that took one shows so too.
    Applied {
        actor: usize,
        target: usize,
        spell: SpellId,
        /// The aura's effect number among `spell`'s leaves; `None` for a
        /// control (its aura's own event carries it) and for a purge.
        effect: Option<u8>,
        /// Started over (`AuraRefreshed`) rather than laid.
        refreshed: bool,
    },
    /// `actor`'s `spell` took `aura_caster`'s `aura` off `target`: a purge
    /// or a cleanse that moves harm onto its caster draws it
    /// ([`crate::spell_vfx::on_dispelled`]); `aura_caster` is `None` when
    /// the view does not hold that unit.
    Dispelled {
        actor: usize,
        target: usize,
        spell: SpellId,
        aura_caster: Option<usize>,
        aura: SpellId,
    },
    /// `actor`'s strain of `spell` jumped from `from` to `to` (ADR 0116),
    /// for its thread (ADR 0127: Catching Fever).
    Spread {
        actor: usize,
        from: usize,
        to: usize,
        spell: SpellId,
    },
    /// A link moved health from `from` to `to` (ADR 0113): its pulse along
    /// the link ability's trail (ADR 0127: Kinbond, Exchanged Hearts).
    Transferred {
        from: usize,
        to: usize,
        link: Option<SpellId>,
    },
    /// `actor`'s `spell` moved `target` from `from` to `to` (ADR 0106): a
    /// `teleport` (or swap) draws its streak (ADR 0122); a timed move's
    /// trail comes from the state; the mover's instant cast flashes
    /// (ADR 0127). `actor` is `None` when it is not on this player's roster.
    Displaced {
        actor: Option<usize>,
        target: usize,
        spell: SpellId,
        teleport: bool,
        from: Position,
        to: Position,
    },
    /// A stealth aura landed on `target` (ADR 0112): its enemies drop
    /// their selection of it, near or far.
    Veiled {
        target: usize,
    },
    Finished {
        outcome: Outcome,
    },
    /// A blow or harmful effect did nothing to an immune target, or a
    /// parry stance took a weapon blow (ADR 0104).
    Avoided {
        actor: usize,
        target: usize,
        source: Source,
        parried: bool,
    },
    /// The summon `unit` rose (ADR 0110), for its rising look (ADR 0127).
    Summoned {
        unit: usize,
    },
    /// The summon `actor` is gone without being killed (ADR 0110): one
    /// its owner's cast ate flies to it (ADR 0127).
    Despawned {
        actor: usize,
        why: arena_sim::arena::Despawn,
    },
}

#[derive(Clone, Debug, PartialEq)]
struct Received {
    tick: u64,
    /// Local order.
    fighters: Vec<Combatant>,
    connected: Vec<bool>,
    /// Local order: stealthed enemies sent hidden (ADR 0112), nowhere.
    hidden: Vec<bool>,
    result: Option<RoundResult>,
    /// Local order; `Some` only on a finished match's final snapshot.
    scoreboard: Option<Vec<FighterScore>>,
    /// A hub world's slots in local order, and its next fighter id.
    world: Option<(Vec<Slot>, u32)>,
    /// Local indices of the fighters a teleport or swap moved since the
    /// snapshot before (their `Displaced` events, ADR 0106), as bits: drawn
    /// where they landed, never glided across the floor.
    teleported: u64,
}

/// Measured connection quality, for the debug overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    /// Smoothed ping round trip.
    pub rtt_ms: Option<f64>,
    /// Smoothed time from sending an input to a snapshot acknowledging it.
    pub input_ms: Option<f64>,
    /// How far the view trails the newest snapshot.
    pub delay_ms: f64,
    pub snapshots: u64,
    /// Frames on which the view caught up with the newest snapshot and had
    /// to hold still (late or missing snapshots).
    pub underruns: u64,
    /// Snapshots whose state did not hash to the server's value.
    pub hash_mismatches: u64,
    /// Inputs applied to the prediction but not yet acknowledged.
    pub predicted_ticks: usize,
    /// Reconciliations that moved the predicted fighter.
    pub corrections: u64,
    /// Size of the latest correction, in millimetres.
    pub last_correction_mm: Option<u64>,
    /// This player's inputs waiting on the server, averaged.
    pub queued: Option<f64>,
    /// The lowest that queue was over the last second (pacing steers this).
    pub queued_min: Option<u8>,
    /// Catch-up inputs not sent after a stall.
    pub skipped_inputs: u64,
    /// Hub world deltas that did not apply (their base never arrived).
    pub skipped_deltas: u64,
    /// Fixed steps and inputs sent in the last second, on the browser's clock.
    pub steps_per_second: usize,
    pub sent_per_second: usize,
}

/// The locally predicted fighter, for drawing between fixed ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    /// Predicted world positions before and after the latest input.
    pub previous: Vec3,
    pub current: Vec3,
    /// Remaining visual correction, added to the drawn position; it fades.
    pub offset: Vec3,
}
impl Own {
    /// Where to draw the fighter, `fraction` of the way through a tick.
    pub fn at(&self, fraction: f32) -> Vec3 {
        self.previous.lerp(self.current, fraction) + self.offset
    }
}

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

#[derive(Debug, Default)]
pub struct Session {
    greeted: Option<u32>,
    /// The tick of this connection's first snapshot ([`Self::settling`]).
    first_tick: Option<u64>,
    pub phase: Phase,
    seat: Option<usize>,
    spectator: bool,
    /// `order[local] = server actor`.
    order: Vec<usize>,
    map: Option<u64>,
    round_ticks: Option<u64>,
    /// The match's preparation phase (ADR 0119), from `Welcome`.
    preparation_ticks: u64,
    /// When a counting-down match starts, on the `receive` clock (ADR 0061).
    countdown_ends: Option<f64>,
    /// Whether this connection was told that this client has the map.
    told_loaded: bool,
    /// Who has loaded the map, in the server's order, and when the match
    /// stops waiting for the rest, while it waits (ADR 0201).
    loading: Option<(Vec<bool>, f64)>,
    snapshots: VecDeque<Received>,
    newest_at: f64,
    view_tick: Option<f64>,
    events: VecDeque<(u64, Shown)>,
    /// The combat log's events (ADR 0123), local order, by tick.
    logged: VecDeque<(u64, crate::combat_log::Logged)>,
    /// The last snapshot's tick and each fighter's health in it, local
    /// order: the next tick's health as it began, for a death's killing
    /// blow.
    log_health: Option<(u64, Vec<u32>)>,
    seq: u32,
    unacked: VecDeque<(u32, f64)>,
    nonce: u32,
    /// Pings in flight: nonce, when sent, and whether a stalled frame came
    /// since (its round trip would count the stall, not the network).
    pings: VecDeque<(u32, f64, bool)>,
    last_ping: Option<f64>,
    /// When `receive` last ran: a long gap is a stalled page.
    last_frame: Option<f64>,
    predictor: Predictor,
    pacer: Pacer,
    /// The server's tick rate on this client's clock.
    tick_rate: TickRate,
    /// Adaptive remote-fighter interpolation delay (ticks).
    interp_delay: InterpDelay,
    /// Monotonic server tick of remote fighters last rendered in [`Self::view`].
    last_view_tick: u64,
    /// The player's cast buffer in ticks, sent with each cast (ADR 0058).
    cast_buffer: u8,
    /// A buff the player cancels (ADR 0146), sent with the next input.
    cancel_aura: Option<SpellId>,
    /// The frame (its `now`) of the latest input, and inputs sent in it.
    frame_inputs: (f64, u32),
    /// When recent fixed steps ran and inputs were sent (the last second).
    steps: VecDeque<f64>,
    sends: VecDeque<f64>,
    own: Option<Own>,
    /// The newest snapshot's state in server order, to reconcile with.
    newest_state: Option<(u64, Vec<Combatant>, Option<RoundResult>, u32)>,
    /// The newest snapshot's roster length (players and summons, ADR
    /// 0110), to name a targeted summon to the server (ADR 0111).
    server_len: usize,
    /// Whether this seat's heading has been taken from the server yet.
    heading_taken: bool,
    /// The heading (radians) the rules turned this player to with a
    /// teleport behind its target (ADR 0106), not yet taken by the client.
    turned: Option<f32>,
    /// Relayed per-seat locked looks in local actor order.
    appearances: Vec<Option<WireAppearance>>,
    appearances_version: u64,
    /// Relayed per-seat `Name#1234` handles in local actor order (empty
    /// until the server sends them).
    handles: Vec<Option<Handle>>,
    /// Relayed per-seat tags (the admin tag) in local actor order.
    tags: Vec<Tags>,
    /// Relayed per-seat cosmetics (display name, title, weapon glows; ADR
    /// 0151) in local actor order (empty until the server sends any).
    cosmetics: Vec<Cosmetics>,
    /// A hub world (ADR 0057): `Welcome.hub`.
    hub: bool,
    /// Hub worlds: who holds each fighter id (the `Member` relay).
    members: HashMap<u32, Member>,
    /// Hub worlds: the newest snapshot, to reconcile with.
    newest_world: Option<Snapshot>,
    /// Hub worlds: the last snapshot received in full or rebuilt from a
    /// delta, which the next `WorldDelta` applies to.
    last_world: Option<Snapshot>,
    /// The free casts (ADR 0114) this player spent: a spell, the local
    /// unit it was cast at and the tick that unit's aura would end. The
    /// snapshots carry no ledger, so the client keeps this record itself,
    /// for its action bar.
    free_spent: Vec<(SpellId, usize, u64)>,
    /// The free casts the server says were spent before this connection
    /// (`FreeCastsSpent`), as `free_spent` but in the server's numbering:
    /// the next snapshot gives the local one.
    free_told: Vec<(SpellId, usize, u64)>,
    /// The tick of the newest `Welcome`, which `FreeCastsSpent` counts from.
    welcomed_at: u64,
    /// A snapshot just received teleported or swapped this player (ADR
    /// 0106): the next reconcile draws it where it landed at once, however
    /// short the way, never easing down out of a jump.
    own_teleported: bool,
    pub stats: Stats,
}

/// Relayed tags for the page: an array of `{"admin": bool}` per local
/// actor, or `null` when no seat has a tag.
pub fn tags_json(tags: &[Tags]) -> String {
    if tags.is_empty() {
        return "null".to_owned();
    }
    let entries: Vec<serde_json::Value> = tags
        .iter()
        .map(|tags| serde_json::json!({ "admin": tags.admin }))
        .collect();
    serde_json::Value::Array(entries).to_string()
}

/// Relayed handles for the page: an array of `"Name#1234"` or `null` per
/// local actor.
pub fn handles_json(handles: &[Option<Handle>]) -> String {
    let entries: Vec<serde_json::Value> = handles
        .iter()
        .map(|handle| handle.map_or(serde_json::Value::Null, |h| h.to_string().into()))
        .collect();
    serde_json::Value::Array(entries).to_string()
}

/// Relayed cosmetics for the page (ADR 0151): an array per local actor of
/// `{"name", "title", "glows"}` (the display name or null, the equipped
/// title's id or null, and the worn glows by `"<class id>.main" | ".off"`,
/// as the door lists a player's own), or `null` for a unit with none; the
/// whole is `null` when no unit has any.
pub fn cosmetics_json(cosmetics: &[Cosmetics]) -> String {
    if cosmetics.iter().all(|c| *c == Cosmetics::default()) {
        return "null".to_owned();
    }
    let entries: Vec<serde_json::Value> = cosmetics
        .iter()
        .map(|c| {
            if *c == Cosmetics::default() {
                return serde_json::Value::Null;
            }
            let glows: serde_json::Map<String, serde_json::Value> = c
                .glows
                .iter()
                .map(|worn| {
                    let hand = if worn.off { "off" } else { "main" };
                    (
                        format!("{}.{hand}", worn.class.0.id()),
                        worn.glow.clone().into(),
                    )
                })
                .collect();
            serde_json::json!({
                "name": c.name.map(|name| name.to_string()),
                "title": c.title,
                "glows": glows,
            })
        })
        .collect();
    serde_json::Value::Array(entries).to_string()
}

/// Local order for `seat` among `count` actors: `order[local] = actor`.
pub fn seat_order(seat: usize, count: usize) -> Vec<usize> {
    let team = seat % 2;
    let friends: Vec<usize> = std::iter::once(seat)
        .chain((0..count).filter(|actor| actor % 2 == team && *actor != seat))
        .collect();
    let enemies: Vec<usize> = (0..count).filter(|actor| actor % 2 != team).collect();
    (0..count)
        .map(|local| {
            if local % 2 == 0 {
                friends[local / 2]
            } else {
                enemies[local / 2]
            }
        })
        .collect()
}

/// Local order in a hub world of `count` slots for the player in `seat`:
/// their slot first, then the others in slot order. Stable while the world
/// grows, since new slots only ever come at the end.
pub fn world_order(seat: usize, count: usize) -> Vec<usize> {
    std::iter::once(seat)
        .chain((0..count).filter(|slot| *slot != seat))
        .collect()
}

/// Presentation yaw (radians, 0 facing −Z) of a rules binary angle.
pub fn yaw(facing: u16) -> f32 {
    f32::from(facing) / 65536.0 * std::f32::consts::TAU
}

/// The map the newest match `Welcome` among `feed`'s frames names: found
/// before the frames are read, since they are predicted on that map.
pub fn welcomed_map(feed: &Feed) -> Option<u64> {
    // `Welcome` is the first message: only those frames are decoded twice.
    let welcomes = feed.frames.iter().filter(|frame| frame.first() == Some(&0));
    welcomes
        .rev()
        .find_map(|frame| match ServerMessage::decode(frame) {
            Ok(ServerMessage::Welcome(welcome)) if !welcome.hub => Some(welcome.map),
            _ => None,
        })
}

impl Session {
    /// The match's map, once the server has welcomed this connection.
    pub fn map_hash(&self) -> Option<u64> {
        self.map.filter(|_| !self.hub)
    }

    /// The `Loaded` message, once a connection, when `loaded` says this
    /// client has the match's map on the screen (ADR 0201). Spectators and
    /// hub worlds are never waited for.
    pub fn report_loaded(&mut self, loaded: bool) -> Option<Vec<u8>> {
        let due = loaded
            && !self.told_loaded
            && !self.hub
            && !self.spectator
            && matches!(self.phase, Phase::Waiting | Phase::Playing);
        due.then(|| {
            self.told_loaded = true;
            ClientMessage::Loaded.encode()
        })
    }

    /// Whether the server announced a map this build does not have (`None` before the welcome).
    pub fn map_differs(&self) -> Option<bool> {
        self.map.map(|digest| {
            // A hub world announces the plaza (ADR 0057).
            if self.hub {
                digest != arena_sim::hub::plaza_digest()
            } else {
                arena_map::built_in_by_hash(digest).is_none()
            }
        })
    }
    /// Total ticks in the round announced by the server (`MAX_ROUND_TICKS` before welcome).
    pub fn round_ticks(&self) -> u64 {
        self.round_ticks.unwrap_or(MAX_ROUND_TICKS)
    }
    /// The match's preparation phase in ticks (ADR 0119); 0 for none.
    pub fn preparation_ticks(&self) -> u64 {
        self.preparation_ticks
    }
    /// Monotonic counter bumped whenever the relayed per-seat appearances change.
    pub fn appearances_version(&self) -> u64 {
        self.appearances_version
    }
    /// Relayed per-seat locked appearances in local actor order.
    #[cfg(test)]
    pub fn appearances(&self) -> &[Option<WireAppearance>] {
        &self.appearances
    }
    /// Relayed per-seat handles in local actor order: the server's, from
    /// signed tickets, never a client's claim.
    pub fn handles(&self) -> &[Option<Handle>] {
        &self.handles
    }
    /// Relayed per-seat tags in local actor order (empty when no seat has
    /// one).
    pub fn tags(&self) -> &[Tags] {
        &self.tags
    }
    /// Relayed per-seat cosmetics in local actor order (ADR 0151; empty
    /// when no seat has any): the server's, from signed tickets.
    pub fn cosmetics(&self) -> &[Cosmetics] {
        &self.cosmetics
    }
    /// JSON representation of the relayed local-order appearances for the browser
    /// kit catalog (`null` until received, otherwise an array of `Appearance | null`).
    pub fn appearances_json(&self) -> String {
        if self.appearances.is_empty() {
            return "null".to_owned();
        }
        let entries: Vec<serde_json::Value> = self
            .appearances
            .iter()
            .map(|look| match look {
                None => serde_json::Value::Null,
                Some(look) => {
                    let groups: serde_json::Map<String, serde_json::Value> = look
                        .groups
                        .iter()
                        .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
                        .collect();
                    let variants: serde_json::Map<String, serde_json::Value> = look
                        .variants
                        .iter()
                        .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
                        .collect();
                    serde_json::json!({
                        "version": 1,
                        "ancestry": look.ancestry,
                        "body": look.body,
                        "skinTone": look.skin_tone,
                        "hairColor": look.hair_color,
                        "facialHairColor": look.facial_hair_color,
                        "browColor": look.brow_color,
                        "eyes": look.eyes,
                        "build": f64::from(look.build) / 100.0,
                        "muscle": look.muscle,
                        "groups": groups,
                        "variants": variants,
                    })
                }
            })
            .collect();
        serde_json::to_string(&entries).expect("appearances serialize to json")
    }
    /// Whether [`Self::view`] still shows a snapshot from before this
    /// connection, the old one's last (a reconnect keeps them drawn).
    pub fn settling(&self) -> bool {
        self.snapshots
            .front()
            .is_none_or(|shown| self.first_tick.is_none_or(|first| shown.tick < first))
    }
    /// Whether intent should be sent now (never true while spectating).
    pub fn joined(&self) -> bool {
        !self.spectator
            && self.seat.is_some()
            && matches!(self.phase, Phase::Waiting | Phase::Playing)
    }
    /// Whether this connection is a watch-only spectator.
    pub fn is_spectator(&self) -> bool {
        self.spectator
    }

    /// Takes the runtime's feed for this frame and returns this player's
    /// rejected intents. `now` is in seconds.
    pub fn receive(&mut self, feed: &Feed, now: f64, layout: &Layout) -> Vec<Rejection> {
        let mut rejections = Vec::new();
        // A pong is read once a frame, so a page busy loading (a long frame)
        // would add its stall to the round trip: 200 ms and more on entering
        // the hub (the user's report of 2026-12-12). Pings in flight across
        // such a frame are not measured.
        if self
            .last_frame
            .is_some_and(|last| now - last > STALL_SECONDS)
        {
            for ping in &mut self.pings {
                ping.2 = true;
            }
        }
        self.last_frame = Some(now);
        // Running ticks this frame delivered, for the tick-rate estimate.
        let mut frame_ticks = Vec::new();
        if feed.generation == 0 {
            return rejections;
        }
        if self.greeted != Some(feed.generation) {
            self.greeted = Some(feed.generation);
            self.first_tick = None;
            // A new connection (already greeted by the runtime): its
            // sequence numbers start again, and the match continues from
            // whatever the server says next.
            self.phase = Phase::Connecting;
            self.told_loaded = false;
            self.loading = None;
            self.seq = 0;
            self.unacked.clear();
            self.pings.clear();
            self.last_ping = None;
            // Old sequence numbers mean nothing to the new connection.
            self.predictor.reset();
            self.pacer.reset();
            self.tick_rate.reset();
            self.interp_delay.reset();
            self.last_view_tick = 0;
            self.frame_inputs = (f64::NAN, 0);
            self.own = None;
            // The server always sends Appearances (and Handles) right after
            // Welcome when any seat has one.
            self.handles.clear();
            self.tags.clear();
            self.cosmetics.clear();
            self.members.clear();
            self.newest_world = None;
            self.last_world = None;
            self.free_spent.clear();
            if !self.appearances.is_empty() {
                self.appearances.clear();
                self.appearances_version += 1;
            }
        }
        for frame in &feed.frames {
            // A server playing by other combat data is refused until the
            // next connection (ADR 0093): its spell indices and numbers mean
            // something else here.
            if self.phase == Phase::Closed(ErrorCode::VersionMismatch) {
                break;
            }
            let Ok(message) = ServerMessage::decode(frame) else {
                self.phase = Phase::Closed(ErrorCode::Malformed);
                continue;
            };
            match message {
                ServerMessage::Welcome(welcome)
                    if welcome.data != arena_protocol::data_version() =>
                {
                    self.phase = Phase::Closed(ErrorCode::VersionMismatch);
                }
                // Nobody plays on a floor they cannot see (ADR 0201): a match
                // on a map this build does not have needs a newer page.
                ServerMessage::Welcome(welcome)
                    if !welcome.hub && arena_map::built_in_by_hash(welcome.map).is_none() =>
                {
                    self.phase = Phase::Closed(ErrorCode::VersionMismatch);
                }
                ServerMessage::Welcome(welcome) if welcome.hub => {
                    let seat = Some(usize::from(welcome.actor));
                    if !self.hub
                        || self.seat != seat
                        || self
                            .snapshots
                            .back()
                            .is_some_and(|newest| newest.tick > welcome.tick)
                    {
                        self.snapshots.clear();
                        self.free_spent.clear();
                        self.events.clear();
                        self.logged.clear();
                        self.log_health = None;
                        self.view_tick = None;
                        self.last_view_tick = 0;
                        self.heading_taken = false;
                    }
                    // Every Welcome starts the member list afresh: the
                    // server sends it whole right after. Free casts spent
                    // before it are forgotten (the server's ledger is not
                    // the client's to keep across a join: it tells the ones
                    // that still count right after, `FreeCastsSpent`).
                    self.members.clear();
                    self.free_spent.clear();
                    self.free_told.clear();
                    self.welcomed_at = welcome.tick;
                    self.handles.clear();
                    self.tags.clear();
                    if !self.appearances.is_empty() {
                        self.appearances.clear();
                        self.appearances_version += 1;
                    }
                    self.hub = true;
                    self.spectator = false;
                    self.seat = seat;
                    self.order.clear();
                    self.map = Some(welcome.map);
                    self.round_ticks = Some(welcome.round_ticks);
                    self.predictor.set_round_limit(welcome.round_ticks);
                    self.preparation_ticks = welcome.preparation_ticks;
                    self.predictor.set_preparation(welcome.preparation_ticks);
                    self.countdown_ends = None;
                    self.phase = Phase::Waiting;
                }
                ServerMessage::Welcome(welcome) => {
                    self.free_spent.clear();
                    self.free_told.clear();
                    self.welcomed_at = welcome.tick;
                    // From a hub world into a match: nothing buffered applies.
                    let was_hub = std::mem::take(&mut self.hub);
                    if was_hub {
                        self.snapshots.clear();
                        self.free_spent.clear();
                        self.events.clear();
                        self.logged.clear();
                        self.log_health = None;
                        self.view_tick = None;
                        self.last_view_tick = 0;
                        self.heading_taken = false;
                        self.members.clear();
                        self.newest_world = None;
                        self.last_world = None;
                    }
                    let count = usize::from(welcome.team_size) * 2;
                    let seat = welcome.seat();
                    let invalid_seat = if welcome.spectator {
                        welcome.actor != 0
                    } else {
                        seat.is_none_or(|s| s >= count)
                    };
                    if invalid_seat
                        || welcome.round_ticks == 0
                        || welcome.round_ticks > MAX_ROUND_TICKS
                    {
                        self.phase = Phase::Closed(ErrorCode::Malformed);
                        continue;
                    }
                    if self.spectator != welcome.spectator
                        || self.seat != seat
                        || self.order.len() != count
                        || self.snapshots.back().is_some_and(|newest| {
                            newest.tick > welcome.tick || newest.result.is_some()
                        })
                    {
                        // A different role, seat, match, finished round, or tick rewind: nothing buffered applies.
                        self.snapshots.clear();
                        self.free_spent.clear();
                        self.events.clear();
                        self.logged.clear();
                        self.log_health = None;
                        self.view_tick = None;
                        self.last_view_tick = 0;
                        self.heading_taken = false;
                        self.handles.clear();
                        self.tags.clear();
                        if !self.appearances.is_empty() {
                            self.appearances.clear();
                            self.appearances_version += 1;
                        }
                    }
                    self.spectator = welcome.spectator;
                    self.seat = seat;
                    self.order = match seat {
                        Some(seat) => seat_order(seat, count),
                        None => (0..count).collect(),
                    };
                    self.map = Some(welcome.map);
                    self.round_ticks = Some(welcome.round_ticks);
                    self.predictor.set_round_limit(welcome.round_ticks);
                    self.preparation_ticks = welcome.preparation_ticks;
                    self.predictor.set_preparation(welcome.preparation_ticks);
                    self.countdown_ends = None;
                    self.phase = Phase::Waiting;
                }
                ServerMessage::Snapshot(snapshot) if self.hub => {
                    if let Some(reason) = self.receive_world(snapshot, now, &mut frame_ticks) {
                        rejections.extend(reason);
                    }
                }
                ServerMessage::Snapshot(snapshot) => {
                    if (self.seat.is_none() && !self.spectator)
                        || seats_of(&snapshot.fighters) != self.order.len()
                        || snapshot.roster.is_some()
                    {
                        continue;
                    }
                    while self
                        .unacked
                        .front()
                        .is_some_and(|(seq, _)| *seq <= snapshot.ack)
                    {
                        let (_, sent) = self.unacked.pop_front().expect("checked front");
                        if snapshot.tick > 0 {
                            smooth(&mut self.stats.input_ms, (now - sent) * 1000.0);
                        }
                    }
                    let authoritative: Vec<Combatant> = snapshot
                        .fighters
                        .iter()
                        .map(FighterState::combatant)
                        .collect();
                    let result = snapshot.result.map(RoundResult::from);
                    self.server_len = authoritative.len();
                    self.newest_state =
                        Some((snapshot.tick, authoritative.clone(), result, snapshot.ack));
                    if snapshot.tick > 0 {
                        frame_ticks.push(snapshot.tick);
                        if !self.spectator {
                            self.pacer.observe(snapshot.queued);
                            self.stats.queued = self.pacer.average();
                            self.stats.queued_min = self.pacer.minimum();
                        }
                    }
                    // The hash covers what every recipient is sent (ADR 0109).
                    if authoritative.len() >= 2
                        && arena_protocol::shared_hash(snapshot.tick, &authoritative, result, None)
                            != snapshot.hash
                    {
                        self.stats.hash_mismatches += 1;
                    }
                    // Players by the local order, then summons in places
                    // of their team's local parity (ADR 0110).
                    let places = SummonPlaces::new(&self.order, authoritative.len());
                    let local = |server: usize| places.local(&self.order, server);
                    let mut fighters: Vec<Combatant> = places
                        .server_order(&self.order)
                        .iter()
                        .map(|&actor| {
                            let mut fighter = match actor {
                                Some(actor) => authoritative[actor].clone(),
                                None => {
                                    Combatant::new(arena_sim::arena::Position { x: 0, z: 0 }, 0)
                                }
                            };
                            if let Some(cast) = fighter.active_cast.as_mut() {
                                cast.target = cast.target.and_then(local);
                            }
                            if let Some(buffered) = fighter.buffered_cast.as_mut() {
                                buffered.target = buffered.target.and_then(local);
                            }
                            fighter.auras.remap_casters(|server_caster| {
                                local(server_caster).unwrap_or(server_caster)
                            });
                            // A zone's slots name units too (ADR 0102).
                            for area in &mut fighter.areas {
                                area.remap_units(|server| local(server).unwrap_or(server));
                            }
                            // So does a charge's goal (ADR 0106).
                            remap_motion(&mut fighter, local);
                            // And a summon's owner, orders and focus, and
                            // the enemy a weapon is engaged with.
                            remap_unit(&mut fighter, local);
                            fighter.engaged = fighter.engaged.and_then(|engaged| {
                                Some(arena_sim::auto_attacks::Engaged {
                                    actor: local(engaged.actor)?,
                                    ..engaged
                                })
                            });
                            fighter
                        })
                        .collect();
                    places.pad(&mut fighters);
                    let connected = places
                        .server_order(&self.order)
                        .iter()
                        .map(|&actor| actor.is_none_or(|actor| snapshot.fighters[actor].connected))
                        .collect();
                    let hidden = places
                        .server_order(&self.order)
                        .iter()
                        .map(|&actor| actor.is_some_and(|actor| snapshot.fighters[actor].hidden))
                        .collect();
                    let scoreboard = snapshot
                        .scoreboard
                        .as_ref()
                        .filter(|scores| scores.len() == self.order.len())
                        .map(|scores| self.order.iter().map(|&actor| scores[actor]).collect());
                    let my_team = self.seat.map_or(0, |seat| seat % 2);
                    // Translate result team parity into local numbering (local 0 is my team).
                    let local_result = result.map(|result| match result {
                        RoundResult::Won { team } => RoundResult::Won {
                            team: usize::from(team != my_team),
                        },
                        other => other,
                    });
                    for event in &snapshot.events {
                        match event.event {
                            WireEvent::Rejected(reason) => rejections.push(reason.into()),
                            other => {
                                if let Some(shown) = self.local_event(other, my_team) {
                                    self.events.push_back((event.tick, shown));
                                    if self.events.len() > 256 {
                                        self.events.pop_front();
                                    }
                                }
                            }
                        }
                    }
                    self.log_events(snapshot.tick, &snapshot.events, &fighters);
                    self.stats.snapshots += 1;
                    self.phase = if result.is_some() {
                        Phase::Finished
                    } else if snapshot.tick > 0 {
                        Phase::Playing
                    } else {
                        Phase::Waiting
                    };
                    // Out-of-order or repeated ticks cannot happen over one
                    // TCP stream, but a reconnect or new match may rewind; keep order.
                    let rewound = self
                        .snapshots
                        .back()
                        .is_some_and(|newest| newest.tick > snapshot.tick);
                    if rewound || snapshot.tick < self.last_view_tick {
                        self.last_view_tick = 0;
                        self.view_tick = None;
                    }
                    while self
                        .snapshots
                        .back()
                        .is_some_and(|newest| newest.tick >= snapshot.tick)
                    {
                        self.snapshots.pop_back();
                    }
                    let local = |server| {
                        SummonPlaces::new(&self.order, snapshot.fighters.len())
                            .local(&self.order, server)
                    };
                    let teleported = teleported(&snapshot.events, local);
                    if !self.spectator {
                        self.own_teleported |= teleported & 1 != 0;
                        let before = self
                            .snapshots
                            .back()
                            .filter(|before| before.tick + 1 == snapshot.tick)
                            .and_then(|before| before.fighters.first());
                        let spent = free_casts_spent(
                            snapshot.tick,
                            &snapshot.events,
                            &fighters,
                            before,
                            local,
                        );
                        let told = told_free_casts(&mut self.free_told, local);
                        note_free_casts(&mut self.free_spent, snapshot.tick, told);
                        note_free_casts(&mut self.free_spent, snapshot.tick, spent);
                    }
                    if !self.spectator && turned_own(&snapshot.events, local) {
                        self.turned = fighters.first().map(|own| yaw(own.facing));
                    }
                    self.first_tick.get_or_insert(snapshot.tick);
                    self.snapshots.push_back(Received {
                        tick: snapshot.tick,
                        fighters,
                        connected,
                        hidden,
                        result: local_result,
                        scoreboard,
                        world: None,
                        teleported,
                    });
                    self.newest_at = now;
                    while self.snapshots.len() > BUFFER {
                        self.snapshots.pop_front();
                    }
                }
                ServerMessage::Pong { nonce } => {
                    if let Some(index) = self.pings.iter().position(|(sent, _, _)| *sent == nonce) {
                        let (_, at, stalled) = self.pings.remove(index).expect("found ping");
                        if !stalled {
                            smooth(&mut self.stats.rtt_ms, (now - at) * 1000.0);
                        }
                    }
                }
                ServerMessage::Error(code) => self.phase = Phase::Closed(code),
                ServerMessage::Appearances(server_looks) => {
                    if (self.seat.is_none() && !self.spectator)
                        || server_looks.len() != self.order.len()
                    {
                        continue;
                    }
                    let local: Vec<Option<WireAppearance>> = self
                        .order
                        .iter()
                        .map(|&actor| server_looks[actor].clone())
                        .collect();
                    if self.appearances != local {
                        self.appearances = local;
                        self.appearances_version += 1;
                    }
                }
                ServerMessage::Handles(server_handles) => {
                    if (self.seat.is_none() && !self.spectator)
                        || server_handles.len() != self.order.len()
                    {
                        continue;
                    }
                    self.handles = self
                        .order
                        .iter()
                        .map(|&actor| server_handles[actor])
                        .collect();
                }
                ServerMessage::Tags(server_tags) => {
                    if (self.seat.is_none() && !self.spectator)
                        || server_tags.len() != self.order.len()
                    {
                        continue;
                    }
                    self.tags = self.order.iter().map(|&actor| server_tags[actor]).collect();
                }
                ServerMessage::Cosmetics(server_cosmetics) => {
                    if (self.seat.is_none() && !self.spectator)
                        || server_cosmetics.len() != self.order.len()
                    {
                        continue;
                    }
                    self.cosmetics = self
                        .order
                        .iter()
                        .map(|&actor| server_cosmetics[actor].clone())
                        .collect();
                }
                ServerMessage::Member(member) if self.hub => {
                    self.members.insert(member.id, *member);
                    self.relay_members();
                }
                ServerMessage::WorldDelta(delta) if self.hub => {
                    // A delta needs the snapshot it was made against; without
                    // it (a frame lost while paused) wait for a full one.
                    let rebuilt = self
                        .last_world
                        .as_ref()
                        .and_then(|base| delta.apply(base).ok());
                    match rebuilt {
                        Some(snapshot) => {
                            if let Some(reason) =
                                self.receive_world(snapshot, now, &mut frame_ticks)
                            {
                                rejections.extend(reason);
                            }
                        }
                        None => self.stats.skipped_deltas += 1,
                    }
                }
                ServerMessage::MemberLeft { id } if self.hub => {
                    self.members.remove(&id);
                    self.relay_members();
                }
                ServerMessage::Loading { loaded, ticks } if !self.hub => {
                    if loaded.len() == self.order.len() {
                        let ends = now + f64::from(ticks) / arena_sim::TICKS_PER_SECOND as f64;
                        self.loading = Some((loaded, ends));
                    }
                }
                ServerMessage::Countdown { ticks } if !self.hub => {
                    self.loading = None;
                    self.countdown_ends =
                        Some(now + f64::from(ticks) / arena_sim::TICKS_PER_SECOND as f64);
                }
                ServerMessage::FreeCastsSpent(spent) => {
                    self.free_told = spent
                        .iter()
                        .map(|spent| {
                            (
                                spent.spell.into(),
                                usize::from(spent.target),
                                self.welcomed_at + u64::from(spent.ticks),
                            )
                        })
                        .collect();
                }
                ServerMessage::Member(_)
                | ServerMessage::MemberLeft { .. }
                | ServerMessage::WorldDelta(_)
                | ServerMessage::Loading { .. }
                | ServerMessage::Countdown { .. } => {}
            }
        }
        self.tick_rate
            .observe_frame(now, frame_ticks.iter().copied());
        self.interp_delay
            .observe_frame(now, frame_ticks, self.tick_rate.rate());
        self.reconcile(layout);
        rejections
    }

    /// Rebuilds the prediction from the newest snapshot. A correction moves
    /// the drawn position by nothing at first: the offset absorbs it and
    /// fades in `view`. A teleport is drawn where it landed at once.
    fn reconcile(&mut self, layout: &Layout) {
        let teleported = std::mem::take(&mut self.own_teleported);
        let seat = match (self.phase, self.seat) {
            (Phase::Playing, Some(seat)) => seat,
            (Phase::Waiting, Some(_)) => {
                // Inputs the server discarded while waiting are dropped;
                // ones still in flight may land after the start and act.
                if let Some((_, _, _, ack)) = self.newest_state.take() {
                    self.predictor.acknowledge(ack);
                }
                self.own = None;
                self.stats.predicted_ticks = self.predictor.pending();
                return;
            }
            _ => {
                // A finished round no longer moves: show the server's state.
                self.predictor.reset();
                self.own = None;
                return;
            }
        };
        let before = self.predictor.predicted();
        let moved = if self.hub {
            let Some(snapshot) = self.newest_world.take() else {
                return;
            };
            self.predictor.reconcile_hub(&snapshot, seat)
        } else {
            let Some((tick, fighters, result, ack)) = self.newest_state.take() else {
                return;
            };
            self.predictor
                .reconcile(layout, tick, fighters, result, seat, ack)
        };
        let Some(after) = self.predictor.predicted() else {
            self.own = None;
            return;
        };
        let after = place(&after);
        let grounded = self.predictor.airborne() == Some(false);
        match (&mut self.own, before) {
            (Some(own), Some(before)) if !teleported => {
                let shift = after - place(&before);
                own.previous += shift;
                own.current = after;
                own.offset = settle(
                    own.offset - shift,
                    self.predictor.predicted().as_ref(),
                    grounded,
                );
            }
            (own, _) => {
                *own = Some(Own {
                    previous: after,
                    current: after,
                    offset: Vec3::ZERO,
                });
            }
        }
        if let Some(moved) = moved.filter(|moved| *moved > 0) {
            self.stats.last_correction_mm = Some(moved);
        }
        self.stats.corrections = self.predictor.corrections();
        self.stats.predicted_ticks = self.predictor.pending();
    }

    /// Server ticks per second on this client's clock: the rate to send
    /// inputs at (before pacing) and to advance the view by.
    pub fn tick_rate(&self) -> f64 {
        self.tick_rate.rate()
    }

    /// Current adaptive remote-fighter interpolation delay, in server ticks.
    #[cfg(test)]
    pub fn interp_delay_ticks(&self) -> f64 {
        self.interp_delay.delay_ticks()
    }

    /// How much to stretch the fixed input interval so this player's queue
    /// on the server stays near one input: above 1 sends slower.
    pub fn pace(&self) -> f64 {
        if self.phase == Phase::Playing {
            self.pacer.factor()
        } else {
            1.0
        }
    }

    /// The predicted fighter, for drawing; `None` unless a round is running.
    pub fn own(&self) -> Option<Own> {
        self.own
    }
    /// This player's heading as the server has it (radians), once per seat:
    /// the first time a snapshot is in after joining a match or taking a
    /// different seat. The heading is local afterwards, for responsive
    /// turning; a reconnect to the same seat keeps it. Joining a new match
    /// thus starts facing out of the starting room, toward the other team.
    pub fn take_initial_heading(&mut self) -> Option<f32> {
        if self.spectator || self.heading_taken {
            return None;
        }
        let own = self.snapshots.back()?.fighters.first()?;
        self.heading_taken = true;
        Some(yaw(own.facing))
    }
    /// The heading (radians) the rules turned this player to, once: a
    /// teleport behind its target faces it (Shadeslip, ADR 0106). The
    /// client sends its own heading with every input, so it adopts this
    /// one, or its next input would turn the player straight back.
    pub fn take_turn(&mut self) -> Option<f32> {
        self.turned.take()
    }
    /// The predicted fighter's rules state, for the HUD's own checks.
    pub fn predicted(&self) -> Option<Combatant> {
        self.own.and(self.predictor.predicted())
    }

    /// The server's actor at local place `local`, by the newest snapshot's
    /// roster: a player by the order, a summon by its place (ADR 0111).
    fn server_actor(&self, local: usize) -> Option<usize> {
        SummonPlaces::new(&self.order, self.server_len.max(self.order.len()))
            .server(&self.order, local)
    }

    /// Queues the combat log's copy of a snapshot's events (ADR 0123):
    /// only what the server sent this player, in local order, each control's
    /// diminishing step read from `fighters` (this snapshot's, local order).
    fn log_events(&mut self, tick: u64, events: &[TickEvent], fighters: &[Combatant]) {
        let places = SummonPlaces::new(&self.order, usize::MAX);
        let local = |actor: u8| places.local(&self.order, usize::from(actor));
        // Each fighter's health as this tick began: the last snapshot's,
        // if it was the tick before.
        let before = match &self.log_health {
            Some((last, health)) if last.checked_add(1) == Some(tick) => health.as_slice(),
            _ => &[],
        };
        let logged: Vec<(u64, crate::combat_log::Logged)> = events
            .iter()
            .filter_map(|item| {
                crate::combat_log::from_wire(item.event, local, fighters, before)
                    .map(|logged| (item.tick, logged))
            })
            .collect();
        self.log_health = Some((tick, crate::combat_log::healths(fighters)));
        for item in logged {
            if self.logged.len() == 4 * crate::combat_log::CAPACITY {
                self.logged.pop_front();
            }
            self.logged.push_back(item);
        }
    }

    fn local_event(&self, event: WireEvent, my_team: usize) -> Option<Shown> {
        // A summon's place keeps its number, or swaps with its pair's when
        // the local teams swap parity (ADR 0110).
        let places = SummonPlaces::new(&self.order, usize::MAX);
        let local = |actor: u8| places.local(&self.order, usize::from(actor));
        let opt_local = |actor: Option<u8>| match actor {
            None => Some(None),
            Some(a) => Some(Some(local(a)?)),
        };
        Some(match event {
            WireEvent::CastStarted {
                actor,
                spell,
                target,
                duration_ticks,
            } => Shown::CastStarted {
                actor: local(actor)?,
                spell: spell.into(),
                target: opt_local(target)?,
                duration_ticks,
            },
            WireEvent::CastCompleted {
                actor,
                spell,
                target,
            } => Shown::CastCompleted {
                actor: local(actor)?,
                spell: spell.into(),
                target: opt_local(target)?,
            },
            WireEvent::CastInterrupted {
                actor,
                spell,
                reason,
                by,
            } => Shown::CastInterrupted {
                actor: local(actor)?,
                spell: spell.into(),
                reason: reason.into(),
                by: match by {
                    None => None,
                    Some(by) => Some(by.interrupter(local)?),
                },
            },
            WireEvent::Hit {
                actor,
                target,
                damage,
                source,
                critical,
            } => Shown::Hit {
                actor: local(actor)?,
                target: local(target)?,
                damage,
                source: source.into(),
                critical,
            },
            WireEvent::Healed {
                actor,
                target,
                amount,
                source,
                critical,
            } => Shown::Healed {
                actor: local(actor)?,
                target: local(target)?,
                amount,
                source: source.into(),
                critical,
            },
            WireEvent::Absorbed {
                actor,
                target,
                amount,
                source,
                ..
            } => Shown::Absorbed {
                actor: local(actor)?,
                target: local(target)?,
                amount,
                source: source.into(),
            },
            WireEvent::Immune {
                actor,
                target,
                source,
            } => Shown::Avoided {
                actor: local(actor)?,
                target: local(target)?,
                source: source.into(),
                parried: false,
            },
            WireEvent::Parried {
                actor,
                target,
                source,
            } => Shown::Avoided {
                actor: local(actor)?,
                target: local(target)?,
                source: source.into(),
                parried: true,
            },
            WireEvent::Jumped { actor } => Shown::Jumped {
                actor: local(actor)?,
            },
            WireEvent::AuraApplied {
                target,
                spell,
                effect,
                ..
            } if arena_sim::stealth::is_stealth_aura(spell.into(), effect) => Shown::Veiled {
                target: local(target)?,
            },
            WireEvent::AuraRefreshed {
                actor,
                target,
                spell,
                effect,
                ..
            } => Shown::Applied {
                actor: local(actor)?,
                target: local(target)?,
                spell: spell.into(),
                effect: Some(effect),
                refreshed: true,
            },
            WireEvent::AuraApplied {
                actor,
                target,
                spell,
                effect,
                ..
            } => Shown::Applied {
                actor: local(actor)?,
                target: local(target)?,
                spell: spell.into(),
                effect: Some(effect),
                refreshed: false,
            },
            WireEvent::ControlApplied {
                actor,
                target,
                spell,
                ..
            } => Shown::Applied {
                actor: local(actor)?,
                target: local(target)?,
                spell: spell.into(),
                effect: None,
                refreshed: false,
            },
            WireEvent::Dispelled {
                actor,
                target,
                spell,
                aura_caster,
                aura,
            } if crate::spell_vfx::purges(spell.into())
                || crate::spell_vfx::transfers(spell.into()) =>
            {
                Shown::Dispelled {
                    actor: local(actor)?,
                    target: local(target)?,
                    spell: spell.into(),
                    aura_caster: local(aura_caster),
                    aura: aura.into(),
                }
            }
            WireEvent::Spread {
                actor,
                from,
                to,
                spell,
            } => Shown::Spread {
                actor: local(actor)?,
                from: local(from)?,
                to: local(to)?,
                spell: spell.into(),
            },
            WireEvent::Transferred { from, to, link, .. } => Shown::Transferred {
                from: local(from)?,
                to: local(to)?,
                link: link.map(SpellId::from),
            },
            WireEvent::Displaced {
                actor,
                target,
                spell,
                kind,
                from,
                to,
            } => Shown::Displaced {
                actor: local(actor),
                target: local(target)?,
                spell: spell.into(),
                teleport: kind == WireDisplacement::Teleport,
                from: Position {
                    x: from[0],
                    z: from[1],
                },
                to: Position { x: to[0], z: to[1] },
            },
            WireEvent::Summoned { unit, .. } => Shown::Summoned { unit: local(unit)? },
            WireEvent::Anchor {
                actor,
                change: WireAnchorChange::Opened(spell),
                ..
            } => Shown::Opened {
                actor: local(actor)?,
                spell: spell.into(),
            },
            WireEvent::Despawned { actor, why } => Shown::Despawned {
                actor: local(actor)?,
                why: match why {
                    WireDespawn::Expired => arena_sim::arena::Despawn::Expired,
                    WireDespawn::Replaced => arena_sim::arena::Despawn::Replaced,
                    WireDespawn::Consumed => arena_sim::arena::Despawn::Consumed,
                    WireDespawn::OwnerDied => arena_sim::arena::Despawn::OwnerDied,
                },
            },
            WireEvent::Finished(result) => Shown::Finished {
                outcome: match RoundResult::from(result) {
                    RoundResult::Won { team } if team == my_team => Outcome::Won,
                    RoundResult::Won { .. } => Outcome::Lost,
                    RoundResult::Draw => Outcome::Draw,
                    RoundResult::TimeLimitDraw => Outcome::TimeLimitDraw,
                },
            },
            // Auras show in the fighters' state; the HUD has no use for
            // these events yet (ADR 0096).
            WireEvent::Rejected(_)
            | WireEvent::AuraRemoved { .. }
            | WireEvent::ControlBroken { .. }
            | WireEvent::ControlResisted { .. }
            | WireEvent::Dispelled { .. }
            // Moves show in the fighters' positions (ADR 0106).
            | WireEvent::DisplacementResisted { .. }
            // Summons show in the roster (ADR 0110); their rising and
            // their eating are drawn above.
            | WireEvent::Regrown { .. }
            // Anchors show in their owners' state (ADR 0117), and why one
            // went is left unsaid (ADR 0136).
            | WireEvent::Anchor { .. }
            | WireEvent::AreaResolved { .. }
            // Deaths and the auras they clear go to the combat log
            // (ADR 0123).
            | WireEvent::Died { .. }
            | WireEvent::AuraCleared { .. } => return None,
        })
    }

    /// The input frame for this tick, if joined. `attack` is a local index.
    #[cfg(test)]
    pub fn input(
        &mut self,
        movement: [i16; 2],
        facing: u16,
        jump: bool,
        attack: Option<usize>,
        now: f64,
    ) -> Option<Vec<u8>> {
        self.input_action(
            movement,
            facing,
            jump,
            attack.map(|target| CastAction::Cast {
                spell: SpellId::named("pulse"),
                target: Some(target),
            }),
            None,
            now,
        )
    }

    /// Sets the cast buffer (in ticks) sent with later casts.
    pub fn set_cast_buffer(&mut self, ticks: u8) {
        self.cast_buffer = ticks;
    }

    /// Cancels the player's own buffs of `spell` with the next input sent
    /// (ADR 0146). The server's snapshot shows the result; nothing is
    /// predicted.
    pub fn cancel_aura(&mut self, spell: SpellId) {
        self.cancel_aura = Some(spell);
    }

    /// The input frame for this tick with any spell or cast-cancel action.
    /// Target indices inside `action` and `selected`, the unit the player has
    /// selected, are local indices (0 = local player).
    pub fn input_action(
        &mut self,
        movement: [i16; 2],
        facing: u16,
        jump: bool,
        action: Option<CastAction>,
        selected: Option<usize>,
        now: f64,
    ) -> Option<Vec<u8>> {
        if !self.joined() {
            return None;
        }
        self.steps.push_back(now);
        while self.steps.front().is_some_and(|at| now - at >= 1.0) {
            self.steps.pop_front();
        }
        self.stats.steps_per_second = self.steps.len();
        if self.frame_inputs.0 == now {
            if self.frame_inputs.1 >= MAX_INPUTS_PER_FRAME {
                self.stats.skipped_inputs += 1;
                return None;
            }
            self.frame_inputs.1 += 1;
        } else {
            self.frame_inputs = (now, 1);
        }
        self.seq += 1;
        self.sends.push_back(now);
        while self.sends.front().is_some_and(|at| now - at >= 1.0) {
            self.sends.pop_front();
        }
        self.stats.sent_per_second = self.sends.len();
        self.unacked.push_back((self.seq, now));
        // A stalled server must not grow this without bound.
        if self.unacked.len() > 256 {
            self.unacked.pop_front();
        }
        {
            // Move at once; the server's snapshots will confirm or correct.
            // Inputs sent while waiting are recorded too: the match may start
            // before they arrive, and then the server applies them.
            let predicted = self.predictor.apply(
                self.seq,
                ActorInput {
                    movement: Some(Axes {
                        x: movement[0],
                        z: movement[1],
                    }),
                    facing: Some(facing),
                    jump,
                    action: None,
                    rewind_ticks: 0,
                    cast_buffer_ticks: 0,
                    selected: None,
                    cancel_aura: None,
                },
            );
            if let (Some(predicted), Some(own)) = (predicted, self.own.as_mut()) {
                own.previous = own.current;
                own.current = place(&predicted);
            }
            self.stats.predicted_ticks = self.predictor.pending();
        }
        let wire_action = match action {
            None => WireAction::None,
            Some(CastAction::Cancel) => WireAction::CancelCast,
            Some(CastAction::Cast { spell, target }) => match target {
                None => WireAction::Cast {
                    spell: spell.into(),
                    target: None,
                },
                // A player by the order, a summon by its place (ADR 0111:
                // summons may be targeted).
                Some(local) => self
                    .server_actor(local)
                    .and_then(|actor| u8::try_from(actor).ok())
                    .map_or(WireAction::None, |server_actor| WireAction::Cast {
                        spell: spell.into(),
                        target: Some(server_actor),
                    }),
            },
            // A ground point is a world position: no local index to map
            // (ADR 0101). The aim keeps it within the wire's bounds.
            Some(CastAction::CastAt { spell, point })
                if arena_sim::arena::ground_point_in_bounds(point) =>
            {
                WireAction::CastAt {
                    spell: spell.into(),
                    point: point.into(),
                }
            }
            Some(CastAction::CastAt { .. }) => WireAction::None,
            // The attack input (ADR 0125): the server resolves the class's
            // attack, so only the target crosses.
            Some(CastAction::Attack { target }) => self
                .server_actor(target)
                .and_then(|actor| u8::try_from(actor).ok())
                .map_or(WireAction::None, |target| WireAction::Attack { target }),
        };
        let target = selected
            .and_then(|local| self.server_actor(local))
            .and_then(|actor| u8::try_from(actor).ok());
        Some(
            ClientMessage::Input(InputFrame {
                seq: self.seq,
                movement,
                facing,
                jump,
                action: wire_action,
                view_tick: self.last_view_tick,
                cast_buffer: if matches!(
                    wire_action,
                    WireAction::Cast { .. } | WireAction::CastAt { .. } | WireAction::Attack { .. }
                ) {
                    self.cast_buffer
                } else {
                    0
                },
                target,
                cancel_aura: self.cancel_aura.take().map(WireSpell::from),
            })
            .encode(),
        )
    }

    /// A ping once a second while connected (seated players and spectators alike).
    pub fn ping(&mut self, now: f64) -> Option<Vec<u8>> {
        let active = self.joined()
            || (self.spectator && matches!(self.phase, Phase::Waiting | Phase::Playing));
        if !active || self.last_ping.is_some_and(|last| now - last < 1.0) {
            return None;
        }
        self.last_ping = Some(now);
        self.nonce = self.nonce.wrapping_add(1);
        self.pings.push_back((self.nonce, now, false));
        if self.pings.len() > 8 {
            self.pings.pop_front();
        }
        Some(ClientMessage::Ping { nonce: self.nonce }.encode())
    }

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

    /// The connection it last heard from.
    pub fn generation(&self) -> Option<u32> {
        self.greeted
    }

    /// Whether the server's world or match is there to be drawn.
    pub fn stands(&self) -> bool {
        self.hub || !self.snapshots.is_empty()
    }

    /// Whether this connection is in a hub world (ADR 0057).
    pub fn is_hub(&self) -> bool {
        self.hub
    }

    /// A hub world's snapshot: the local order from its roster, the
    /// prediction's newest state, the relayed identities for its slots, and
    /// events. Returns this player's rejections.
    fn receive_world(
        &mut self,
        snapshot: Snapshot,
        now: f64,
        frame_ticks: &mut Vec<u64>,
    ) -> Option<Vec<Rejection>> {
        let seat = self.seat?;
        let roster = snapshot.roster.as_ref()?;
        if seat >= snapshot.fighters.len()
            || roster
                .slots
                .get(seat)
                .map(|slot| Occupant::from(slot.occupant))
                != Some(Occupant::Player)
        {
            return None;
        }
        while self
            .unacked
            .front()
            .is_some_and(|(seq, _)| *seq <= snapshot.ack)
        {
            let (_, sent) = self.unacked.pop_front().expect("checked front");
            if snapshot.tick > 0 {
                smooth(&mut self.stats.input_ms, (now - sent) * 1000.0);
            }
        }
        let mismatched = snapshot.hub_arena().is_none() || snapshot.shared_hash() != snapshot.hash;
        if mismatched {
            self.stats.hash_mismatches += 1;
        }
        if snapshot.tick > 0 {
            frame_ticks.push(snapshot.tick);
            self.pacer.observe(snapshot.queued);
            self.stats.queued = self.pacer.average();
            self.stats.queued_min = self.pacer.minimum();
        }
        self.order = world_order(seat, snapshot.fighters.len());
        let slots = roster.slots();
        let local = |server: usize| self.order.iter().position(|&a| a == server);
        let fighters: Vec<Combatant> = self
            .order
            .iter()
            .map(|&actor| {
                let mut fighter = snapshot.fighters[actor].combatant();
                if let Some(cast) = fighter.active_cast.as_mut() {
                    cast.target = cast.target.and_then(local);
                }
                if let Some(held) = fighter.buffered_cast.as_mut() {
                    held.target = held.target.and_then(local);
                }
                fighter
                    .auras
                    .remap_casters(|server| local(server).unwrap_or(server));
                for area in &mut fighter.areas {
                    area.remap_units(|server| local(server).unwrap_or(server));
                }
                remap_motion(&mut fighter, local);
                // A pet's owner, order and focus, and its claws' enemy
                // (ADR 0110 amended: pets in hub worlds).
                remap_unit(&mut fighter, local);
                fighter.engaged = fighter.engaged.and_then(|engaged| {
                    Some(arena_sim::arena::Engaged {
                        actor: local(engaged.actor)?,
                        ..engaged
                    })
                });
                fighter
            })
            .collect();
        let teleported = teleported(&snapshot.events, local);
        self.own_teleported |= !self.spectator && teleported & 1 != 0;
        let turned = !self.spectator && turned_own(&snapshot.events, local);
        let before = self
            .snapshots
            .back()
            .filter(|before| before.tick + 1 == snapshot.tick)
            .and_then(|before| before.fighters.first());
        let spent = free_casts_spent(snapshot.tick, &snapshot.events, &fighters, before, local);
        let told = told_free_casts(&mut self.free_told, local);
        note_free_casts(&mut self.free_spent, snapshot.tick, told);
        note_free_casts(&mut self.free_spent, snapshot.tick, spent);
        let local_slots: Vec<Slot> = self.order.iter().map(|&actor| slots[actor]).collect();
        // Only a player can be disconnected: the server marks every slot no
        // socket holds unattached, practice posts and pets among them, and
        // a healing dummy showed "Disconnected" (the user's report of
        // 2026-12-16).
        let connected = self
            .order
            .iter()
            .map(|&actor| {
                slots[actor].occupant != Occupant::Player || snapshot.fighters[actor].connected
            })
            .collect();
        let hidden = self
            .order
            .iter()
            .map(|&actor| snapshot.fighters[actor].hidden)
            .collect();
        if turned {
            self.turned = fighters.first().map(|own| yaw(own.facing));
        }
        let mut rejections = Vec::new();
        for event in &snapshot.events {
            match event.event {
                WireEvent::Rejected(reason) => rejections.push(reason.into()),
                other => {
                    if let Some(shown) = self.local_event(other, 0) {
                        self.events.push_back((event.tick, shown));
                        if self.events.len() > 256 {
                            self.events.pop_front();
                        }
                    }
                }
            }
        }
        self.log_events(snapshot.tick, &snapshot.events, &fighters);
        self.stats.snapshots += 1;
        self.phase = if snapshot.tick > 0 {
            // Started: the countdown is over.
            self.countdown_ends = None;
            Phase::Playing
        } else {
            Phase::Waiting
        };
        let rewound = self
            .snapshots
            .back()
            .is_some_and(|newest| newest.tick > snapshot.tick);
        if rewound || snapshot.tick < self.last_view_tick {
            self.last_view_tick = 0;
            self.view_tick = None;
        }
        while self
            .snapshots
            .back()
            .is_some_and(|newest| newest.tick >= snapshot.tick)
        {
            self.snapshots.pop_back();
        }
        self.first_tick.get_or_insert(snapshot.tick);
        self.snapshots.push_back(Received {
            tick: snapshot.tick,
            fighters,
            connected,
            hidden,
            result: None,
            scoreboard: None,
            world: Some((local_slots, roster.next_id)),
            teleported,
        });
        self.newest_at = now;
        while self.snapshots.len() > BUFFER {
            self.snapshots.pop_front();
        }
        // Deltas build only on a snapshot that checked out; otherwise they
        // wait for the next full one.
        self.last_world = (!mismatched).then(|| snapshot.clone());
        self.newest_world = Some(snapshot);
        self.relay_members();
        Some(rejections)
    }

    /// Hub worlds: the handles, tags and looks of each local slot, from the
    /// member relay and the newest roster (none for vacant slots and
    /// training enemies).
    fn relay_members(&mut self) {
        let Some((slots, _)) = self
            .snapshots
            .back()
            .and_then(|newest| newest.world.as_ref())
        else {
            return;
        };
        let member = |slot: &Slot| {
            (slot.occupant == Occupant::Player)
                .then(|| self.members.get(&slot.id))
                .flatten()
        };
        let handles: Vec<Option<Handle>> = slots
            .iter()
            .map(|slot| member(slot).and_then(|m| m.handle))
            .collect();
        let tags: Vec<Tags> = slots
            .iter()
            .map(|slot| member(slot).map_or_else(Tags::default, |m| m.tags))
            .collect();
        let looks: Vec<Option<WireAppearance>> = slots
            .iter()
            .map(|slot| member(slot).and_then(|m| m.appearance.clone()))
            .collect();
        let cosmetics: Vec<Cosmetics> = slots
            .iter()
            .map(|slot| member(slot).map_or_else(Cosmetics::default, |m| m.cosmetics.clone()))
            .collect();
        self.handles = handles;
        self.tags = tags;
        self.cosmetics = cosmetics;
        if self.appearances != looks {
            self.appearances = looks;
            self.appearances_version += 1;
        }
    }

    /// The free casts this player spent (ADR 0114) as its ledger would
    /// hold them at `tick`: the client puts them on its rebuilt fighter,
    /// so the rules' own query ([`Arena::is_free_cast`]) and checks see a
    /// spent one as the server does.
    pub fn spent_free_casts(&self, tick: u64) -> Vec<arena_sim::procs::Entry> {
        self.free_spent
            .iter()
            .filter(|&&(_, _, ends)| ends > tick)
            .map(|&(spell, target, ends)| arena_sim::procs::Entry {
                mark: arena_sim::procs::Mark::FreeCast,
                spell,
                leaf: 0,
                caster: target,
                other: target,
                ticks: u32::try_from(ends - tick)
                    .unwrap_or(u32::MAX)
                    .min(arena_sim::data::ticks(arena_sim::data::MAX_TIME_MS)),
                amount: 0,
            })
            .collect()
    }

    /// The runtime's status line, as JSON for `onNetwork`.
    pub fn status_json(&self) -> String {
        let (phase, error) = match self.phase {
            Phase::Connecting => ("connecting", None),
            Phase::Waiting => ("waiting", None),
            Phase::Playing => ("playing", None),
            Phase::Finished => ("finished", None),
            Phase::Closed(code) => ("closed", Some(code)),
        };
        let number = |value: Option<f64>| value.map_or("null".into(), |v| format!("{v:.1}"));
        format!(
            r#"{{"phase":"{phase}","error":{},"seat":{},"spectator":{},"mapDiffers":{},"rttMs":{},"inputMs":{},"delayMs":{:.1},"snapshots":{},"underruns":{},"hashMismatches":{},"predictedTicks":{},"corrections":{},"lastCorrectionMm":{},"queued":{},"queuedMin":{},"pace":{:.3},"skippedInputs":{},"stepsPerSecond":{},"sentPerSecond":{},"tickRate":{},"countdownMs":{},"loading":{}}}"#,
            error.map_or("null".into(), |code| format!("\"{code:?}\"")),
            self.seat.map_or("null".into(), |seat| seat.to_string()),
            self.spectator,
            self.map_differs().unwrap_or(false),
            number(self.stats.rtt_ms),
            number(self.stats.input_ms),
            self.stats.delay_ms,
            self.stats.snapshots,
            self.stats.underruns,
            self.stats.hash_mismatches,
            self.stats.predicted_ticks,
            self.stats.corrections,
            self.stats
                .last_correction_mm
                .map_or("null".into(), |mm| mm.to_string()),
            number(self.stats.queued),
            self.stats
                .queued_min
                .map_or("null".into(), |min| min.to_string()),
            self.pace(),
            self.stats.skipped_inputs,
            self.stats.steps_per_second,
            self.stats.sent_per_second,
            number(self.tick_rate.measured()),
            // Time left before a counting-down match starts, as of the
            // newest snapshot (ADR 0061).
            self.countdown_ends
                .filter(|_| self.phase == Phase::Waiting)
                .map_or("null".into(), |ends| {
                    (((ends - self.newest_at) * 1000.0).max(0.0) as u64).to_string()
                }),
            // Who has the map, in the page's order of units, and how long
            // the match still waits for the rest (ADR 0201).
            self.loading
                .as_ref()
                .filter(|_| self.phase == Phase::Waiting)
                .map_or("null".into(), |(loaded, ends)| {
                    let loaded: Vec<bool> = self
                        .order
                        .iter()
                        .map(|&seat| loaded.get(seat).copied().unwrap_or(false))
                        .collect();
                    format!(
                        r#"{{"loaded":{loaded:?},"ms":{}}}"#,
                        ((ends - self.newest_at) * 1000.0).max(0.0) as u64
                    )
                }),
        )
    }
}

/// Exponential smoothing: a new sample moves the estimate an eighth of the way.
/// A gap between frames longer than this is a stall, not a slow frame rate.
const STALL_SECONDS: f64 = 0.1;

fn smooth(estimate: &mut Option<f64>, sample: f64) {
    *estimate = Some(estimate.map_or(sample, |value| value + (sample - value) / 8.0));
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

/// Whether an event starts or ends the local player's own cast bar. An
/// instant cast has none: its completion shows with what it did, on the
/// same tick, or its flash and sound would play twice.
fn own_cast_event(event: Shown) -> bool {
    match event {
        Shown::CastStarted { actor: 0, .. } | Shown::CastInterrupted { actor: 0, .. } => true,
        Shown::CastCompleted {
            actor: 0, spell, ..
        } => spell.spell().cast_ticks > 0,
        _ => false,
    }
}

/// The visual correction left after a reconcile: a large one snaps, unless
/// the predicted fighter is under a timed move (ADR 0106), whose start the
/// prediction learns a round trip late: that eases, so a knockback, pull,
/// charge, leap or dash slides into place rather than jumping. A teleport
/// leaves no move, so it snaps. A fighter standing on the floor or on a
/// block (ADR 0141) is drawn exactly at that height: a correction never
/// leaves it floating or sinking while the offset fades.
fn settle(offset: Vec3, predicted: Option<&Combatant>, grounded: bool) -> Vec3 {
    let moving = predicted.is_some_and(|fighter| fighter.motion.is_some());
    if offset.length() > CORRECTION_SNAP && !moving {
        Vec3::ZERO
    } else if grounded {
        Vec3::new(offset.x, 0.0, offset.z)
    } else {
        offset
    }
}

/// The local indices (as bits) of the fighters `events` teleported or
/// swapped (`Displaced` of kind `Teleport`, ADR 0106), by `local` from the
/// server's actor; a timed move eases instead.
fn teleported(events: &[TickEvent], local: impl Fn(usize) -> Option<usize>) -> u64 {
    events
        .iter()
        .filter_map(|event| match event.event {
            WireEvent::Displaced {
                target,
                kind: WireDisplacement::Teleport,
                ..
            } => local(usize::from(target)),
            _ => None,
        })
        .filter(|&index| index < 64)
        .fold(0, |bits, index| bits | (1 << index))
}

/// Takes the free casts the server told of, their units in local numbering
/// (one whose unit is gone is dropped).
fn told_free_casts(
    told: &mut Vec<(SpellId, usize, u64)>,
    local: impl Fn(usize) -> Option<usize>,
) -> Vec<(SpellId, usize, u64)> {
    std::mem::take(told)
        .into_iter()
        .filter_map(|(spell, target, ends)| Some((spell, local(target)?, ends)))
        .collect()
}

/// Keeps the free casts spent at `tick` in `kept` and forgets those whose
/// aura has ended.
fn note_free_casts(
    kept: &mut Vec<(SpellId, usize, u64)>,
    tick: u64,
    spent: Vec<(SpellId, usize, u64)>,
) {
    kept.retain(|&(_, _, ends)| ends > tick);
    kept.extend(spent);
    // A ledger holds no more (ADR 0114); the oldest go first.
    let excess = kept.len().saturating_sub(arena_sim::procs::MAX_ENTRIES);
    kept.drain(..excess);
}

/// The free casts (ADR 0114) the local player (local 0) spent in a tick,
/// as (spell, local target, the tick after the target's aura ends): the
/// server's ledger is in no snapshot. A `free_at_aura` spell the player cast
/// (seen by its teleport: Shadeslip, the only one) that left its cooldown
/// where it was was free, since a free cast neither waits for the
/// cooldown nor starts it (ADR 0114 amended 2026-12-16); it spent the free
/// cast at the unit bearing the player's aura (Shade Pact holds one at a
/// time). `before` is the player's fighter on the tick before: with none
/// (a gap, or the first snapshot) nothing is recorded, as the evidence is
/// not certain then. With it, a cast that kept the cooldown where it was
/// (ready, or cooling down: an ordinary cast could not have been made) was
/// free; an ordinary one restarts it from its full length.
fn free_casts_spent(
    tick: u64,
    events: &[TickEvent],
    fighters: &[Combatant],
    before: Option<&Combatant>,
    local: impl Fn(usize) -> Option<usize>,
) -> Vec<(SpellId, usize, u64)> {
    let mut spent = Vec::new();
    let Some(own) = fighters.first() else {
        return spent;
    };
    for event in events {
        let WireEvent::Displaced { actor, spell, .. } = event.event else {
            continue;
        };
        let spell = SpellId::from(spell);
        let Some(aura) = spell.spell().free_at_aura else {
            continue;
        };
        if local(usize::from(actor)) != Some(0) {
            continue;
        }
        let Some(before) = before else {
            continue;
        };
        if own.cooldown_remaining(spell) > before.cooldown_remaining(spell) {
            continue;
        }
        for (target, fighter) in fighters.iter().enumerate() {
            for held in fighter
                .auras
                .iter()
                .filter(|held| held.spell == aura && held.caster == 0)
            {
                // A tick to spare: the server marks it as the cast
                // resolves, before this tick's count down.
                spent.push((spell, target, tick + u64::from(held.remaining_ticks) + 1));
            }
        }
    }
    spent
}

/// Whether `events` teleported the local player (local 0, by `local` from
/// the server's actor) with a spell that turns it toward its target
/// (Shadeslip, ADR 0106).
fn turned_own(events: &[TickEvent], local: impl Fn(usize) -> Option<usize>) -> bool {
    events.iter().any(|event| match event.event {
        WireEvent::Displaced {
            target,
            spell,
            kind: WireDisplacement::Teleport,
            ..
        } => local(usize::from(target)) == Some(0) && SpellId::from(spell).teleport_faces_target(),
        _ => false,
    })
}

/// How a match's summon places map to local ones (ADR 0110): the players
/// come first in the local order; a summon keeps its place while the
/// player's team is even on the server, else swaps with its pair's, so
/// its local parity is still its team's (a gone summon pads the roster to
/// an even count then).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SummonPlaces {
    seats: usize,
    /// The server's roster length.
    len: usize,
    flip: bool,
}

impl SummonPlaces {
    pub(crate) fn new(order: &[usize], len: usize) -> Self {
        let seats = order.len();
        let flip = order.first().is_some_and(|&seat| seat % 2 == 1);
        Self { seats, len, flip }
    }

    /// The server's actor at the local place `local`: a player by the
    /// order, a summon by its place (ADR 0111); `None` past the roster or
    /// for a pad.
    pub(crate) fn server(&self, order: &[usize], local: usize) -> Option<usize> {
        if local < self.seats {
            return order.get(local).copied();
        }
        let server = if self.flip { local ^ 1 } else { local };
        (server >= self.seats && server < self.len).then_some(server)
    }

    /// The local number of the server's actor `server`.
    pub(crate) fn local(&self, order: &[usize], server: usize) -> Option<usize> {
        if server < self.seats {
            order.iter().position(|&actor| actor == server)
        } else if server < self.len {
            Some(if self.flip { server ^ 1 } else { server })
        } else {
            None
        }
    }

    /// The server's actor at each local place; `None` for a pad.
    pub(crate) fn server_order(&self, order: &[usize]) -> Vec<Option<usize>> {
        let extra = self.len.saturating_sub(self.seats);
        let local_len = if self.flip {
            self.seats + extra.next_multiple_of(2)
        } else {
            self.len
        };
        order
            .iter()
            .map(|&actor| Some(actor))
            .chain((self.seats..local_len).map(|place| {
                let server = if self.flip { place ^ 1 } else { place };
                (server < self.len).then_some(server)
            }))
            .collect()
    }

    /// Fills the pads `server_order` left (default fighters) with a gone
    /// summon of the place's team, as the rules pad a roster.
    pub(crate) fn pad(&self, fighters: &mut [Combatant]) {
        let Some(model) = fighters.iter().find_map(|fighter| fighter.unit) else {
            return;
        };
        for place in self.seats..fighters.len() {
            if fighters[place].unit.is_none() {
                let owner = place % 2;
                let mut gone = Combatant::summoned(
                    model.kind,
                    owner,
                    fighters[owner].class,
                    (arena_sim::arena::Position { x: 0, z: 0 }, 0),
                    model.born,
                );
                gone.health = 0;
                fighters[place] = gone;
            }
        }
    }
}

/// Renames a summon's owner, order and focus (ADR 0110) by `local` from
/// the server's actors.
fn remap_unit(fighter: &mut Combatant, local: impl Fn(usize) -> Option<usize>) {
    use arena_sim::summons::Order;
    let Some(unit) = fighter.unit.as_mut() else {
        return;
    };
    unit.owner = local(unit.owner).unwrap_or(unit.owner);
    unit.order = match unit.order {
        Order::Free => Order::Free,
        Order::Attack { target } => Order::Attack {
            target: local(target).unwrap_or(target),
        },
        Order::Guard { ally } => Order::Guard {
            ally: local(ally).unwrap_or(ally),
        },
        Order::Hold { target } => Order::Hold {
            target: local(target).unwrap_or(target),
        },
    };
    unit.focus = unit.focus.and_then(local);
}

/// How many players lead a match snapshot's fighters (ADR 0110).
fn seats_of(fighters: &[FighterState]) -> usize {
    fighters
        .iter()
        .take_while(|fighter| fighter.unit.is_none())
        .count()
}

/// Renames the unit a charge follows (ADR 0106) by `local` from the
/// server's actor, as auras and zones are.
fn remap_motion(fighter: &mut Combatant, local: impl Fn(usize) -> Option<usize>) {
    if let Some(motion) = fighter.motion.as_mut()
        && let arena_sim::forced::MotionGoal::Unit { actor, .. } = &mut motion.goal
    {
        *actor = local(*actor).unwrap_or(*actor);
    }
}

fn place(fighter: &Combatant) -> Vec3 {
    Vec3::new(
        fighter.position.x as f32 / 1000.0,
        fighter.height as f32 / 1000.0,
        fighter.position.z as f32 / 1000.0,
    )
}

#[cfg(test)]
mod tests;
