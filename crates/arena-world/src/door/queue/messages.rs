//! The JSON messages of the queue's WebSocket, both ways.

use super::*;

/// A build as the browser asks for it (ADR 0168). Wider than a build holds,
/// so a negative or huge number is refused `invalid_stats` rather than as an
/// unreadable message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AskedStats {
    cast_speed: i64,
    crit: i64,
    defense: i64,
    ruin: i64,
}

impl AskedStats {
    /// The build, if it is within the budget; never trimmed to it.
    pub(super) fn checked(self) -> Option<StatPoints> {
        let stats = StatPoints {
            cast_speed: u8::try_from(self.cast_speed).ok()?,
            crit: u8::try_from(self.crit).ok()?,
            defense: u8::try_from(self.defense).ok()?,
            ruin: u8::try_from(self.ruin).ok()?,
        };
        stats.is_valid().then_some(stats)
    }
}

/// Empty structs rather than unit variants, so extra fields are refused.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum FromClient {
    Hello {
        guest: String,
    },
    CreateParty {},
    JoinParty {
        code: String,
    },
    LeaveParty {},
    Queue {
        mode: String,
        /// The class to play (a data id, ADR 0097); kept for the
        /// connection's later matches too.
        #[serde(default)]
        class: Option<String>,
        #[serde(default)]
        stats: Option<AskedStats>,
    },
    Cancel {},
    Accept {},
    Decline {},
    CreateLobby {
        #[serde(default)]
        mode: Option<String>,
        #[serde(default)]
        class: Option<String>,
        #[serde(default)]
        stats: Option<AskedStats>,
    },
    JoinLobby {
        code: String,
        #[serde(default)]
        class: Option<String>,
        #[serde(default)]
        stats: Option<AskedStats>,
    },
    LeaveLobby {},
    SetLobbySlot {
        slot: LobbySlot,
    },
    MoveLobbyMember {
        member: u32,
        slot: LobbySlot,
    },
    KickLobbyMember {
        member: u32,
    },
    TransferLobbyHost {
        member: u32,
    },
    SetLobbyMode {
        mode: String,
    },
    SetLobbySettings {
        settings: MatchSettings,
    },
    StartLobby {},
    /// Invite a friend (by `Name#1234`) to this player's lobby or party.
    Invite {
        handle: String,
    },
    /// Chat (`door/chat.rs`): text to `public`, `match`, `team` or
    /// `spectator`. The door sets who it is from.
    Chat {
        channel: String,
        text: String,
    },
    /// Chat to a friend by `Name#1234`.
    Whisper {
        to: String,
        text: String,
    },
    /// Stop (or resume) hearing a player's chat, on this connection.
    Ignore {
        handle: String,
    },
    Unignore {
        handle: String,
    },
    /// Enter a hub world on the world server (ADR 0057), beside a friend or
    /// party-mate (`Name#1234`) when given: answered with a `world` ticket.
    WorldJoin {
        #[serde(default)]
        friend: Option<String>,
    },
    /// Leave the hub world (the page closes its world connection).
    WorldLeave {},
    /// Challenge the player named `handle` (`Name#1234`) in this player's
    /// hub world to a 1v1 (ADR 0060).
    Challenge {
        handle: String,
        #[serde(default)]
        class: Option<String>,
        #[serde(default)]
        stats: Option<AskedStats>,
    },
    /// Answer the challenge from the player named `from`.
    AnswerChallenge {
        from: String,
        accept: bool,
        #[serde(default)]
        class: Option<String>,
        #[serde(default)]
        stats: Option<AskedStats>,
    },
    /// Take back this player's open challenge.
    WithdrawChallenge {},
    /// Play `class` (a data id) in this connection's next matches (ADR
    /// 0097): checked like the `class` of an entry request, and answered
    /// only with a refusal.
    SetClass {
        class: String,
    },
    /// Play with the build `stats` in this connection's next matches (ADR
    /// 0164): checked like the `stats` of an entry request, and answered
    /// only with a refusal.
    SetStats {
        stats: AskedStats,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToClient {
    /// The player's party: its invite code (none when on their own), size,
    /// whether this player leads it, and the queue it is in.
    Party {
        code: Option<String>,
        members: usize,
        leader: bool,
        queue: Option<String>,
        /// The other members' handles, leader first; `null` for one the
        /// door cannot name. The page shows them as teammates.
        mates: Vec<Option<String>>,
    },
    /// A ranked match changed this account's rating in `queue` (ADR 0089);
    /// `standing` is what it counted as (a leaver's loss).
    Rated {
        queue: String,
        standing: String,
        before: crate::door::ranked::Shown,
        after: crate::door::ranked::Shown,
    },
    /// A rewarded match paid this account (ADR 0090): experience (its level
    /// before and after), currencies, bonuses and the drop, if any.
    Rewarded {
        match_id: String,
        experience: u64,
        before: crate::economy::Level,
        after: crate::economy::Level,
        marks: u64,
        glory: u64,
        materials: u64,
        first_win: bool,
        streak: u32,
        glory_capped: bool,
        wallet: crate::door::rewards::Wallet,
        drop: Option<crate::door::rewards::ShownDrop>,
    },
    /// A party member, `from`, found `drop` (the user's choice,
    /// 2026-12-11): told to the rest of the party only, never the town
    /// (ADR 0090), so each member's chat shows what the others got.
    PartyDrop {
        from: String,
        drop: crate::door::rewards::ShownDrop,
    },
    /// Searching: `waiting` players (including this party) want `mode`;
    /// this search has run `waited_ms`; recent matches took about
    /// `expected_ms` to find (`None` until there have been a few).
    Queued {
        mode: String,
        waiting: usize,
        waited_ms: u64,
        expected_ms: Option<u64>,
    },
    /// A match is ready: accept within `remaining_ms`. Sent again whenever
    /// someone accepts.
    ReadyCheck {
        mode: String,
        accepted: usize,
        total: usize,
        /// Whether this player has accepted.
        you: bool,
        remaining_ms: u64,
    },
    /// Someone else did not confirm; back at the front of the queue.
    Requeued {
        mode: String,
    },
    /// The party is no longer searching, and why.
    Stopped {
        reason: String,
    },
    /// A request was turned down; nothing changed.
    Refused {
        code: String,
    },
    /// This player's seat (or watch-only spectator pass): join `server` with
    /// `ticket` (hex). The match id (hex), seat and spectator flag are for
    /// display and bug reports; the signed ticket decides.
    Match {
        mode: String,
        match_id: String,
        seat: usize,
        #[serde(default)]
        spectator: bool,
        server: String,
        ticket: String,
        expires: u64,
    },
    /// Current state of the player's private custom lobby.
    Lobby(LobbyView),
    /// The player left or was removed from their private custom lobby.
    LobbyLeft {
        reason: String,
    },
    Error {
        code: String,
        message: String,
    },
    /// A friend invites this player: `kind` is `party` or `lobby`, and
    /// `code` joins it with `join_party` / `join_lobby`.
    Invite {
        from: String,
        kind: String,
        code: String,
    },
    /// The invite reached `to` (on at least one open connection).
    InviteSent {
        to: String,
    },
    /// No longer in the hub: `left`, `match` when a ticket took them, or
    /// `renamed` (the page asks again for a place under the new name).
    HubLeft {
        reason: String,
    },
    /// A place in hub world `instance` (hex): join `server` with `ticket`
    /// (hex), a `Role::Hub` ticket, until `expires` (ADR 0057).
    World {
        instance: String,
        server: String,
        ticket: String,
        expires: u64,
    },
    /// The player's display name, title or weapon glows changed while it
    /// is in a hub world (ADR 0151): a fresh ticket for the same world and
    /// player, which the page hands its world connection
    /// (`ClientMessage::Restyle`) so everyone there sees the change at
    /// once, without leaving.
    Restyle {
        ticket: String,
    },
    /// `from` challenges this player to a 1v1; answer within
    /// `remaining_ms` (ADR 0060).
    Challenged {
        from: String,
        remaining_ms: u64,
    },
    /// The challenge reached `to`.
    ChallengeSent {
        to: String,
    },
    /// The challenge between this player and `with` closed without a match:
    /// `declined`, `expired`, `withdrawn`, `left` or `busy`.
    ChallengeEnded {
        with: String,
        reason: String,
    },
    /// Friend requests or friendships changed: fetch `/api/friends`.
    FriendsChanged {},
    /// A chat message. `from` and `admin` are the door's, never the
    /// sender's claim; `to` is set on the sender's copy of a whisper.
    Chat {
        channel: String,
        from: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
        admin: bool,
        text: String,
    },
}

impl ToClient {
    pub(super) fn error(code: &str, message: &str) -> Self {
        Self::Error {
            code: code.into(),
            message: message.into(),
        }
    }
    pub(super) fn party(view: PartyView, mates: Vec<Option<String>>) -> Self {
        Self::Party {
            code: view.code,
            members: view.members,
            leader: view.leader,
            queue: view.queue.map(|mode| mode.id().into()),
            mates,
        }
    }
}

/// The guest id: 32 hex digits.
pub(super) fn parse_guest(text: &str) -> Option<Guest> {
    (text.len() == 32 && text.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| u128::from_str_radix(text, 16).ok())
        .flatten()
}
