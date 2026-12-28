//! What the server sends: [`ServerMessage`], the welcome, members, world
//! deltas, error codes and the shared snapshot body.

use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome(Welcome),
    Snapshot(Snapshot),
    Pong {
        nonce: u32,
    },
    /// Sent once before the server closes the connection.
    /// Must stay variant 3; browser runtime recognizes `[3, code]`.
    Error(ErrorCode),
    /// Per-seat locked character looks in server actor order (`2..=MAX_FIGHTERS`, even).
    Appearances(Vec<Option<WireAppearance>>),
    /// Per-seat `Name#1234` handles from the seats' tickets, in server actor
    /// order (`2..=MAX_FIGHTERS`, even); `None` for a seat not joined yet or
    /// joined by a link that names nobody.
    Handles(Vec<Option<Handle>>),
    /// Per-seat tags in server actor order (`2..=MAX_FIGHTERS`, even), sent
    /// with `Handles` whenever any seat has one.
    Tags(Vec<Tags>),
    /// Hub worlds: who holds fighter id `member.id` (ADR 0057). Sent for
    /// everyone present when a connection is welcomed and for each arrival,
    /// before the snapshot that first shows them. Matches use `Handles`,
    /// `Tags` and `Appearances` instead. Boxed so every other message stays
    /// small; the wire bytes are the same.
    Member(Box<Member>),
    /// Hub worlds: fighter id `id` has left; its slot may hold someone else
    /// (with a new id) from the next snapshot on.
    MemberLeft {
        id: u32,
    },
    /// Hub worlds: the next snapshot as a delta (`delta::SnapshotDelta`,
    /// encoded) against the snapshot of tick `base` this connection was
    /// sent last. A client without that snapshot ignores it until the next
    /// full one (sent at least once a second).
    WorldDelta(Box<WorldDelta>),
    /// Matches: every seat has joined, and the round starts in `ticks`
    /// server ticks (`1..=MAX_COUNTDOWN_TICKS`); until then the match is
    /// still waiting (snapshots at tick 0, inputs never act). Sent to
    /// everyone when the countdown starts, and to each connection that
    /// attaches during it, with the ticks left (ADR 0061).
    Countdown {
        ticks: u16,
    },
    /// To a seated player alone, right after `Welcome` and only when there
    /// are any: the free casts (ADR 0114: `free_at_aura`, Shade Pact's
    /// Shadeslip) its fighter has spent on auras that may still run, as of
    /// `Welcome.tick`. Nothing else tells a page that was away: the ledger
    /// is not in snapshots, and without this a spent one would look ready.
    FreeCastsSpent(Vec<SpentFreeCast>),
    /// Matches: per-seat cosmetics (display name, title, weapon glows; ADR
    /// 0151) from the seats' tickets, in server actor order
    /// (`2..=MAX_FIGHTERS`, even), sent with `Handles` whenever any seat
    /// has any (protocol 51). Each seat wears only its class's glows. Hub
    /// worlds carry the same in each `Member`.
    Cosmetics(Vec<Cosmetics>),
    /// Matches: which seats have loaded the map, in server actor order
    /// (`2..=MAX_FIGHTERS`, even), while the match waits for them (protocol
    /// 59, ADR 0201). It starts when every seat has joined and loaded, or
    /// `ticks` server ticks from now if every seat has joined by then (`0`:
    /// as soon as they have; at most `MAX_COUNTDOWN_TICKS`). Sent to
    /// everyone when the list changes and to each connection that attaches.
    Loading {
        loaded: Vec<bool>,
        ticks: u16,
    },
}

/// One free cast a player spent ([`ServerMessage::FreeCastsSpent`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpentFreeCast {
    pub spell: WireSpell,
    /// The unit it was cast at, a server index into the snapshot's fighters.
    pub target: u8,
    /// Ticks until the rules forget it: no free cast of `spell` at
    /// `target` while its aura there has no more than these left.
    pub ticks: u32,
}

impl SpentFreeCast {
    pub(super) fn is_valid(self) -> bool {
        usize::from(self.target) < MAX_WORLD_FIGHTERS
            && (1..=arena_sim::data::ticks(arena_sim::data::MAX_TIME_MS)).contains(&self.ticks)
            && SpellId::from(self.spell).spell().free_at_aura.is_some()
    }
}

/// A hub world snapshot as a delta (`ServerMessage::WorldDelta`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldDelta {
    /// The tick of the snapshot this applies to.
    pub base: u64,
    /// `delta::SnapshotDelta::encode` of the next snapshot against it.
    pub body: Vec<u8>,
}

impl WorldDelta {
    /// The snapshot this delta makes of `base` (which must be the snapshot
    /// of tick `self.base`): checked as strictly as a full one.
    pub fn apply(&self, base: &Snapshot) -> Result<Snapshot, DecodeError> {
        if base.tick != self.base || base.roster.is_none() {
            return Err(DecodeError::Malformed);
        }
        let next = delta::SnapshotDelta::apply(base, &self.body)?;
        if next.roster.is_none() {
            return Err(DecodeError::Malformed);
        }
        Ok(next)
    }
}

/// Who holds a hub world's fighter id: their handle, tags and look, all set
/// by the world server from their ticket and `Hello`. Training enemies have
/// no member entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// `Slot::id` of the fighter (never `0`).
    pub id: u32,
    pub handle: Option<Handle>,
    pub tags: Tags,
    pub appearance: Option<WireAppearance>,
    /// Display name, title and weapon glows (protocol 51, ADR 0151): every
    /// class's glows, as a hub player may change class.
    pub cosmetics: Cosmetics,
}

impl Member {
    pub fn is_valid(&self) -> bool {
        self.id != 0
            && self.handle.as_ref().is_none_or(Handle::is_valid)
            && self.cosmetics.is_valid()
            && self
                .appearance
                .as_ref()
                .is_none_or(WireAppearance::is_valid)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Welcome {
    pub protocol: u16,
    /// The seat this connection controls, derived from its ticket (`0` for spectators).
    pub actor: u8,
    pub team_size: u8,
    pub tick: u64,
    pub tick_rate: u8,
    /// Total ticks in the round before a time-limit draw (`1..=MAX_ROUND_TICKS`).
    pub round_ticks: u64,
    /// The round's preparation phase (ADR 0119, protocol 40): the match's
    /// first `preparation_ticks` ticks (`0..=MAX_PREPARATION_TICKS`), behind
    /// closed gates and with friendly spells only, before the round clock
    /// runs. `0` for none, and always for a hub world. Every snapshot's
    /// `tick` tells where the phase stands.
    pub preparation_ticks: u64,
    pub rules: u32,
    /// The combat data version the server plays by
    /// (`CombatData::version`, ADR 0092). Spell indices and every number
    /// come from that data (ADR 0093), so a client whose embedded data
    /// differs refuses the match as a version mismatch.
    pub data: u64,
    /// Digest of the match layout.
    pub map: u64,
    /// `true` for a watch-only spectator connection with no seat.
    pub spectator: bool,
    /// `true` for a hub world (ADR 0057): `actor` is this player's slot,
    /// `team_size` is `0`, there is no round clock (`round_ticks` is
    /// `MAX_ROUND_TICKS` and never runs out), and every snapshot carries a
    /// `roster`. Never with `spectator`.
    pub hub: bool,
}

impl Welcome {
    /// The seat this connection controls, or `None` when spectating.
    pub fn seat(&self) -> Option<usize> {
        (!self.spectator).then_some(usize::from(self.actor))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCode {
    VersionMismatch,
    BadTicket,
    MatchFull,
    MatchOver,
    RateLimited,
    Malformed,
    HelloTimeout,
    ServerShutdown,
    /// A newer connection with the same ticket took this seat.
    Replaced,
    /// A hub world was asked to seat the player as a class it does not
    /// offer (`Hello.class` or `SetClass`; protocol 44): one kept for custom
    /// matches (the test class), a test fixture, or one not playable yet.
    ClassNotOffered,
}

fn valid_welcome(welcome: &Welcome) -> bool {
    if welcome.hub {
        return !welcome.spectator
            && welcome.team_size == 0
            && usize::from(welcome.actor) < MAX_WORLD_FIGHTERS
            && welcome.tick_rate > 0
            && welcome.round_ticks == MAX_ROUND_TICKS
            && welcome.preparation_ticks == 0;
    }
    let team_size = usize::from(welcome.team_size);
    let actor_valid = if welcome.spectator {
        welcome.actor == 0
    } else {
        usize::from(welcome.actor) < team_size * 2
    };
    (1..=MAX_FIGHTERS / 2).contains(&team_size)
        && actor_valid
        && welcome.tick_rate > 0
        && welcome.round_ticks > 0
        && welcome.round_ticks <= MAX_ROUND_TICKS
        && welcome.preparation_ticks <= MAX_PREPARATION_TICKS
}

pub(super) fn valid_result(result: WireResult) -> bool {
    match result {
        WireResult::Won { team } => team <= 1,
        WireResult::Draw | WireResult::TimeLimitDraw => true,
    }
}

impl ServerMessage {
    /// [`Self::FreeCastsSpent`] for the player of `fighter`, `None` when
    /// it has spent none at a unit it may know of (none of `hidden`).
    pub fn free_casts_spent(fighter: &Combatant, hidden: &[usize]) -> Option<Self> {
        let spent: Vec<SpentFreeCast> = fighter
            .ledger
            .entries
            .iter()
            .filter(|entry| entry.mark == arena_sim::procs::Mark::FreeCast)
            .filter(|entry| !hidden.contains(&entry.other))
            .map(|entry| SpentFreeCast {
                spell: entry.spell.into(),
                target: entry.other as u8,
                ticks: entry.ticks,
            })
            .collect();
        (!spent.is_empty()).then_some(Self::FreeCastsSpent(spent))
    }

    pub fn encode(&self) -> Vec<u8> {
        encode(self)
    }
    pub fn decode(frame: &[u8]) -> Result<Self, DecodeError> {
        let message: Self = decode(frame, MAX_SERVER_FRAME)?;
        match &message {
            Self::Welcome(welcome) if !valid_welcome(welcome) => Err(DecodeError::OverLimit),
            Self::Snapshot(snapshot) if !valid_snapshot(snapshot) => Err(DecodeError::OverLimit),
            Self::Appearances(appearances) if !valid_appearances(appearances) => {
                Err(DecodeError::OverLimit)
            }
            Self::Handles(handles) if !valid_handles(handles) => Err(DecodeError::OverLimit),
            Self::Tags(tags)
                if !((2..=MAX_FIGHTERS).contains(&tags.len()) && tags.len().is_multiple_of(2)) =>
            {
                Err(DecodeError::OverLimit)
            }
            Self::Member(member) if !member.is_valid() => Err(DecodeError::OverLimit),
            Self::Cosmetics(cosmetics)
                if !((2..=MAX_FIGHTERS).contains(&cosmetics.len())
                    && cosmetics.len().is_multiple_of(2)
                    && cosmetics.iter().all(Cosmetics::is_valid)) =>
            {
                Err(DecodeError::OverLimit)
            }
            Self::MemberLeft { id: 0 } => Err(DecodeError::OverLimit),
            Self::WorldDelta(delta) if delta.body.is_empty() => Err(DecodeError::OverLimit),
            Self::Loading { loaded, ticks }
                if !(2..=MAX_FIGHTERS).contains(&loaded.len())
                    || !loaded.len().is_multiple_of(2)
                    || *ticks > MAX_COUNTDOWN_TICKS =>
            {
                Err(DecodeError::Malformed)
            }
            Self::Countdown { ticks } if !(1..=MAX_COUNTDOWN_TICKS).contains(ticks) => {
                Err(DecodeError::OverLimit)
            }
            Self::FreeCastsSpent(spent)
                if !(1..=arena_sim::procs::MAX_ENTRIES).contains(&spent.len())
                    || !spent.iter().all(|spent| spent.is_valid()) =>
            {
                Err(DecodeError::OverLimit)
            }
            _ => Ok(message),
        }
    }
    pub fn to_debug_json(&self) -> String {
        debug_json(self)
    }
}

/// Pre-encoded fields of one tick's [`Snapshot`] (`hash`, `result`,
/// `fighters`, `scoreboard`, `roster`, and optionally shared `events`) so a
/// server encodes them once per tick instead of once per connected seat.
/// Fighters are encoded as every recipient but their own player is sent
/// them, and a fighter with more for its own player again in full
/// (ADR 0109): a seat's frame splices its own in.
#[derive(Clone, Debug)]
pub struct EncodedSnapshotBody {
    pub(super) tick: u64,
    /// Postcard bytes for `(hash, result)`, the fighter count, every
    /// fighter concealed, then `(scoreboard, roster)`, followed by `events`
    /// when `includes_events` is true.
    pub(super) tail: Vec<u8>,
    /// Each fighter's byte range in `tail`, and its encoding in full when
    /// that differs.
    pub(super) fighters: Vec<(std::ops::Range<usize>, Option<Vec<u8>>)>,
    includes_events: bool,
    /// The whole snapshot (empty `ack`, `queued` and, unless shared,
    /// `events`) when a fighter is stealthed (ADR 0112): a seat some enemy
    /// is hidden from gets its own [`Snapshot::view`], encoded alone.
    pub(super) stealth: Option<Box<Snapshot>>,
}

impl EncodedSnapshotBody {
    /// Encodes the seat-independent fields of a tick's snapshot once.
    /// `fighters` are in full; each is concealed for everyone else.
    /// Pass `shared_events = Some(events)` when every seat receives the exact
    /// same event slice (e.g. when no per-seat rejection occurred).
    pub fn new(
        tick: u64,
        hash: u64,
        result: Option<WireResult>,
        fighters: &[FighterState],
        scoreboard: Option<&[FighterScore]>,
        roster: Option<&WireRoster>,
        shared_events: Option<&[TickEvent]>,
    ) -> Self {
        let mut tail = Vec::with_capacity(
            18 + fighters.len() * 32
                + scoreboard.map_or(0, |s| s.len() * 12 + 2)
                + roster.map_or(1, |r| r.slots.len() * 16 + 6)
                + shared_events.map_or(0, |e| e.len() * 10 + 1),
        );
        tail = postcard::to_extend(&(hash, result, fighters.len()), tail)
            .expect("snapshot head always encodes");
        let mut ranges = Vec::with_capacity(fighters.len());
        for fighter in fighters {
            let start = tail.len();
            let full = if fighter.is_concealed() {
                tail = postcard::to_extend(fighter, tail).expect("fighters always encode");
                None
            } else {
                let mut shown = fighter.clone();
                shown.conceal();
                tail = postcard::to_extend(&shown, tail).expect("fighters always encode");
                Some(postcard::to_extend(fighter, Vec::new()).expect("fighters always encode"))
            };
            ranges.push((start..tail.len(), full));
        }
        tail =
            postcard::to_extend(&(scoreboard, roster), tail).expect("snapshot body always encodes");
        let includes_events = if let Some(events) = shared_events {
            tail = postcard::to_extend(events, tail).expect("snapshot events always encode");
            true
        } else {
            false
        };
        let stealth = fighters
            .iter()
            .any(|fighter| arena_sim::stealth::is_stealthed(&fighter.auras.0))
            .then(|| {
                Box::new(Snapshot {
                    tick,
                    ack: 0,
                    queued: 0,
                    hash,
                    result,
                    fighters: fighters.to_vec(),
                    scoreboard: scoreboard.map(<[FighterScore]>::to_vec),
                    roster: roster.cloned(),
                    events: shared_events.map(<[TickEvent]>::to_vec).unwrap_or_default(),
                })
            });
        Self {
            tick,
            tail,
            fighters: ranges,
            includes_events,
            stealth,
        }
    }

    /// Produces the exact wire frame of `ServerMessage::Snapshot` for one
    /// recipient: the snapshot's [`Snapshot::view`] for `viewer` (the seat,
    /// or `None` for a spectator). When [`Self::new`] already encoded
    /// shared events, `events` is ignored.
    pub fn encode_for_seat(
        &self,
        viewer: Option<usize>,
        ack: u32,
        queued: u8,
        events: &[TickEvent],
    ) -> Vec<u8> {
        // A seat some stealthed enemy hides from (ADR 0112): its own view.
        if let (Some(snapshot), Some(seat)) = (&self.stealth, viewer)
            && snapshot.hidden_from(seat) != 0
        {
            let mut snapshot = (**snapshot).clone();
            snapshot.ack = ack;
            snapshot.queued = queued;
            if !self.includes_events {
                snapshot.events = events.to_vec();
            }
            return encode(&ServerMessage::Snapshot(snapshot.view(Some(seat))));
        }
        let extra = if self.includes_events {
            0
        } else {
            events.len() * 10 + 2
        };
        let own = viewer
            .and_then(|seat| self.fighters.get(seat))
            .and_then(|(range, full)| Some((range.clone(), full.as_deref()?)));
        let mut frame = Vec::with_capacity(
            18 + self.tail.len() + extra + own.as_ref().map_or(0, |(_, full)| full.len()),
        );
        // ServerMessage::Snapshot is variant 1, followed by tick, ack, queued.
        frame = postcard::to_extend(&(1u32, self.tick, ack, queued), frame)
            .expect("snapshot header always encodes");
        match own {
            Some((range, full)) => {
                frame.extend_from_slice(&self.tail[..range.start]);
                frame.extend_from_slice(full);
                frame.extend_from_slice(&self.tail[range.end..]);
            }
            None => frame.extend_from_slice(&self.tail),
        }
        if !self.includes_events {
            frame = postcard::to_extend(events, frame).expect("snapshot events always encode");
        }
        frame
    }
}
