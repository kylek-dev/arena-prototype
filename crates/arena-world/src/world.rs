//! Hub worlds on the world server ([ADR 0057](../../../docs/decisions/0057-hub-on-the-world-server.md)):
//! a long-lived `arena_sim::Arena` under the hub rules, which players join
//! and leave with `Role::Hub` tickets. Pure state like [`crate::session`]:
//! no sockets or clocks; the world task feeds it commands and ticks and
//! delivers what it returns.
//!
//! Each connected player gets every tick's snapshot (with the world's
//! roster) and the `Member` relay of who holds each fighter id. Blocks from
//! the front door hide players from each other both ways: each sees the
//! other's slot as vacant, never their member entry, and no event about
//! them, and neither can aim a spell at the other.

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use arena_protocol::{
    Cosmetics, ErrorCode, FighterState, InputFrame, Member, PROTOCOL_VERSION, RULES_VERSION,
    ServerMessage, Snapshot, Tags, TickEvent, Welcome, WireAppearance, WireEvent, WireOrder,
    WireSlot,
};
use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::{
    ActorInput, Arena, ArenaEvent, CastAction, HUB_PLAYER_CAP, Slot, vacant_fighter,
};
use arena_sim::stats::StatPoints;

use crate::metrics::Metrics;
use crate::session::ConnId;
use crate::session::{FOLD_AFTER, MAX_BACKLOG, Out, apply_frame};

pub use arena_sim::hub::plaza_digest;

/// Blocked pairs of the door's player ids, smaller first, shared by every
/// world on the server.
pub type BlockSet = Arc<BTreeSet<(u64, u64)>>;

/// The player ids the front door has placed (in any world): once the door
/// has said, nobody else may be in a world. `None` until a first report.
pub type Allowed = Option<Arc<std::collections::HashSet<u64>>>;

/// The canonical form of a block list.
pub fn block_set(pairs: impl IntoIterator<Item = (u64, u64)>) -> BlockSet {
    Arc::new(
        pairs
            .into_iter()
            .filter(|(a, b)| a != b)
            .map(|(a, b)| pair(a, b))
            .collect(),
    )
}

/// World limits, in ticks where they are durations.
#[derive(Clone, Copy, Debug)]
pub struct WorldLimits {
    /// Inputs held per player between ticks; the oldest is dropped beyond it.
    pub queue: usize,
    /// A player whose connection went away keeps their place this long, so
    /// a reconnect with the same ticket finds them where they stood.
    pub grace: u64,
    /// A world nobody has been in for this long ends (it is disposable: the
    /// next ticket for it starts a fresh one).
    pub idle: u64,
    /// Snapshots per full one on a connection: the rest go as deltas
    /// against the one before (1 sends every snapshot in full).
    pub keyframe_every: u32,
    /// Ticks after a class change before the next one applies (ADR 0128):
    /// a choice sent sooner waits for it, the latest one winning.
    pub class_cooldown: u64,
    /// Ticks after a look change before the next one is relayed (ADR 0057
    /// amended 2026-12-17): a look sent sooner waits for it, the latest one
    /// winning, so a client cannot make the world relay its look every tick.
    pub look_cooldown: u64,
    /// Ticks after a build change before the next one applies (ADR 0164):
    /// a build sent sooner waits for it, the latest one winning.
    pub stats_cooldown: u64,
}
impl Default for WorldLimits {
    fn default() -> Self {
        Self {
            queue: 32,
            grace: 10 * TICKS_PER_SECOND,
            idle: 60 * TICKS_PER_SECOND,
            keyframe_every: KEYFRAME_EVERY,
            class_cooldown: CLASS_COOLDOWN,
            look_cooldown: LOOK_COOLDOWN,
            stats_cooldown: STATS_COOLDOWN,
        }
    }
}

/// What a world tells the front door's instance directory.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorldReport {
    /// The world's instance id (the hub tickets' `match_id`), hex.
    pub instance: String,
    /// The door's player ids of everyone in the world (connected or within
    /// their grace).
    pub players: Vec<u64>,
    pub capacity: usize,
}

struct Player {
    /// The ticket's player id: the door's id for this person.
    id: u64,
    slot: usize,
    member: Member,
    conn: Option<ConnId>,
    absent_since: Option<u64>,
    last_seq: Option<u32>,
    ack: u32,
    max_view_tick: u64,
    pending: VecDeque<InputFrame>,
    over_backlog_since: Option<u64>,
    /// The door no longer stands behind them: they leave at the next tick.
    evicted: bool,
    /// The last snapshot sent on this connection (what the client has), for
    /// the next delta; `None` sends the next one in full.
    sent: Option<Snapshot>,
    /// Ticks until the next full snapshot (at least one a second).
    keyframe_in: u32,
    /// The world clock of their last class change (ADR 0128), if any.
    class_changed_at: Option<u64>,
    /// A class chosen within the cooldown, applied once it is over.
    class_waiting: Option<arena_sim::classes::Class>,
    /// The world clock of their last build change (ADR 0164), if any.
    stats_changed_at: Option<u64>,
    /// A build chosen within the cooldown, applied once it is over.
    stats_waiting: Option<StatPoints>,
    /// The world clock of their last look change (ADR 0057 amended
    /// 2026-12-17), if any.
    look_changed_at: Option<u64>,
    /// A look sent within the cooldown, relayed once it is over.
    look_waiting: Option<WireAppearance>,
    /// The world clock of their last cosmetics change (ADR 0151), if any.
    style_changed_at: Option<u64>,
    /// Cosmetics sent within the cooldown, relayed once it is over.
    style_waiting: Option<Cosmetics>,
}

/// Ticks between a hub player's class changes (ADR 0128): one second.
pub const CLASS_COOLDOWN: u64 = TICKS_PER_SECOND;

/// Ticks between a hub player's build changes (ADR 0164): one second.
pub const STATS_COOLDOWN: u64 = TICKS_PER_SECOND;

/// Ticks between the relays of a hub player's look changes (ADR 0057
/// amended 2026-12-17): one second. The player sees their own change at
/// once; everyone else at most once a second, the latest look winning.
pub const LOOK_COOLDOWN: u64 = TICKS_PER_SECOND;

/// Ticks between full snapshots for a connection: deltas in between.
pub const KEYFRAME_EVERY: u32 = arena_sim::TICKS_PER_SECOND as u32;

pub struct World {
    instance: u64,
    arena: Arena,
    players: Vec<Player>,
    blocks: BlockSet,
    allowed: Allowed,
    /// Events from between ticks (casts ended by a block), sent with the
    /// next tick's.
    pending_events: Vec<ArenaEvent>,
    clock: u64,
    empty_since: Option<u64>,
    ended: bool,
    map: u64,
    limits: WorldLimits,
    metrics: Arc<Metrics>,
}

fn pair(a: u64, b: u64) -> (u64, u64) {
    (a.min(b), a.max(b))
}

impl World {
    /// A fresh world, starting with the server's latest block list so a
    /// blocked pair never sees each other even before the next report.
    pub fn new(
        instance: u64,
        blocks: BlockSet,
        allowed: Allowed,
        limits: WorldLimits,
        metrics: Arc<Metrics>,
    ) -> Self {
        Self {
            instance,
            arena: Arena::hub(),
            players: Vec::new(),
            blocks,
            allowed,
            pending_events: Vec::new(),
            clock: 0,
            empty_since: Some(0),
            ended: false,
            map: plaza_digest(),
            limits,
            metrics,
        }
    }

    /// Sets the seed critical strikes roll from (ADR 0098, ADR 0164): random
    /// on a server and never sent, so no client can foretell them.
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.arena.set_seed(seed);
        self
    }

    pub fn arena(&self) -> &Arena {
        &self.arena
    }

    pub fn is_ended(&self) -> bool {
        self.ended
    }

    /// Players in the world, connected or within their grace.
    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    pub fn report(&self) -> WorldReport {
        WorldReport {
            instance: format!("{:016x}", self.instance),
            players: self.players.iter().map(|player| player.id).collect(),
            capacity: HUB_PLAYER_CAP,
        }
    }

    /// Connections currently attached.
    pub fn connections(&self) -> impl Iterator<Item = ConnId> + '_ {
        self.players.iter().filter_map(|player| player.conn)
    }

    fn blocked(&self, a: u64, b: u64) -> bool {
        a != b && self.blocks.contains(&pair(a, b))
    }

    /// Slots of the players `viewer` must not see: those blocked either
    /// way, and their pets (ADR 0110 amended).
    fn hidden_from(&self, viewer: u64) -> Vec<usize> {
        let owners: Vec<usize> = self
            .players
            .iter()
            .filter(|other| self.blocked(viewer, other.id))
            .map(|other| other.slot)
            .collect();
        if owners.is_empty() {
            return owners;
        }
        let pets = self
            .arena
            .fighters()
            .iter()
            .enumerate()
            .filter(|(slot, fighter)| {
                self.arena.slots()[*slot].occupant == arena_sim::arena::Occupant::Summon
                    && fighter
                        .unit
                        .is_some_and(|unit| owners.contains(&unit.owner))
            });
        let pets: Vec<usize> = pets.map(|(slot, _)| slot).collect();
        owners.into_iter().chain(pets).collect()
    }

    /// Slots player `index` is not shown this tick: those blocked either way.
    /// Everyone else in the world is shown, however far away (a world holds
    /// at most `HUB_PLAYER_CAP` players, which bounds the cost).
    fn unseen_by(&self, index: usize) -> Vec<usize> {
        self.hidden_from(self.players[index].id)
    }

    /// The connection could not take a frame: its next snapshot is full.
    pub fn resend_full(&mut self, conn: ConnId) {
        if let Some(player) = self.players.iter_mut().find(|p| p.conn == Some(conn)) {
            player.sent = None;
        }
    }

    /// `snapshot` for player `index`: a delta against the last one sent when
    /// there is one, it is not keyframe time and the delta is smaller;
    /// otherwise in full. Remembers it as sent.
    fn framed(&mut self, index: usize, snapshot: Snapshot) -> ServerMessage {
        let player = &mut self.players[index];
        let delta = match &player.sent {
            Some(base) if player.keyframe_in > 0 => {
                arena_protocol::delta::SnapshotDelta::from_pair(base, &snapshot)
                    .map(|(delta, _)| (base.tick, delta.encode()))
            }
            _ => None,
        };
        let full_len = arena_protocol::delta::full_snapshot_encoded_len(&snapshot);
        let message = match delta {
            Some((base, body)) if body.len() < full_len => {
                player.keyframe_in -= 1;
                Metrics::add(&self.metrics.world_deltas, 1);
                ServerMessage::WorldDelta(Box::new(arena_protocol::WorldDelta { base, body }))
            }
            _ => {
                player.keyframe_in = self.limits.keyframe_every.saturating_sub(1);
                ServerMessage::Snapshot(snapshot.clone())
            }
        };
        player.sent = Some(snapshot);
        message
    }

    /// A ticket-verified hub connection for `player` arrives. A player
    /// already in the world (a reconnect, or a second tab) takes their place
    /// back and the older connection is told it was replaced; anyone else
    /// joins in a free slot, or is turned away when the world is full.
    pub fn attach(
        &mut self,
        player: u64,
        conn: ConnId,
        handle: Option<arena_protocol::Handle>,
        tags: Tags,
        appearance: Option<WireAppearance>,
        class: Option<arena_sim::classes::Class>,
    ) -> Vec<Out> {
        self.attach_styled(player, conn, handle, tags, appearance, class, None, None)
    }

    /// [`Self::attach`] with the ticket's cosmetics (ADR 0151): a
    /// newcomer's `Member` carries them, and a player taking their place
    /// back shows the ones the newer ticket signed, as a look change
    /// (`None` keeps those shown). `stats` is the build of its `Hello` (ADR
    /// 0164), within the budget: `None` gives a newcomer the default build
    /// and leaves a player taking their place back the one they have.
    #[allow(clippy::too_many_arguments)]
    pub fn attach_styled(
        &mut self,
        player: u64,
        conn: ConnId,
        handle: Option<arena_protocol::Handle>,
        tags: Tags,
        appearance: Option<WireAppearance>,
        class: Option<arena_sim::classes::Class>,
        stats: Option<StatPoints>,
        cosmetics: Option<Cosmetics>,
    ) -> Vec<Out> {
        // Valid by the ticket's check; never shown otherwise.
        let cosmetics = cosmetics.filter(Cosmetics::is_valid);
        if self.ended {
            return vec![Out::Close {
                conn,
                error: Some(ErrorCode::ServerShutdown),
            }];
        }
        // A ticket the door no longer stands behind (the player left the
        // hub, took a match, or the door forgot them) lets nobody in.
        if self
            .allowed
            .as_ref()
            .is_some_and(|allowed| !allowed.contains(&player))
        {
            return vec![Out::Close {
                conn,
                error: Some(ErrorCode::BadTicket),
            }];
        }
        let mut out = Vec::new();
        let index = match self.players.iter().position(|p| p.id == player) {
            Some(index) => {
                let existing = &mut self.players[index];
                if let Some(old) = existing.conn.replace(conn)
                    && old != conn
                {
                    out.push(Out::Close {
                        conn: old,
                        error: Some(ErrorCode::Replaced),
                    });
                }
                existing.absent_since = None;
                existing.sent = None;
                existing.last_seq = None;
                existing.ack = 0;
                existing.pending.clear();
                existing.over_backlog_since = None;
                // A different class from the new connection is a change
                // like any other: it waits out the cooldown.
                if let Some(class) = class {
                    self.choose_class(index, class);
                }
                // So is a different build (ADR 0164).
                if let Some(stats) = stats {
                    self.choose_stats(index, stats);
                }
                // So is a different look (a reload after changing it): the
                // new connection hears every member, its own included,
                // after its `Welcome` below.
                if let Some(look) = appearance {
                    out.extend(self.choose_look(index, look, Some(conn)));
                }
                // And so are other cosmetics (ADR 0151).
                if let Some(cosmetics) = cosmetics {
                    out.extend(self.choose_style(index, cosmetics, Some(conn)));
                }
                index
            }
            None => {
                // Players come first: a roster full of pets frees one's
                // slot (ADR 0110 amended); what that ends goes out with the
                // next tick's events.
                let Some((slot, freed)) = self.arena.arrive() else {
                    return vec![Out::Close {
                        conn,
                        error: Some(ErrorCode::MatchFull),
                    }];
                };
                self.pending_events.extend(freed);
                let member = Member {
                    id: self.arena.slots()[slot].id,
                    handle,
                    tags,
                    appearance,
                    cosmetics: cosmetics.unwrap_or_default(),
                };
                self.players.push(Player {
                    id: player,
                    slot,
                    member: member.clone(),
                    conn: Some(conn),
                    absent_since: None,
                    last_seq: None,
                    ack: 0,
                    max_view_tick: 0,
                    pending: VecDeque::new(),
                    over_backlog_since: None,
                    evicted: false,
                    sent: None,
                    keyframe_in: 0,
                    class_changed_at: None,
                    class_waiting: None,
                    stats_changed_at: None,
                    stats_waiting: None,
                    look_changed_at: None,
                    look_waiting: None,
                    style_changed_at: None,
                    style_waiting: None,
                });
                // An arrival joins as the class it chose (ADR 0128), or
                // the player default when it names none (slice 4.1), seen
                // so from its first snapshot.
                self.arena.change_class(
                    slot,
                    class.unwrap_or(arena_sim::classes::Class::PLAYER_DEFAULT),
                );
                // With the build it chose, or the default one (ADR 0164).
                self.arena
                    .set_stats(slot, stats.unwrap_or_else(StatPoints::default_build));
                self.empty_since = None;
                // Everyone who may see the newcomer hears who they are
                // before the snapshot that first shows them.
                for other in &self.players {
                    if other.id != player
                        && !self.blocked(other.id, player)
                        && let Some(to) = other.conn
                    {
                        out.push(Out::Send {
                            conn: to,
                            message: ServerMessage::Member(Box::new(member.clone())),
                        });
                    }
                }
                self.players.len() - 1
            }
        };
        let slot = self.players[index].slot;
        out.push(Out::Send {
            conn,
            message: ServerMessage::Welcome(Welcome {
                protocol: PROTOCOL_VERSION,
                actor: slot as u8,
                team_size: 0,
                tick: self.arena.tick(),
                tick_rate: TICKS_PER_SECOND as u8,
                round_ticks: self.arena.max_round_ticks(),
                preparation_ticks: self.arena.preparation_ticks(),
                rules: RULES_VERSION,
                data: arena_protocol::data_version(),
                map: self.map,
                spectator: false,
                hub: true,
            }),
        });
        let hidden = self.unseen_by(index);
        // A page that was away cannot have seen its free casts spent (ADR
        // 0114 amended), as in a match.
        if let Some(message) =
            ServerMessage::free_casts_spent(&self.arena.fighters()[slot], &hidden)
        {
            out.push(Out::Send { conn, message });
        }
        for other in &self.players {
            if !self.blocked(player, other.id) {
                out.push(Out::Send {
                    conn,
                    message: ServerMessage::Member(Box::new(other.member.clone())),
                });
            }
        }
        let world = self.capture();
        if let Some(snapshot) = self.view_for(index, &world, &hidden) {
            self.players[index].sent = None;
            let message = self.framed(index, snapshot);
            out.push(Out::Send { conn, message });
        }
        out
    }

    /// The connection went away. Ignored unless it is still the player's;
    /// they stay in the world for [`WorldLimits::grace`].
    pub fn detach(&mut self, conn: ConnId) {
        if let Some(player) = self.players.iter_mut().find(|p| p.conn == Some(conn)) {
            player.conn = None;
            player.pending.clear();
            player.absent_since = Some(self.clock);
        }
    }

    /// Queues an input for the next tick. Inputs from a replaced
    /// connection, and repeated or regressed sequence numbers, are dropped.
    pub fn receive(&mut self, conn: ConnId, frame: InputFrame) {
        let Some(player) = self.players.iter_mut().find(|p| p.conn == Some(conn)) else {
            return;
        };
        if player.last_seq.is_some_and(|last| frame.seq <= last) {
            Metrics::add(&self.metrics.inputs_stale, 1);
            return;
        }
        player.last_seq = Some(frame.seq);
        player.pending.push_back(frame);
        Metrics::add(&self.metrics.inputs, 1);
        if player.pending.len() > self.limits.queue {
            player.pending.pop_front();
            Metrics::add(&self.metrics.inputs_overflow, 1);
        }
    }

    /// The connection's player changes class (ADR 0128): their fighter
    /// starts over as `class` where they stand ([`Arena::change_class`]),
    /// seen by everyone from the next tick's snapshot; the events it causes
    /// (anchors closing) go out with that tick's. Ignored for a replaced
    /// connection, a class no seat may play or the class already played.
    /// The caller checks the door would offer it.
    /// A change within [`WorldLimits::class_cooldown`] of the last one
    /// waits until it is over (the latest choice winning).
    pub fn set_class(&mut self, conn: ConnId, class: arena_sim::classes::Class) {
        let Some(index) = self.players.iter().position(|p| p.conn == Some(conn)) else {
            return;
        };
        self.choose_class(index, class);
    }

    /// Player `index` chose `class`: it applies now, or waits out the
    /// cooldown of their last change.
    fn choose_class(&mut self, index: usize, class: arena_sim::classes::Class) {
        let clock = self.clock;
        let cooldown = self.limits.class_cooldown;
        let player = &mut self.players[index];
        if player
            .class_changed_at
            .is_some_and(|at| clock.saturating_sub(at) < cooldown)
        {
            player.class_waiting = Some(class);
            return;
        }
        player.class_waiting = None;
        let build = self.arena.fighters()[player.slot].stats;
        if let Some(events) = self.arena.change_class(player.slot, class) {
            // The fresh fighter has no points: the build stays the player's
            // until they send another (ADR 0164).
            self.arena.set_stats(player.slot, build);
            player.class_changed_at = Some(clock);
            self.pending_events.extend(events);
        }
    }

    /// The connection's player changes build (ADR 0164): their fighter
    /// plays on with `stats`, seen by everyone from the next snapshot. A
    /// change within [`WorldLimits::stats_cooldown`] of the last one waits
    /// until it is over (the latest choice winning). Ignored for a replaced
    /// connection, a build over the budget or the build already played.
    pub fn set_stats(&mut self, conn: ConnId, stats: StatPoints) {
        let Some(index) = self.players.iter().position(|p| p.conn == Some(conn)) else {
            return;
        };
        self.choose_stats(index, stats);
    }

    /// Player `index` chose the build `stats`: it applies now, or waits out
    /// the cooldown of their last change.
    fn choose_stats(&mut self, index: usize, stats: StatPoints) {
        if !stats.is_valid() {
            return;
        }
        let clock = self.clock;
        let cooldown = self.limits.stats_cooldown;
        let player = &mut self.players[index];
        if self.arena.fighters()[player.slot].stats == stats {
            player.stats_waiting = None;
            return;
        }
        if player
            .stats_changed_at
            .is_some_and(|at| clock.saturating_sub(at) < cooldown)
        {
            player.stats_waiting = Some(stats);
            return;
        }
        player.stats_waiting = None;
        if self.arena.set_stats(player.slot, stats) {
            player.stats_changed_at = Some(clock);
        }
    }

    /// The connection's player changed their look (ADR 0057 amended
    /// 2026-12-17): their `Member` entry takes it and everyone who may see
    /// them (they too) hears it as a fresh `Member` at once, or once
    /// [`WorldLimits::look_cooldown`] since their last change is over (the
    /// latest look winning; the tick relays it). Ignored for a replaced
    /// connection or the look already shown. The decoder checked the look
    /// as it checks `Hello.appearance`.
    pub fn set_look(&mut self, conn: ConnId, look: WireAppearance) -> Vec<Out> {
        let Some(index) = self.players.iter().position(|p| p.conn == Some(conn)) else {
            return Vec::new();
        };
        self.choose_look(index, look, None)
    }

    /// Player `index` chose `look`: relayed now (to everyone who may see
    /// them but `skip`), or once the cooldown of their last change is over.
    fn choose_look(
        &mut self,
        index: usize,
        look: WireAppearance,
        skip: Option<ConnId>,
    ) -> Vec<Out> {
        let clock = self.clock;
        let cooldown = self.limits.look_cooldown;
        let player = &mut self.players[index];
        if player.member.appearance.as_ref() == Some(&look) {
            player.look_waiting = None;
            return Vec::new();
        }
        if player
            .look_changed_at
            .is_some_and(|at| clock.saturating_sub(at) < cooldown)
        {
            player.look_waiting = Some(look);
            return Vec::new();
        }
        player.look_waiting = None;
        player.look_changed_at = Some(clock);
        player.member.appearance = Some(look);
        let (id, member) = (player.id, player.member.clone());
        self.players
            .iter()
            .filter(|other| !self.blocked(other.id, id))
            .filter_map(|other| other.conn)
            .filter(|&to| Some(to) != skip)
            .map(|to| Out::Send {
                conn: to,
                message: ServerMessage::Member(Box::new(member.clone())),
            })
            .collect()
    }

    /// Looks whose cooldown is over are relayed (before the tick's
    /// snapshots, so the `Member` arrives first), and cosmetics likewise.
    fn relay_waiting_looks(&mut self, out: &mut Vec<Out>) {
        for index in 0..self.players.len() {
            if let Some(look) = self.players[index].look_waiting.take() {
                out.extend(self.choose_look(index, look, None));
            }
            if let Some(cosmetics) = self.players[index].style_waiting.take() {
                out.extend(self.choose_style(index, cosmetics, None));
            }
        }
    }

    /// The connection's player's cosmetics changed (ADR 0151; from a fresh
    /// ticket the connection verified for this world and player): their
    /// `Member` entry takes them and everyone who may see them hears it at
    /// once, or once the look cooldown since their last change is over
    /// (the latest winning), as a look change. Ignored for a replaced
    /// connection or the cosmetics already shown.
    pub fn restyle(&mut self, conn: ConnId, cosmetics: Cosmetics) -> Vec<Out> {
        let Some(index) = self.players.iter().position(|p| p.conn == Some(conn)) else {
            return Vec::new();
        };
        if !cosmetics.is_valid() {
            return Vec::new();
        }
        self.choose_style(index, cosmetics, None)
    }

    /// Player `index` shows `cosmetics`: relayed now (to everyone who may
    /// see them but `skip`), or once the cooldown of their last change is
    /// over.
    fn choose_style(
        &mut self,
        index: usize,
        cosmetics: Cosmetics,
        skip: Option<ConnId>,
    ) -> Vec<Out> {
        let clock = self.clock;
        let cooldown = self.limits.look_cooldown;
        let player = &mut self.players[index];
        if player.member.cosmetics == cosmetics {
            player.style_waiting = None;
            return Vec::new();
        }
        if player
            .style_changed_at
            .is_some_and(|at| clock.saturating_sub(at) < cooldown)
        {
            player.style_waiting = Some(cosmetics);
            return Vec::new();
        }
        player.style_waiting = None;
        player.style_changed_at = Some(clock);
        player.member.cosmetics = cosmetics;
        let (id, member) = (player.id, player.member.clone());
        self.players
            .iter()
            .filter(|other| !self.blocked(other.id, id))
            .filter_map(|other| other.conn)
            .filter(|&to| Some(to) != skip)
            .map(|to| Out::Send {
                conn: to,
                message: ServerMessage::Member(Box::new(member.clone())),
            })
            .collect()
    }

    /// Class and build choices whose cooldown is over apply (before the
    /// tick's inputs).
    fn apply_waiting_choices(&mut self) {
        for index in 0..self.players.len() {
            if let Some(class) = self.players[index].class_waiting {
                self.choose_class(index, class);
            }
            if let Some(stats) = self.players[index].stats_waiting {
                self.choose_stats(index, stats);
            }
        }
    }

    /// The door's latest list of placed players: anyone in this world it no
    /// longer lists leaves at the next tick (their connection is closed
    /// with `MatchOver`; others hear `MemberLeft`).
    pub fn set_allowed(&mut self, allowed: Allowed) -> Vec<Out> {
        self.allowed = allowed;
        let mut out = Vec::new();
        let Some(allowed) = self.allowed.clone() else {
            return out;
        };
        for player in &mut self.players {
            if !allowed.contains(&player.id) {
                if let Some(conn) = player.conn.take() {
                    out.push(Out::Close {
                        conn,
                        error: Some(ErrorCode::MatchOver),
                    });
                }
                // Gone at the next tick, as when a grace runs out.
                player.evicted = true;
                player.pending.clear();
            }
        }
        out
    }

    /// The front door's current blocked pairs (see [`block_set`]). Players
    /// who are now blocked from each other stop seeing each other at once
    /// (`MemberLeft`) and anything one had aimed at the other ends; those
    /// unblocked see each other again (`Member`).
    pub fn set_blocks(&mut self, next: BlockSet) -> Vec<Out> {
        let mut out = Vec::new();
        for a in &self.players {
            for b in &self.players {
                let key = pair(a.id, b.id);
                if a.id != b.id && !self.blocks.contains(&key) && next.contains(&key) {
                    self.pending_events
                        .extend(self.arena.drop_aims(a.slot, b.slot));
                }
            }
        }
        for a in &self.players {
            for b in &self.players {
                if a.id == b.id {
                    continue;
                }
                let key = pair(a.id, b.id);
                let (was, now) = (self.blocks.contains(&key), next.contains(&key));
                let Some(to) = a.conn else { continue };
                let message = match (was, now) {
                    (false, true) => ServerMessage::MemberLeft { id: b.member.id },
                    (true, false) => ServerMessage::Member(Box::new(b.member.clone())),
                    _ => continue,
                };
                out.push(Out::Send { conn: to, message });
            }
        }
        self.blocks = next;
        out
    }

    /// The server is stopping: tell every connection and end.
    pub fn shut_down(&mut self) -> Vec<Out> {
        self.ended = true;
        self.players
            .iter_mut()
            .filter_map(|player| player.conn.take())
            .map(|conn| Out::Close {
                conn,
                error: Some(ErrorCode::ServerShutdown),
            })
            .collect()
    }

    /// One tick: players whose grace ran out leave, everyone's next input
    /// applies, the rules advance, and each connected player gets the
    /// snapshot they may see. A world empty for [`WorldLimits::idle`] ends.
    pub fn tick(&mut self) -> Vec<Out> {
        let mut out = Vec::new();
        if self.ended {
            return out;
        }
        self.clock += 1;
        self.apply_waiting_choices();
        self.relay_waiting_looks(&mut out);
        let mut events = std::mem::take(&mut self.pending_events);
        events.extend(self.leave_the_departed(&mut out));
        if self.players.is_empty() {
            let since = *self.empty_since.get_or_insert(self.clock);
            if self.clock - since >= self.limits.idle {
                self.ended = true;
                return out;
            }
        }

        let post_tick = self.arena.tick().saturating_add(1);
        let clock = self.clock;
        let count = self.arena.fighters().len();
        let mut inputs = vec![ActorInput::default(); count];
        let mut folded = 0u64;
        let mut starved = 0u64;
        let mut refused = Vec::new();
        for index in 0..self.players.len() {
            let hidden = self.hidden_from(self.players[index].id);
            let player = &mut self.players[index];
            let slot = &mut inputs[player.slot];
            if let Some(frame) = player.pending.pop_front() {
                apply_frame(
                    &mut player.ack,
                    &mut player.max_view_tick,
                    slot,
                    frame,
                    post_tick,
                );
            } else if player.conn.is_some() {
                starved += 1;
            }
            if player.pending.len() > MAX_BACKLOG {
                let since = *player.over_backlog_since.get_or_insert(clock);
                if clock - since >= FOLD_AFTER {
                    while player.pending.len() > MAX_BACKLOG {
                        let frame = player.pending.pop_front().expect("over the backlog");
                        apply_frame(
                            &mut player.ack,
                            &mut player.max_view_tick,
                            slot,
                            frame,
                            post_tick,
                        );
                        folded += 1;
                    }
                    player.over_backlog_since = None;
                }
            } else {
                player.over_backlog_since = None;
            }
            // Nobody aims at someone they cannot see, by a cast or the
            // attack input (ADR 0125); they are told what aiming at an
            // empty slot tells them.
            let aimed = match slot.action {
                Some(CastAction::Cast {
                    target: Some(target),
                    ..
                })
                | Some(CastAction::Attack { target }) => Some(target),
                _ => None,
            };
            if let Some(target) = aimed
                && hidden.contains(&target)
            {
                slot.action = None;
                refused.push(player.slot);
            }
        }
        if starved > 0 {
            Metrics::add(&self.metrics.inputs_starved, starved);
        }
        if folded > 0 {
            Metrics::add(&self.metrics.inputs_folded, folded);
        }
        let tick = self.arena.tick();
        events.extend(self.arena.advance(&inputs));
        events.extend(refused.into_iter().map(|actor| ArenaEvent::Rejected {
            actor,
            reason: arena_sim::arena::Rejection::InvalidTarget,
        }));
        Metrics::add(&self.metrics.ticks, 1);

        // The world in full once a tick; each player is sent their view.
        let world = self.capture();
        for index in 0..self.players.len() {
            let Some(conn) = self.players[index].conn else {
                continue;
            };
            let hidden = self.unseen_by(index);
            let slot = self.players[index].slot;
            // A world's damage and healing over time can pulse more events
            // in one tick than a snapshot may carry (ADR 0064); the rest are
            // dropped rather than the snapshot refused (`fit_events`).
            let mut mine: Vec<TickEvent> = events
                .iter()
                .filter(|event| !names_any(event, &hidden))
                .filter_map(|event| WireEvent::for_recipient(event, slot))
                .map(|event| TickEvent { tick, event })
                .collect();
            arena_protocol::fit_events(&mut mine);
            if let Some(mut snapshot) = self.view_for(index, &world, &hidden) {
                // Nothing of what a unit hidden in stealth does (ADR 0112).
                let unseen = snapshot.sent_hidden();
                mine.retain(|item| !item.event.reveals(unseen));
                snapshot.events = mine;
                let message = self.framed(index, snapshot);
                out.push(Out::Send { conn, message });
            }
        }
        out
    }

    /// Players whose grace is over leave: their slots fall vacant, those who
    /// could see them hear `MemberLeft`, and the returned events (casts
    /// aimed at them ending) go out with this tick's.
    fn leave_the_departed(&mut self, out: &mut Vec<Out>) -> Vec<ArenaEvent> {
        let mut events = Vec::new();
        let grace = self.limits.grace;
        let clock = self.clock;
        let mut index = 0;
        while index < self.players.len() {
            let player = &self.players[index];
            let gone = player.evicted
                || player
                    .absent_since
                    .is_some_and(|since| clock - since >= grace);
            if !gone {
                index += 1;
                continue;
            }
            let leaver = self.players.swap_remove(index);
            events.extend(self.arena.leave(leaver.slot).unwrap_or_default());
            for other in &self.players {
                if !self.blocked(other.id, leaver.id)
                    && let Some(to) = other.conn
                {
                    out.push(Out::Send {
                        conn: to,
                        message: ServerMessage::MemberLeft {
                            id: leaver.member.id,
                        },
                    });
                }
            }
        }
        events
    }

    /// The world now (no events, no acknowledgement), concealed once a
    /// tick: what [`Self::view_for`] makes each player's view of.
    fn capture(&self) -> Shown {
        let mut connected = vec![false; self.arena.fighters().len()];
        for other in &self.players {
            connected[other.slot] = other.conn.is_some();
        }
        let world = Snapshot::capture(&self.arena, 0, Vec::new(), &connected);
        let full = world.fighters.clone();
        Shown {
            shared: world.view(None),
            full,
        }
    }

    /// What player `index` may see of `world` (no events): their
    /// acknowledgement and queue, only their own fighter's cooldowns and
    /// buffered cast (ADR 0109), and every slot in `hidden` shown vacant,
    /// with aims at it dropped and the hash of what they see.
    fn view_for(&self, index: usize, world: &Shown, hidden: &[usize]) -> Option<Snapshot> {
        let player = &self.players[index];
        let mut snapshot = world.shared.clone();
        // Their own fighter in full; everyone else stays concealed.
        snapshot.fighters[player.slot] = world.full.get(player.slot)?.clone();
        snapshot.ack = player.ack;
        snapshot.queued = u8::try_from(player.pending.len()).unwrap_or(u8::MAX);
        // Stealthed enemies beyond detection in hidden form (ADR 0112);
        // the shared hash already takes them so.
        let mut snapshot = snapshot.view(Some(player.slot));
        if hidden.is_empty() {
            return Some(snapshot);
        }
        let roster = snapshot.roster.as_mut()?;
        for &slot in hidden {
            roster.slots[slot] = WireSlot::from(Slot::VACANT);
            snapshot.fighters[slot] = FighterState::new(&vacant_fighter(), false);
        }
        let aims_hidden =
            |target: Option<u8>| target.is_some_and(|t| hidden.contains(&usize::from(t)));
        for fighter in &mut snapshot.fighters {
            // Nothing shows of a hidden player, their buffs and debuffs on
            // others included (ADR 0064).
            fighter
                .auras
                .0
                .remove_where(|aura| hidden.contains(&aura.caster));
            if let Some(cast) = fighter.active_cast.as_mut()
                && aims_hidden(cast.target)
            {
                cast.target = None;
            }
            if let Some(held) = fighter.buffered_cast.as_mut()
                && aims_hidden(held.target)
            {
                held.target = None;
            }
            // A pet's order or focus on a hidden player is shown gone.
            if let Some(unit) = fighter.unit.as_mut() {
                let aim = match unit.order {
                    WireOrder::Free => None,
                    WireOrder::Attack(target)
                    | WireOrder::Guard(target)
                    | WireOrder::Hold(target) => Some(target),
                };
                if aims_hidden(aim) {
                    unit.order = WireOrder::Free;
                    unit.order_until = 0;
                    unit.swing_percent = 0;
                }
                if aims_hidden(unit.focus) {
                    unit.focus = None;
                }
            }
            if fighter
                .engaged
                .is_some_and(|engaged| aims_hidden(Some(engaged.actor)))
            {
                fighter.engaged = None;
            }
        }
        // The hash of the world as this player sees it, so their check of
        // it holds. A view the rules could not restore is never sent.
        snapshot.hub_arena()?;
        snapshot.hash = snapshot.shared_hash();
        Some(snapshot)
    }
}

/// One tick's world as players are sent it (ADR 0109): every fighter
/// concealed, as a spectator would see it, and every fighter in full, from
/// which each player's own is swapped in.
struct Shown {
    shared: Snapshot,
    full: Vec<FighterState>,
}

/// Whether `event` names any of `slots` (as actor, target, interrupter,
/// killer or any other actor it involves).
fn names_any(event: &ArenaEvent, slots: &[usize]) -> bool {
    !slots.is_empty()
        && event
            .actors()
            .into_iter()
            .flatten()
            .any(|slot| slots.contains(&slot))
}

#[cfg(test)]
mod tests;
