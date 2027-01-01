//! Signed join tickets (ADR 0044, `docs/PROTOCOL.md`).
//!
//! A ticket is the postcard-encoded [`Claims`] followed by a 32-byte
//! HMAC-SHA256 tag over those bytes. The world server derives a connection's
//! seat from the claims alone; the client cannot choose it. A world server
//! starts a match when the first ticket for it arrives, sized by the claims,
//! so whatever holds the key (the front door, or `--dev`) creates matches
//! without talking to the world server. Time is passed in explicitly so
//! verification is deterministic in tests.

use arena_protocol::{Cosmetics, Handle, MAX_TICKET, WireStats};
use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::MAX_ROUND_TICKS;
use arena_sim::classes::Class;
use arena_sim::map::MAX_TEAM;
use arena_sim::stats::StatPoints;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

const TAG: usize = 32;
/// Shortest accepted signing key.
pub const MIN_KEY: usize = 32;
/// Current schema version for custom match settings.
pub const MATCH_SETTINGS_VERSION: u8 = 1;
/// Allowed round time limits for custom matches (seconds).
pub const ALLOWED_ROUND_SECONDS: [u16; 4] = [300, 600, 900, 1200];
/// Default custom match round time limit (seconds, matching `MAX_ROUND_TICKS`).
pub const DEFAULT_ROUND_SECONDS: u16 = 1200;

/// Built-in maps a match can run. Never free-form paths or names.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MapId {
    #[default]
    Colosseum,
    DrownedCathedral,
    CandleCrypt,
}
impl MapId {
    pub const ALL: [MapId; 3] = [
        MapId::Colosseum,
        MapId::DrownedCathedral,
        MapId::CandleCrypt,
    ];
    pub fn id(self) -> &'static str {
        match self {
            MapId::Colosseum => "colosseum",
            MapId::DrownedCathedral => "drowned-cathedral",
            MapId::CandleCrypt => "candle-crypt",
        }
    }
    /// The map itself, from the table both sides embed (ADR 0201).
    pub fn built_in(self) -> &'static arena_map::BuiltIn {
        arena_map::built_in(self.id()).expect("every MapId is a built-in map")
    }
    /// Whether players may choose or be given this map
    /// (`assets/data/maps.json`); the others are only for testing.
    pub fn is_open(self) -> bool {
        self.built_in().queue
    }
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|map| map.id() == id)
    }
    /// The map of a match the queue formed: one of the open ones, each as
    /// likely as the next (ADR 0203). `roll` is the server's own random
    /// number, never anything a client sent.
    pub fn drawn(roll: u64) -> Self {
        Self::draw(&Self::ALL.map(|map| (map, map.is_open())), roll)
    }
    fn draw(maps: &[(Self, bool)], roll: u64) -> Self {
        let open: Vec<Self> = maps.iter().filter(|map| map.1).map(|map| map.0).collect();
        match open.len() {
            0 => Self::default(),
            n => open[(roll % n as u64) as usize],
        }
    }
}

/// Versioned, server-enforced match options carried in signed custom tickets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchSettings {
    pub version: u8,
    pub map: MapId,
    /// Round time limit in seconds; must be in [`ALLOWED_ROUND_SECONDS`].
    pub round_seconds: u16,
    /// Whether spectators may join this match (defaults to `true`).
    #[serde(default = "default_allow_spectators")]
    pub allow_spectators: bool,
}
fn default_allow_spectators() -> bool {
    true
}
impl Default for MatchSettings {
    fn default() -> Self {
        Self {
            version: MATCH_SETTINGS_VERSION,
            map: MapId::Colosseum,
            round_seconds: DEFAULT_ROUND_SECONDS,
            allow_spectators: true,
        }
    }
}
impl MatchSettings {
    /// Whether these settings belong to a supported version and allowlist.
    pub fn is_valid(self) -> bool {
        self.version == MATCH_SETTINGS_VERSION
            && ALLOWED_ROUND_SECONDS.contains(&self.round_seconds)
            && self.round_ticks() <= MAX_ROUND_TICKS
    }
    /// Round time limit in simulation ticks.
    pub fn round_ticks(self) -> u64 {
        u64::from(self.round_seconds) * TICKS_PER_SECOND
    }
}

/// Every seat's class in a match (ADR 0095), as [`Class::index`] bytes in
/// seat order; seats past the match's are the default class. The server
/// decides classes when it issues tickets, and every seat's ticket carries
/// all of them, since whichever arrives first starts the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatClasses([u8; MAX_TEAM * 2]);

impl Default for SeatClasses {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl SeatClasses {
    /// Every seat the default class ([`Class::DEFAULT`]).
    pub const DEFAULT: Self = Self([Class::DEFAULT.index(); MAX_TEAM * 2]);

    /// Raw class index bytes, unchecked: only for tests that sign claims
    /// the server never issues (an index past the last class, a class
    /// nobody may play) and expect them refused.
    #[doc(hidden)]
    pub const fn unchecked_for_tests(indices: [u8; MAX_TEAM * 2]) -> Self {
        Self(indices)
    }

    /// `classes` for the first seats, the default class for the rest;
    /// `None` for more than a match's seats or a class nobody may play.
    pub fn new(classes: &[Class]) -> Option<Self> {
        if classes.len() > MAX_TEAM * 2 || !classes.iter().all(|&class| is_seatable(class)) {
            return None;
        }
        let mut out = Self::default();
        for (slot, class) in out.0.iter_mut().zip(classes) {
            *slot = class.index();
        }
        Some(out)
    }

    /// The classes of the first `seats` seats, if every one is a class a
    /// seat may play and every seat past them is the default class.
    pub fn seats(self, seats: usize) -> Option<Vec<Class>> {
        if seats > MAX_TEAM * 2
            || self.0[seats..]
                .iter()
                .any(|&index| index != Class::DEFAULT.index())
        {
            return None;
        }
        self.0[..seats]
            .iter()
            .map(|&index| Class::from_index(index).filter(|&class| is_seatable(class)))
            .collect()
    }
}

/// Every seat's build in a match (ADR 0168), in seat order beside its
/// [`SeatClasses`]; seats past the match's have no points. Decoding refuses
/// a build over the budget, so a ticket never carries one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatStats([WireStats; MAX_TEAM * 2]);

impl SeatStats {
    /// No seat has any points.
    pub const NONE: Self = Self([WireStats(StatPoints::NONE); MAX_TEAM * 2]);

    /// `builds` for the first seats, no points for the rest; `None` for
    /// more than a match's seats or a build over the budget.
    pub fn new(builds: &[StatPoints]) -> Option<Self> {
        if builds.len() > MAX_TEAM * 2 || !builds.iter().all(|build| build.is_valid()) {
            return None;
        }
        let mut out = Self::NONE;
        for (slot, &build) in out.0.iter_mut().zip(builds) {
            *slot = WireStats(build);
        }
        Some(out)
    }

    /// The builds of the first `seats` seats, if every one is within the
    /// budget and every seat past them has no points.
    pub fn seats(self, seats: usize) -> Option<Vec<StatPoints>> {
        if seats > MAX_TEAM * 2
            || self.0[seats..]
                .iter()
                .any(|build| build.0 != StatPoints::NONE)
        {
            return None;
        }
        self.0[..seats]
            .iter()
            .map(|build| Some(build.0).filter(|build| build.is_valid()))
            .collect()
    }
}

/// Whether a seat may play `class`: the combat data marks it playable.
pub fn is_seatable(class: Class) -> bool {
    arena_sim::data::CombatData::embedded().is_playable(class)
}

/// Why a requested class cannot be given to a seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClassError {
    /// No class has this id.
    Unknown(String),
    /// The class exists but cannot be played yet (its kit is not built).
    NotPlayable(Class),
    /// A test fixture (ADR 0099): seated only by id on development and
    /// custom paths, never chosen at the door.
    NotOffered(Class),
    /// Kept for custom matches (`custom_only`, slice 4.1): a custom lobby
    /// may seat it; a queue, a challenge or the hub may not.
    CustomOnly(Class),
}

impl std::fmt::Display for ClassError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown(id) => write!(f, "unknown class {id:?}"),
            Self::NotPlayable(class) => write!(f, "class {} cannot be played yet", class.id()),
            Self::NotOffered(class) => write!(f, "class {} is a test fixture", class.id()),
            Self::CustomOnly(class) => {
                write!(f, "class {} is kept for custom matches", class.id())
            }
        }
    }
}

/// The class a seat asked for by data id (ADR 0095): none is the default
/// class; an unknown id or a class that cannot be played is refused, never
/// silently swapped. A test fixture (`test_melee`, ADR 0099) is playable, so
/// this development and custom path (`/dev/match?classes=`, issued tickets)
/// seats it; the door asks [`offered_class`] instead.
pub fn seat_class(id: Option<&str>) -> Result<Class, ClassError> {
    let Some(id) = id else {
        return Ok(Class::DEFAULT);
    };
    let class = Class::from_id(id).ok_or_else(|| ClassError::Unknown(id.to_owned()))?;
    if is_seatable(class) {
        Ok(class)
    } else {
        Err(ClassError::NotPlayable(class))
    }
}

/// The class a player chose at the door for a queued, ranked or challenge
/// match (ADR 0097): as [`custom_class`], and a class kept for custom
/// matches (the test class, slice 4.1) is refused too. None is the player
/// default ([`Class::PLAYER_DEFAULT`]).
pub fn offered_class(id: Option<&str>) -> Result<Class, ClassError> {
    let class = custom_class(id)?;
    if arena_sim::data::CombatData::embedded().is_custom_only(class) {
        Err(ClassError::CustomOnly(class))
    } else {
        Ok(class)
    }
}

/// The class a player chose at the door for a custom lobby or as their
/// standing choice (`set_class`; ADR 0097): as [`seat_class`], and a test
/// fixture is refused too (ADR 0099), so no client, modified or not, plays
/// one in a match it formed there. A class kept for custom matches is
/// allowed; each queue, challenge and its match check it again
/// ([`offered_class`], the door's queue task). None is the player default
/// ([`Class::PLAYER_DEFAULT`]).
pub fn custom_class(id: Option<&str>) -> Result<Class, ClassError> {
    let Some(id) = id else {
        return Ok(Class::PLAYER_DEFAULT);
    };
    let class = seat_class(Some(id))?;
    if arena_sim::data::CombatData::embedded().is_offered_in_custom(class) {
        Ok(class)
    } else {
        Err(ClassError::NotOffered(class))
    }
}

/// The connection's signed role inside a match. Player seat tickets and
/// spectator tickets are distinct variants and never interchangeable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Player {
        seat: u8,
    },
    Spectator,
    /// A player in hub world `match_id` (ADR 0057): the world server puts
    /// them in a free slot. `team_size` is `0` and there are no settings.
    Hub,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    pub match_id: u64,
    pub player: u64,
    pub role: Role,
    /// Players per team; the match has `2 * team_size` seats.
    pub team_size: u8,
    /// Unix seconds after which the ticket is refused.
    pub expires: u64,
    /// Optional custom match settings enforced by the world server.
    pub settings: Option<MatchSettings>,
    /// The logged-in player's account (ADR 0055); `None` for guests and
    /// for links handed out by the lobby. Signed, not encrypted: only the
    /// holder's own id, never shown to other players.
    pub account: Option<u64>,
    /// The player's `Name#1234` handle, set by the front door: the account's
    /// own, or a temporary guest handle. `None` for lobby links.
    pub handle: Option<Handle>,
    /// The account holds the admin role (from deploy configuration when the
    /// ticket was issued); shown as a tag beside the handle.
    pub admin: bool,
    /// Every seat's class (ADR 0095); the default class throughout for hub
    /// worlds.
    pub classes: SeatClasses,
    /// Every seat's build (ADR 0168); no points for hub worlds, where the
    /// `Hello` names it.
    pub stats: SeatStats,
    /// What other players see of the holder beyond their look (ADR 0151):
    /// display name, equipped title and weapon glows, set by the front door
    /// from the account's records. Empty for lobby links.
    pub cosmetics: Cosmetics,
}

/// Who a ticket is for: the logged-in account, the handle to show, whether
/// the account is an admin, and the class the seat plays (`None` is the
/// default class; slice 0.7 fills it from the player's choice), the build it
/// plays with (`None` is no points; the door fills in the player's choice or
/// the default build, ADR 0168), and what others see of them (ADR 0151).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Holder {
    pub account: Option<u64>,
    pub handle: Option<Handle>,
    pub admin: bool,
    pub class: Option<Class>,
    pub stats: Option<StatPoints>,
    pub cosmetics: Cosmetics,
}

impl Claims {
    /// The seat this ticket grants, or `None` for a spectator ticket.
    pub fn seat(&self) -> Option<usize> {
        match self.role {
            Role::Player { seat } => Some(usize::from(seat)),
            Role::Spectator | Role::Hub => None,
        }
    }
    /// Whether this ticket is for a hub world rather than a match.
    pub fn is_hub(&self) -> bool {
        matches!(self.role, Role::Hub)
    }
    /// Whether this ticket grants a watch-only spectator role.
    pub fn is_spectator(&self) -> bool {
        matches!(self.role, Role::Spectator)
    }
    /// Whether the claims describe a valid seat or spectator role for a match
    /// the rules can run (and respect `settings.allow_spectators`).
    pub fn is_valid(&self) -> bool {
        let team_size_valid = if self.is_hub() {
            self.team_size == 0 && self.settings.is_none()
        } else {
            (1..=MAX_TEAM).contains(&usize::from(self.team_size))
        };
        if !team_size_valid
            || self.seat_classes().is_none()
            || self.seat_stats().is_none()
            || !self.settings.is_none_or(MatchSettings::is_valid)
            || self.account == Some(0)
            || !self.handle.is_none_or(|handle| handle.is_valid())
            || !self.cosmetics.is_valid()
            || (self.admin && self.account.is_none())
        {
            return false;
        }
        match self.role {
            Role::Player { seat } => seat < 2 * self.team_size,
            Role::Spectator => self.settings.is_none_or(|s| s.allow_spectators),
            Role::Hub => true,
        }
    }
    /// Every seat's class, in seat order (none for a hub world), if each
    /// is a class a seat may play.
    pub fn seat_classes(&self) -> Option<Vec<Class>> {
        self.classes.seats(2 * usize::from(self.team_size))
    }
    /// Every seat's build, in seat order (none for a hub world), if each is
    /// within the budget (ADR 0168).
    pub fn seat_stats(&self) -> Option<Vec<StatPoints>> {
        self.stats.seats(2 * usize::from(self.team_size))
    }
    /// Whether the claims describe a playable place: a match seat or a hub
    /// world (never true for spectators).
    pub fn is_playable(&self) -> bool {
        !self.is_spectator() && self.is_valid()
    }
}

/// Join tickets for every seat (and optional spectator slots) of one new match.
#[derive(Debug, Serialize, Deserialize)]
pub struct NewMatch {
    pub match_id: u64,
    pub team_size: usize,
    /// Hex-encoded join tickets, one per seat in actor order.
    pub tickets: Vec<String>,
    /// Hex-encoded watch-only spectator tickets (empty when none requested).
    #[serde(default)]
    pub spectator_tickets: Vec<String>,
    /// Unix seconds after which the tickets are refused.
    pub expires: u64,
}

/// Issues a ticket per seat for a new match with a random identifier. No
/// world server knows about it until the first ticket connects. `None`
/// when the team size is outside `1..=MAX_TEAM`.
pub fn issue_match(key: &TicketKey, team_size: usize, expires: u64) -> Option<NewMatch> {
    issue_match_full(key, team_size, None, 0, expires)
}

/// Issues seat tickets plus `spectators` watch-only spectator tickets for a
/// new match (used by `--dev` and bot load benchmarks).
pub fn issue_match_with_spectators(
    key: &TicketKey,
    team_size: usize,
    spectators: usize,
    expires: u64,
) -> Option<NewMatch> {
    issue_match_full(key, team_size, None, spectators, expires)
}

/// Issues a ticket per seat for a custom match with validated versioned
/// settings. Returns `None` when `team_size` or `settings` is invalid.
pub fn issue_custom_match(
    key: &TicketKey,
    team_size: usize,
    settings: MatchSettings,
    expires: u64,
) -> Option<NewMatch> {
    issue_custom_match_with_spectators(key, team_size, settings, 0, expires)
}

/// Issues seat tickets and optional spectator tickets for a custom match.
/// Returns `None` when `team_size` or `settings` is invalid, or when
/// `spectators > 0` while `settings.allow_spectators` is `false`.
pub fn issue_custom_match_with_spectators(
    key: &TicketKey,
    team_size: usize,
    settings: MatchSettings,
    spectators: usize,
    expires: u64,
) -> Option<NewMatch> {
    if !settings.is_valid() || (spectators > 0 && !settings.allow_spectators) {
        return None;
    }
    issue_match_full(key, team_size, Some(settings), spectators, expires)
}

/// Issues seat tickets (and `spectators` spectator tickets) for a match
/// whose seat `i` plays `classes[i]` (the default class past the list;
/// ADR 0095). `None` when the team size is invalid, there are more classes
/// than seats, or a class cannot be played. No seat has stat points
/// ([`issue_match_with_builds`]).
pub fn issue_match_with_classes(
    key: &TicketKey,
    team_size: usize,
    classes: &[Class],
    spectators: usize,
    expires: u64,
) -> Option<NewMatch> {
    issue_match_with_builds(key, team_size, classes, &[], spectators, expires)
}

/// [`issue_match_with_classes`] where seat `i` also has the build
/// `stats[i]` (no points past the list; ADR 0168). `None` too for more
/// builds than seats or one over the budget.
pub fn issue_match_with_builds(
    key: &TicketKey,
    team_size: usize,
    classes: &[Class],
    stats: &[StatPoints],
    spectators: usize,
    expires: u64,
) -> Option<NewMatch> {
    issue_match_with_settings(key, team_size, None, classes, stats, spectators, expires)
}

/// [`issue_match_with_builds`] with match settings, such as a map to test.
pub fn issue_match_with_settings(
    key: &TicketKey,
    team_size: usize,
    settings: Option<MatchSettings>,
    classes: &[Class],
    stats: &[StatPoints],
    spectators: usize,
    expires: u64,
) -> Option<NewMatch> {
    if classes.len().max(stats.len()) > 2 * team_size {
        return None;
    }
    let seats: Vec<Holder> = (0..classes.len().max(stats.len()))
        .map(|seat| Holder {
            class: classes.get(seat).copied(),
            stats: stats.get(seat).copied(),
            ..Holder::default()
        })
        .collect();
    issue_seats(
        key,
        team_size,
        settings,
        &seats,
        &vec![Holder::default(); spectators],
        expires,
    )
}

fn issue_match_full(
    key: &TicketKey,
    team_size: usize,
    settings: Option<MatchSettings>,
    spectators: usize,
    expires: u64,
) -> Option<NewMatch> {
    issue_seats(
        key,
        team_size,
        settings,
        &[],
        &vec![Holder::default(); spectators],
        expires,
    )
}

/// Issues a ticket per seat, carrying `seats[i]`'s account and handle
/// (missing entries get none), and one spectator ticket per entry of
/// `spectators`. Every ticket carries every seat's class (`seats[i].class`,
/// the default class where missing; ADR 0095) and build (`seats[i].stats`,
/// no points where missing; ADR 0168). `None` when the team size or
/// settings are invalid, when a seat's class cannot be played or its build
/// is over the budget, or when spectators are asked for while `settings` forbids them.
pub fn issue_seats(
    key: &TicketKey,
    team_size: usize,
    settings: Option<MatchSettings>,
    seats: &[Holder],
    spectators: &[Holder],
    expires: u64,
) -> Option<NewMatch> {
    if !(1..=MAX_TEAM).contains(&team_size)
        || !settings.is_none_or(MatchSettings::is_valid)
        || (!spectators.is_empty() && settings.is_some_and(|s| !s.allow_spectators))
    {
        return None;
    }
    let seat_classes: Vec<Class> = (0..2 * team_size)
        .map(|seat| {
            seats
                .get(seat)
                .and_then(|holder| holder.class)
                .unwrap_or(Class::DEFAULT)
        })
        .collect();
    let classes = SeatClasses::new(&seat_classes)?;
    let builds: Vec<StatPoints> = (0..2 * team_size)
        .map(|seat| {
            seats
                .get(seat)
                .and_then(|holder| holder.stats)
                .unwrap_or(StatPoints::NONE)
        })
        .collect();
    let stats = SeatStats::new(&builds)?;
    // Account 0 is never issued (treated as a guest); invalid handles drop.
    // Admin only with an account.
    let holder = |slot: Option<&Holder>| {
        let holder = slot.cloned().unwrap_or_default();
        let account = holder.account.filter(|id| *id != 0);
        (
            account,
            holder.handle.filter(Handle::is_valid),
            holder.admin && account.is_some(),
            seat_cosmetics(&holder),
        )
    };
    let match_id = random_u64();
    let tickets = (0..2 * team_size)
        .map(|seat| {
            let (account, handle, admin, cosmetics) = holder(seats.get(seat));
            // A seat plays one class: only its weapons' glows are carried.
            let cosmetics = cosmetics.for_class(seat_classes[seat]);
            to_hex(&key.issue(&Claims {
                match_id,
                player: random_u64(),
                role: Role::Player { seat: seat as u8 },
                team_size: team_size as u8,
                expires,
                settings,
                account,
                handle,
                admin,
                classes,
                stats,
                cosmetics,
            }))
        })
        .collect();
    let spectator_tickets = spectators
        .iter()
        .map(|spectator| {
            let (account, handle, admin, _) = holder(Some(spectator));
            to_hex(&key.issue(&Claims {
                match_id,
                player: random_u64(),
                role: Role::Spectator,
                team_size: team_size as u8,
                expires,
                settings,
                account,
                handle,
                admin,
                classes,
                stats,
                // A spectator is never seen.
                cosmetics: Cosmetics::default(),
            }))
        })
        .collect();
    Some(NewMatch {
        match_id,
        team_size,
        tickets,
        spectator_tickets,
        expires,
    })
}

/// A ticket into hub world `instance` for `player` (the door's stable id
/// for this person, which block pairs name) and `holder`'s account, handle
/// and admin tag (dropped as in [`issue_seats`]).
pub fn issue_hub(
    key: &TicketKey,
    instance: u64,
    player: u64,
    holder: Holder,
    expires: u64,
) -> Vec<u8> {
    let account = holder.account.filter(|id| *id != 0);
    key.issue(&Claims {
        match_id: instance,
        player,
        role: Role::Hub,
        team_size: 0,
        expires,
        settings: None,
        account,
        handle: holder.handle.filter(Handle::is_valid),
        admin: holder.admin && account.is_some(),
        classes: SeatClasses::default(),
        stats: SeatStats::NONE,
        // Every class's glows: a hub player may change class (ADR 0128).
        cosmetics: seat_cosmetics(&holder),
    })
}

/// The cosmetics a ticket carries for `holder` (ADR 0151): its own when
/// they keep the limits, else none at all (a ticket must always verify);
/// with a handle and no display name, the handle's name, so every named
/// player shows a display name (a guest's is `Guest`).
fn seat_cosmetics(holder: &Holder) -> Cosmetics {
    let mut cosmetics = if holder.cosmetics.is_valid() {
        holder.cosmetics.clone()
    } else {
        Cosmetics::default()
    };
    if cosmetics.name.is_none() {
        cosmetics.name = holder
            .handle
            .filter(Handle::is_valid)
            .map(arena_protocol::DisplayName::from);
    }
    cosmetics
}

pub fn random_u64() -> u64 {
    getrandom::u64().expect("the operating system provides randomness")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TicketError {
    Malformed,
    BadSignature,
    Expired,
}

#[derive(Clone)]
pub struct TicketKey(Hmac<Sha256>);
impl std::fmt::Debug for TicketKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TicketKey(..)")
    }
}
impl TicketKey {
    /// `None` when shorter than [`MIN_KEY`] bytes.
    pub fn new(bytes: Vec<u8>) -> Option<Self> {
        if bytes.len() < MIN_KEY {
            return None;
        }
        let mac = Hmac::<Sha256>::new_from_slice(&bytes).expect("HMAC accepts any key length");
        Some(Self(mac))
    }
    /// A fresh random key from the operating system.
    pub fn random() -> Self {
        let mut bytes = vec![0; MIN_KEY];
        getrandom::fill(&mut bytes).expect("the operating system provides randomness");
        Self::new(bytes).expect("MIN_KEY bytes")
    }
    /// Parses a hex key, as given in `ARENA_TICKET_KEY`.
    pub fn from_hex(text: &str) -> Option<Self> {
        Self::new(from_hex(text.trim())?)
    }

    fn mac(&self) -> Hmac<Sha256> {
        self.0.clone()
    }

    pub fn issue(&self, claims: &Claims) -> Vec<u8> {
        let mut ticket = postcard::to_allocvec(claims).expect("claims always encode");
        let mut mac = self.mac();
        mac.update(&ticket);
        ticket.extend_from_slice(&mac.finalize().into_bytes());
        debug_assert!(ticket.len() <= MAX_TICKET);
        ticket
    }

    /// Signs a message between the door and a world server (the instance
    /// directory, ADR 0057) with the ticket key: HMAC-SHA256 of a domain
    /// label and the body, hex encoded. The label keeps such tags from ever
    /// verifying as a ticket or another kind of message.
    pub fn sign(&self, label: &str, body: &[u8]) -> String {
        let mut mac = self.mac();
        mac.update(label.as_bytes());
        mac.update(&[0]);
        mac.update(body);
        to_hex(&mac.finalize().into_bytes())
    }

    /// Whether `tag` is [`Self::sign`]'s for `label` and `body`
    /// (constant time).
    pub fn verify_signed(&self, label: &str, body: &[u8], tag: &str) -> bool {
        let Some(tag) = from_hex(tag) else {
            return false;
        };
        let mut mac = self.mac();
        mac.update(label.as_bytes());
        mac.update(&[0]);
        mac.update(body);
        mac.verify_slice(&tag).is_ok()
    }

    pub fn verify(&self, ticket: &[u8], now: u64) -> Result<Claims, TicketError> {
        if ticket.len() <= TAG || ticket.len() > MAX_TICKET {
            return Err(TicketError::Malformed);
        }
        let (body, tag) = ticket.split_at(ticket.len() - TAG);
        let mut mac = self.mac();
        mac.update(body);
        // Constant-time comparison; check the signature before parsing.
        mac.verify_slice(tag)
            .map_err(|_| TicketError::BadSignature)?;
        let claims: Claims = match postcard::take_from_bytes(body) {
            Ok((claims, [])) => claims,
            _ => return Err(TicketError::Malformed),
        };
        if now >= claims.expires {
            return Err(TicketError::Expired);
        }
        Ok(claims)
    }
}

pub fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(byte: u8) -> TicketKey {
        TicketKey::new(vec![byte; MIN_KEY]).unwrap()
    }
    const CLAIMS: Claims = Claims {
        match_id: 9,
        player: 77,
        role: Role::Player { seat: 3 },
        team_size: 2,
        expires: 1_000,
        settings: None,
        account: None,
        handle: None,
        admin: false,
        classes: SeatClasses::DEFAULT,
        stats: SeatStats::NONE,
        cosmetics: Cosmetics {
            name: None,
            title: None,
            glows: Vec::new(),
        },
    };

    #[test]
    fn tickets_verify_only_unaltered_unexpired_and_under_their_key() {
        let ticket = key(1).issue(&CLAIMS);
        assert!(ticket.len() <= MAX_TICKET);
        assert_eq!(key(1).verify(&ticket, 999), Ok(CLAIMS));
        assert_eq!(key(1).verify(&ticket, 1_000), Err(TicketError::Expired));
        assert_eq!(key(2).verify(&ticket, 0), Err(TicketError::BadSignature));
        // Flipping any bit anywhere is refused: no seat or match editing.
        for at in 0..ticket.len() {
            let mut forged = ticket.clone();
            forged[at] ^= 1;
            assert!(key(1).verify(&forged, 0).is_err(), "{at}");
        }
        assert_eq!(key(1).verify(&[], 0), Err(TicketError::Malformed));
        // Only a tag, or a body with a byte missing.
        assert_eq!(
            key(1).verify(&ticket[ticket.len() - TAG..], 0),
            Err(TicketError::Malformed)
        );
        assert_eq!(
            key(1).verify(&ticket[1..], 0),
            Err(TicketError::BadSignature)
        );
        assert_eq!(
            key(1).verify(&vec![0; MAX_TICKET + 1], 0),
            Err(TicketError::Malformed)
        );
        // A correctly signed body with trailing bytes is still refused.
        let mut body = postcard::to_allocvec(&CLAIMS).unwrap();
        body.push(0);
        let mut mac = key(1).mac();
        mac.update(&body);
        body.extend_from_slice(&mac.finalize().into_bytes());
        assert_eq!(key(1).verify(&body, 0), Err(TicketError::Malformed));
    }

    /// Tickets carry the holder's cosmetics (ADR 0151): a hub ticket every
    /// class's glows, a seat's only its class's, a spectator's none; a
    /// named holder without a display name shows its handle's; the widest
    /// fit [`MAX_TICKET`]; and cosmetics past the limits travel as none.
    #[test]
    fn tickets_carry_cosmetics_within_the_ticket_limit() {
        use arena_protocol::{DisplayName, MAX_ITEM_ID, WireClass, WornGlow};
        let id = |c: char| format!("g{}", c.to_string().repeat(MAX_ITEM_ID - 1));
        let widest = Cosmetics {
            name: DisplayName::new("abcdefghijklmnop"),
            title: Some(id('t')),
            glows: Class::ALL
                .into_iter()
                .flat_map(|class| {
                    [false, true].map(|off| WornGlow {
                        class: WireClass(class),
                        off,
                        glow: id('x'),
                    })
                })
                .collect(),
        };
        let holder = Holder {
            account: Some(u64::MAX),
            handle: Handle::new("abcdefghijklmnop", 9999),
            admin: true,
            class: Some(Class::Nightblade),
            stats: None,
            cosmetics: widest.clone(),
        };
        let hub = issue_hub(&key(1), u64::MAX, u64::MAX, holder.clone(), u64::MAX);
        assert!(hub.len() <= MAX_TICKET, "{} bytes", hub.len());
        let claims = key(1).verify(&hub, 0).unwrap();
        assert!(claims.is_valid());
        assert_eq!(claims.cosmetics, widest);
        let created = issue_seats(
            &key(1),
            3,
            None,
            std::slice::from_ref(&holder),
            std::slice::from_ref(&holder),
            u64::MAX,
        )
        .unwrap();
        let seat = key(1)
            .verify(&from_hex(&created.tickets[0]).unwrap(), 0)
            .unwrap();
        assert_eq!(seat.cosmetics, widest.for_class(Class::Nightblade));
        assert_eq!(seat.cosmetics.glows.len(), 2);
        let empty = key(1)
            .verify(&from_hex(&created.tickets[1]).unwrap(), 0)
            .unwrap();
        assert_eq!(empty.cosmetics, Cosmetics::default());
        let watcher = key(1)
            .verify(&from_hex(&created.spectator_tickets[0]).unwrap(), 0)
            .unwrap();
        assert_eq!(watcher.cosmetics, Cosmetics::default());
        // The handle's name, until a display name is chosen.
        let plain = Holder {
            handle: Handle::new("Rook", 7),
            ..Holder::default()
        };
        let claims = key(1)
            .verify(&issue_hub(&key(1), 1, 2, plain.clone(), 9), 0)
            .unwrap();
        assert_eq!(claims.cosmetics.name, DisplayName::new("Rook"));
        // Past the limits: none at all, and the ticket still verifies.
        let mut odd = widest;
        odd.title = Some("Not An Id".into());
        let claims = key(1)
            .verify(
                &issue_hub(
                    &key(1),
                    1,
                    2,
                    Holder {
                        cosmetics: odd,
                        ..plain
                    },
                    9,
                ),
                0,
            )
            .unwrap();
        assert!(claims.is_valid());
        assert_eq!(claims.cosmetics.title, None);
        assert!(claims.cosmetics.glows.is_empty());
    }

    #[test]
    fn seat_tickets_carry_their_players_accounts() {
        let with = |account: Option<u64>, handle: Option<Handle>| Holder {
            account,
            handle,
            admin: account == Some(0xabc),
            class: None,
            stats: None,
            cosmetics: Cosmetics::default(),
        };
        let rook = Handle::new("Rook", 7);
        let created = issue_seats(
            &key(1),
            1,
            None,
            &[with(Some(0xabc), rook), with(Some(0), None)],
            &[with(Some(0xdef), rook), Holder::default()],
            10,
        )
        .unwrap();
        let claims = |ticket: &String| key(1).verify(&from_hex(ticket).unwrap(), 0).unwrap();
        assert_eq!(claims(&created.tickets[0]).account, Some(0xabc));
        assert_eq!(claims(&created.tickets[0]).handle, rook);
        assert!(claims(&created.tickets[0]).admin);
        assert!(
            !claims(&created.tickets[1]).admin,
            "no admin without an account"
        );
        assert!(
            !Claims {
                admin: true,
                account: None,
                ..CLAIMS
            }
            .is_valid(),
            "a signed admin claim without an account is refused"
        );
        assert_eq!(claims(&created.tickets[1]).handle, None);
        assert_eq!(claims(&created.spectator_tickets[0]).handle, rook);
        assert_eq!(
            claims(&created.tickets[1]).account,
            None,
            "0 is never an account"
        );
        assert_eq!(claims(&created.spectator_tickets[0]).account, Some(0xdef));
        assert_eq!(claims(&created.spectator_tickets[1]).account, None);
        assert!(
            !Claims {
                account: Some(0),
                ..CLAIMS
            }
            .is_valid()
        );
        assert!(
            Claims {
                account: Some(1),
                ..CLAIMS
            }
            .is_valid()
        );
        // Accounts fit the ticket limit with room to spare.
        let longest = key(1).issue(&Claims {
            account: Some(u64::MAX),
            handle: Handle::new("abcdefghijklmnop", 9999),
            match_id: u64::MAX,
            player: u64::MAX,
            expires: u64::MAX,
            settings: Some(MatchSettings::default()),
            ..CLAIMS
        });
        assert!(longest.len() < MAX_TICKET / 4, "{}", longest.len());
    }

    #[test]
    fn matches_get_one_ticket_per_seat_naming_its_size() {
        assert!(issue_match(&key(1), 0, 10).is_none());
        assert!(issue_match(&key(1), MAX_TEAM + 1, 10).is_none());
        let created = issue_match(&key(1), 3, 10).unwrap();
        assert_eq!(created.tickets.len(), 6);
        for (seat, ticket) in created.tickets.iter().enumerate() {
            let claims = key(1).verify(&from_hex(ticket).unwrap(), 0).unwrap();
            assert_eq!(claims.match_id, created.match_id);
            assert_eq!(
                (claims.seat(), claims.team_size, claims.expires),
                (Some(seat), 3, 10)
            );
            assert!(claims.is_playable());
        }
        assert_ne!(
            created.match_id,
            issue_match(&key(1), 3, 10).unwrap().match_id
        );
        let claims = |seat, team_size| Claims {
            role: Role::Player { seat },
            team_size,
            ..CLAIMS
        };
        assert!(claims(1, 1).is_playable());
        assert!(!claims(2, 1).is_playable(), "seat beyond the match");
        assert!(!claims(0, 0).is_playable());
        assert!(!claims(0, MAX_TEAM as u8 + 1).is_playable());
    }

    #[test]
    fn keys_must_be_long_enough_and_hex_round_trips() {
        assert!(TicketKey::new(vec![0; MIN_KEY - 1]).is_none());
        assert!(TicketKey::from_hex(&"ab".repeat(MIN_KEY)).is_some());
        assert!(TicketKey::from_hex(&"ab".repeat(MIN_KEY - 1)).is_none());
        assert!(TicketKey::from_hex("xyz").is_none());
        assert_eq!(
            from_hex(&to_hex(&[0, 1, 0xfe, 0xff])),
            Some(vec![0, 1, 0xfe, 0xff])
        );
        assert_eq!(from_hex("abc"), None);
        assert_eq!(from_hex("é1"), None);
        assert_ne!(
            TicketKey::random().issue(&CLAIMS),
            TicketKey::random().issue(&CLAIMS)
        );
        assert_eq!(format!("{:?}", key(1)), "TicketKey(..)", "keys never print");
    }

    #[test]
    fn the_draw_gives_every_open_map_alike_and_no_other() {
        let drawn = |map| (0..1000).filter(|&roll| MapId::drawn(roll) == map).count();
        assert_eq!(drawn(MapId::Colosseum), 500);
        assert_eq!(drawn(MapId::DrownedCathedral), 500);
        assert_eq!(drawn(MapId::CandleCrypt), 0);
        for closed in MapId::ALL {
            let maps = MapId::ALL.map(|map| (map, map != closed));
            assert!((0..100).all(|roll| MapId::draw(&maps, roll) != closed));
        }
        let none = MapId::ALL.map(|map| (map, false));
        assert_eq!(MapId::draw(&none, 7), MapId::Colosseum);
        assert_eq!(MapId::drawn(u64::MAX), MapId::drawn(u64::MAX));
    }

    #[test]
    fn a_map_has_one_name_on_the_wire_and_in_the_table() {
        for map in MapId::ALL {
            let name = serde_json::to_value(map).unwrap();
            assert_eq!(name, map.id());
            assert_eq!(serde_json::from_value::<MapId>(name).unwrap(), map);
        }
    }

    #[test]
    fn custom_match_settings_are_versioned_bounded_and_signed() {
        let valid = MatchSettings {
            version: MATCH_SETTINGS_VERSION,
            map: MapId::Colosseum,
            round_seconds: 600,
            allow_spectators: true,
        };
        assert!(valid.is_valid());
        assert_eq!(valid.round_ticks(), 600 * TICKS_PER_SECOND);
        assert_eq!(MapId::from_id("colosseum"), Some(MapId::Colosseum));
        assert_eq!(MapId::from_id("../secret"), None);

        let bad_version = MatchSettings {
            version: MATCH_SETTINGS_VERSION + 1,
            ..valid
        };
        let bad_seconds = MatchSettings {
            round_seconds: 123,
            ..valid
        };
        let no_specs = MatchSettings {
            allow_spectators: false,
            ..valid
        };
        assert!(!bad_version.is_valid());
        assert!(!bad_seconds.is_valid());
        assert!(issue_custom_match(&key(1), 2, bad_version, 100).is_none());
        assert!(issue_custom_match(&key(1), 2, bad_seconds, 100).is_none());
        assert!(issue_custom_match_with_spectators(&key(1), 2, no_specs, 1, 100).is_none());

        let created = issue_custom_match_with_spectators(&key(1), 2, valid, 2, 100).unwrap();
        assert_eq!(created.tickets.len(), 4);
        assert_eq!(created.spectator_tickets.len(), 2);
        for (seat, ticket) in created.tickets.iter().enumerate() {
            let bytes = from_hex(ticket).unwrap();
            assert!(bytes.len() <= MAX_TICKET);
            let claims = key(1).verify(&bytes, 0).unwrap();
            assert_eq!(claims.seat(), Some(seat));
            assert!(!claims.is_spectator());
            assert_eq!(claims.settings, Some(valid));
            assert!(claims.is_playable());
        }
        for spec_ticket in &created.spectator_tickets {
            let bytes = from_hex(spec_ticket).unwrap();
            assert!(bytes.len() <= MAX_TICKET);
            let claims = key(1).verify(&bytes, 0).unwrap();
            assert_eq!(claims.seat(), None);
            assert!(claims.is_spectator());
            assert!(claims.is_valid());
            assert!(!claims.is_playable(), "spectator ticket is never playable");
        }
        assert!(
            !Claims {
                role: Role::Spectator,
                settings: Some(no_specs),
                ..CLAIMS
            }
            .is_valid(),
            "spectator ticket invalid when match forbids spectators"
        );
        assert!(
            !Claims {
                settings: Some(bad_seconds),
                ..CLAIMS
            }
            .is_playable()
        );
    }

    #[test]
    fn hub_tickets_name_a_world_and_nothing_of_a_match() {
        let handle = Handle::new("Rook", 7);
        let ticket = issue_hub(
            &key(1),
            0xAB,
            42,
            Holder {
                account: Some(5),
                handle,
                admin: true,
                class: None,
                stats: None,
                cosmetics: Cosmetics::default(),
            },
            1_000,
        );
        let claims = key(1).verify(&ticket, 0).unwrap();
        assert!(claims.is_hub() && claims.is_valid());
        assert_eq!(
            (claims.match_id, claims.player, claims.team_size),
            (0xAB, 42, 0)
        );
        assert_eq!(claims.seat(), None);
        assert!(!claims.is_spectator());
        assert!(claims.admin && claims.handle == handle);
        // Guests are never admins; account 0 is a guest.
        let guest = issue_hub(
            &key(1),
            1,
            2,
            Holder {
                account: Some(0),
                handle: None,
                admin: true,
                class: None,
                stats: None,
                cosmetics: Cosmetics::default(),
            },
            1_000,
        );
        let guest = key(1).verify(&guest, 0).unwrap();
        assert!(guest.account.is_none() && !guest.admin && guest.is_valid());
        // A hub ticket with a team size or settings is not one the door issues.
        let hub = Claims {
            role: Role::Hub,
            team_size: 0,
            settings: None,
            ..CLAIMS
        };
        assert!(hub.is_valid());
        assert!(
            !Claims {
                team_size: 1,
                ..hub.clone()
            }
            .is_valid()
        );
        assert!(
            !Claims {
                settings: Some(MatchSettings::default()),
                ..hub.clone()
            }
            .is_valid()
        );
        // A match ticket still needs a team.
        assert!(
            !Claims {
                team_size: 0,
                ..CLAIMS
            }
            .is_valid()
        );
    }

    #[test]
    fn directory_signatures_bind_the_key_the_label_and_the_body() {
        let tag = key(1).sign("world-directory", b"{}");
        assert!(key(1).verify_signed("world-directory", b"{}", &tag));
        assert!(!key(2).verify_signed("world-directory", b"{}", &tag));
        assert!(!key(1).verify_signed("other", b"{}", &tag));
        assert!(!key(1).verify_signed("world-directory", b"{ }", &tag));
        assert!(!key(1).verify_signed("world-directory", b"{}", "zz"));
        assert!(!key(1).verify_signed("world-directory", b"{}", &tag[..10]));
    }

    /// Each seat's build travels signed in every seat's ticket (ADR 0168):
    /// a missing one is no points, one over the budget is never issued, and
    /// signed claims with one do not verify.
    #[test]
    fn seat_builds_are_issued_signed_and_checked() {
        let build = |cast_speed, crit, defense| StatPoints {
            cast_speed,
            crit,
            defense,
            ruin: 0,
        };
        let budget = arena_sim::data::CombatData::embedded().rules().stats.points as u8;
        let all_in = build(0, budget, 0);
        let over = build(1, budget, 0);
        let created = issue_match_with_builds(
            &key(1),
            2,
            &[Class::PlagueDoctor],
            &[build(1, 2, 3), StatPoints::NONE, all_in],
            1,
            100,
        )
        .unwrap();
        for ticket in created.tickets.iter().chain(&created.spectator_tickets) {
            let bytes = from_hex(ticket).unwrap();
            let claims = key(1).verify(&bytes, 0).unwrap();
            assert!(claims.is_valid());
            assert_eq!(
                claims.seat_stats(),
                Some(vec![
                    build(1, 2, 3),
                    StatPoints::NONE,
                    all_in,
                    StatPoints::NONE
                ])
            );
            // Any other build under the same signature is refused.
            let plain = postcard::to_allocvec(&claims).unwrap();
            let mut edited = claims.clone();
            edited.stats = SeatStats::new(&[build(3, 2, 1)]).unwrap();
            let mut forged = postcard::to_allocvec(&edited).unwrap();
            forged.extend_from_slice(&bytes[plain.len()..]);
            assert_eq!(key(1).verify(&forged, 0), Err(TicketError::BadSignature));
        }
        // Never issued: over the budget, or more builds than seats.
        assert!(issue_match_with_builds(&key(1), 1, &[], &[over], 0, 100).is_none());
        assert!(issue_match_with_builds(&key(1), 1, &[], &[all_in; 3], 0, 100).is_none());
        assert!(SeatStats::new(&[over]).is_none());
        // Signed all the same (a leaked key, a bug): it does not decode.
        let bad = Claims {
            stats: SeatStats([WireStats(over); MAX_TEAM * 2]),
            ..CLAIMS
        };
        assert!(!bad.is_valid());
        assert_eq!(
            key(1).verify(&key(1).issue(&bad), 0),
            Err(TicketError::Malformed)
        );
        // A build on a seat past the match's, or on a hub ticket.
        let mut past = [WireStats(StatPoints::NONE); MAX_TEAM * 2];
        past[4] = WireStats(all_in);
        assert!(
            !Claims {
                stats: SeatStats(past),
                ..CLAIMS
            }
            .is_valid()
        );
        let hub = Claims {
            role: Role::Hub,
            team_size: 0,
            ..CLAIMS
        };
        assert!(hub.is_valid());
        assert!(
            !Claims {
                stats: SeatStats::new(&[all_in]).unwrap(),
                ..hub
            }
            .is_valid()
        );
        // Plain matches have none.
        let plain = issue_match(&key(1), 1, 100).unwrap();
        let claims = key(1)
            .verify(&from_hex(&plain.tickets[0]).unwrap(), 0)
            .unwrap();
        assert_eq!(claims.seat_stats(), Some(vec![StatPoints::NONE; 2]));
        // Twenty-four bytes, whatever the builds: the largest claims there are
        // (every class's glows, full custom settings) still fit.
        assert_eq!(postcard::to_allocvec(&bad.stats).unwrap().len(), 24);
        let id = |c: char| format!("g{}", c.to_string().repeat(arena_protocol::MAX_ITEM_ID - 1));
        let largest = key(1).issue(&Claims {
            match_id: u64::MAX,
            player: u64::MAX,
            expires: u64::MAX,
            settings: Some(MatchSettings::default()),
            account: Some(u64::MAX),
            handle: Handle::new("abcdefghijklmnop", 9999),
            admin: true,
            stats: SeatStats([WireStats(all_in); MAX_TEAM * 2]),
            cosmetics: Cosmetics {
                name: arena_protocol::DisplayName::new("abcdefghijklmnop"),
                title: Some(id('t')),
                glows: Class::ALL
                    .into_iter()
                    .flat_map(|class| {
                        [false, true].map(|off| arena_protocol::WornGlow {
                            class: arena_protocol::WireClass(class),
                            off,
                            glow: id('x'),
                        })
                    })
                    .collect(),
            },
            ..CLAIMS
        });
        println!("largest ticket: {} of {MAX_TICKET} bytes", largest.len());
        assert!(largest.len() <= MAX_TICKET, "{} bytes", largest.len());
    }

    /// Each seat's class travels signed in every seat's ticket (ADR 0095):
    /// the server issues only classes a seat may play, a missing one is the
    /// default class, and claims naming anything else are refused.
    #[test]
    fn seat_classes_are_issued_signed_and_checked() {
        assert_eq!(seat_class(None), Ok(Class::DEFAULT));
        assert_eq!(seat_class(Some("plaguedoctor")), Ok(Class::PlagueDoctor));
        assert_eq!(seat_class(Some("test")), Ok(Class::Test));
        // A test fixture is seated by id on the development path, never
        // offered at the door (ADR 0099).
        assert_eq!(seat_class(Some("test_melee")), Ok(Class::TestMelee));
        assert_eq!(
            offered_class(Some("test_melee")),
            Err(ClassError::NotOffered(Class::TestMelee))
        );
        assert_eq!(
            custom_class(Some("test_melee")),
            Err(ClassError::NotOffered(Class::TestMelee))
        );
        // A player who chose none plays the player default (slice 4.1).
        assert_eq!(offered_class(None), Ok(Class::PLAYER_DEFAULT));
        assert_eq!(custom_class(None), Ok(Class::PLAYER_DEFAULT));
        // The test class: custom lobbies only (slice 4.1).
        assert_eq!(custom_class(Some("test")), Ok(Class::Test));
        assert_eq!(
            offered_class(Some("test")),
            Err(ClassError::CustomOnly(Class::Test))
        );
        assert_eq!(offered_class(Some("plaguedoctor")), Ok(Class::PlagueDoctor));
        // Playable since its bots play its kit (ADR 0126).
        assert_eq!(offered_class(Some("gladiator")), Ok(Class::Gladiator));
        assert_eq!(offered_class(Some("nightblade")), Ok(Class::Nightblade));
        // A class whose kit is not built yet would be refused; every
        // roster class is offered since the Wildkeeper, the Bloodbinder
        // and the Tidesinger.
        assert_eq!(offered_class(Some("bloodbinder")), Ok(Class::Bloodbinder));
        assert_eq!(offered_class(Some("wildkeeper")), Ok(Class::Wildkeeper));
        assert_eq!(
            seat_class(Some("paladin")),
            Err(ClassError::Unknown("paladin".into()))
        );
        assert_eq!(seat_class(Some("gladiator")), Ok(Class::Gladiator));
        assert_eq!(seat_class(Some("nightblade")), Ok(Class::Nightblade));
        assert_eq!(seat_class(Some("tidesinger")), Ok(Class::Tidesinger));

        let created = issue_match_with_classes(
            &key(1),
            2,
            &[Class::PlagueDoctor, Class::Test, Class::PlagueDoctor],
            1,
            100,
        )
        .unwrap();
        for ticket in created.tickets.iter().chain(&created.spectator_tickets) {
            let claims = key(1).verify(&from_hex(ticket).unwrap(), 0).unwrap();
            assert!(claims.is_valid());
            // The fourth seat was given none: the default class.
            assert_eq!(
                claims.seat_classes(),
                Some(vec![
                    Class::PlagueDoctor,
                    Class::Test,
                    Class::PlagueDoctor,
                    Class::DEFAULT
                ])
            );
        }
        // More classes than seats issue nothing (a class nobody may play
        // would too; every roster class is playable now).
        assert!(issue_match_with_classes(&key(1), 1, &[Class::Test; 3], 0, 100).is_none());
        // Plain matches and hub worlds are the default class throughout.
        let plain = issue_match(&key(1), 1, 100).unwrap();
        let claims = key(1)
            .verify(&from_hex(&plain.tickets[0]).unwrap(), 0)
            .unwrap();
        assert_eq!(claims.seat_classes(), Some(vec![Class::DEFAULT; 2]));
        let hub = key(1)
            .verify(&issue_hub(&key(1), 5, 6, Holder::default(), 100), 0)
            .unwrap();
        assert!(hub.is_valid());
        assert_eq!(hub.seat_classes(), Some(Vec::new()));

        // Claims the server never issues are refused: an index past the
        // last class, a class on a seat past the match's, and a hub ticket
        // with a class.
        let claims = key(1)
            .verify(&from_hex(&plain.tickets[0]).unwrap(), 0)
            .unwrap();
        let mut bytes = [Class::DEFAULT.index(); MAX_TEAM * 2];
        for (seat, index) in [
            (0, u8::try_from(Class::ALL.len()).unwrap()),
            (2, Class::PlagueDoctor.index()),
        ] {
            let mut bad = bytes;
            bad[seat] = index;
            let bad = Claims {
                classes: SeatClasses(bad),
                ..claims.clone()
            };
            assert!(!bad.is_valid(), "seat {seat} class {index}");
            assert_eq!(bad.seat_classes(), None);
        }
        bytes[0] = Class::PlagueDoctor.index();
        assert!(
            !Claims {
                classes: SeatClasses(bytes),
                ..hub.clone()
            }
            .is_valid()
        );
        assert!(
            Claims {
                classes: SeatClasses(bytes),
                ..claims.clone()
            }
            .is_valid()
        );
    }
}
