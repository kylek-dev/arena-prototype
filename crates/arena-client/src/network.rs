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

mod events;
mod hub_world;
mod page;
pub(crate) mod receive;
mod seats;
mod sending;
mod view;

use std::collections::{HashMap, VecDeque};

use arena_protocol::prediction::{InterpDelay, Pacer, Predictor, TickRate};
use arena_protocol::{
    ClientMessage, Cosmetics, ErrorCode, FighterScore, FighterState, Handle, Member, ServerMessage,
    Snapshot, Tags, WireAppearance, WireEvent,
};
use arena_sim::arena::{Combatant, MAX_ROUND_TICKS, Rejection, RoundResult, Slot};
use arena_sim::map::Layout;
use arena_sim::spells::SpellId;
use bevy::math::Vec3;

/// Snapshots kept for interpolation (a little over two seconds).
const BUFFER: usize = 72;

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

    /// The connection it last heard from.
    pub fn generation(&self) -> Option<u32> {
        self.greeted
    }

    /// Whether the server's world or match is there to be drawn.
    pub fn stands(&self) -> bool {
        self.hub || !self.snapshots.is_empty()
    }

    /// Whether the server has said who is there and how they look. A match
    /// in which nobody chose a look says nothing of looks; a hub always does.
    pub fn peopled(&self) -> bool {
        !self.snapshots.is_empty() && !(self.hub && self.appearances.is_empty())
    }

    /// Whether this connection is in a hub world (ADR 0057).
    pub fn is_hub(&self) -> bool {
        self.hub
    }
}

/// Exponential smoothing: a new sample moves the estimate an eighth of the way.
/// A gap between frames longer than this is a stall, not a slow frame rate.
const STALL_SECONDS: f64 = 0.1;

fn smooth(estimate: &mut Option<f64>, sample: f64) {
    *estimate = Some(estimate.map_or(sample, |value| value + (sample - value) / 8.0));
}

#[cfg(test)]
mod tests;
pub use events::Shown;
use events::{free_casts_spent, note_free_casts, teleported, told_free_casts, turned_own};
pub use page::{cosmetics_json, handles_json, tags_json};
pub(crate) use seats::SummonPlaces;
pub use seats::seat_order;
#[cfg(test)]
pub use seats::world_order;
use seats::{remap_motion, remap_unit, seats_of};
use view::{place, settle};
