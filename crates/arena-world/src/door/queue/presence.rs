//! Who is online and where, exchanged with the worlds' directory.

use super::*;

/// Where a player is, for their friends (social-identity step 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::door) enum Presence {
    Offline,
    Online,
    Searching,
    InLobby,
    /// Got a match ticket within [`IN_MATCH`] and the world server has not
    /// reported the match ended (shown unless searching right now).
    InMatch,
}

impl Presence {
    pub(in crate::door) fn id(self) -> &'static str {
        match self {
            Presence::Offline => "offline",
            Presence::Online => "online",
            Presence::Searching => "searching",
            Presence::InLobby => "in_lobby",
            Presence::InMatch => "in_match",
        }
    }
}

/// How long after a match ticket a player counts as in a match at most: a
/// round (20 min) and a little. Sooner when the world server reports the
/// match ended (`--world-status`); this is the fallback without an answer.
pub(super) const IN_MATCH: Duration = Duration::from_secs(21 * 60);

/// Drops `conn` from the account index.
pub(super) fn unindex(
    by_account: &mut HashMap<u64, Vec<QueueConn>>,
    holders: &HashMap<QueueConn, Holder>,
    conn: QueueConn,
) {
    let Some(account) = holders.get(&conn).and_then(|holder| holder.account) else {
        return;
    };
    if let Some(conns) = by_account.get_mut(&account) {
        conns.retain(|held| *held != conn);
        if conns.is_empty() {
            by_account.remove(&account);
        }
    }
}

pub(super) fn presence(
    mm: &Matchmaker,
    by_account: &HashMap<u64, Vec<QueueConn>>,
    matched_at: &HashMap<QueueConn, Instant>,
    now: Instant,
    account: u64,
) -> Presence {
    by_account
        .get(&account)
        .into_iter()
        .flatten()
        .map(|conn| {
            if mm.is_searching(*conn) {
                Presence::Searching
            } else if matched_at
                .get(conn)
                .is_some_and(|at| now.saturating_duration_since(*at) < IN_MATCH)
            {
                Presence::InMatch
            } else if mm.in_custom_lobby(*conn) {
                Presence::InLobby
            } else {
                Presence::Online
            }
        })
        .max_by_key(|presence| match presence {
            Presence::Offline => 0,
            Presence::Online => 1,
            Presence::InLobby => 2,
            Presence::Searching => 3,
            Presence::InMatch => 4,
        })
        .unwrap_or(Presence::Offline)
}

/// The instance directory exchange with the world server (ADR 0057): at
/// most one in flight, and world tickets held until an exchange started
/// after their placement answers, so the world server knows the new
/// player's blocks before the page connects.
#[derive(Default)]
pub(super) struct DirectoryState {
    /// The last exchange started.
    pub(super) generation: u64,
    in_flight: bool,
    /// The last request's clock, so the next is always later.
    last_ms: u64,
    /// The world server is stopping: place nobody new.
    pub(super) draining: bool,
    /// Tickets waiting for an answer to an exchange started after them.
    pub(super) held: Vec<Held>,
    /// When the last exchange started and the last answer came.
    started_at: Option<std::time::Instant>,
    answered_at: Option<std::time::Instant>,
    /// Whether the last request listed anyone: when everyone has left, one
    /// more exchange tells the world server so.
    pub(super) listed_anyone: bool,
}

pub(super) struct Held {
    after: u64,
    pub(super) conn: QueueConn,
    message: ToClient,
    pub(super) at: std::time::Instant,
}

/// Exchanges start at most this often (a burst of joins shares one).
pub(super) const DIRECTORY_GAP: std::time::Duration = std::time::Duration::from_millis(200);

impl DirectoryState {
    pub(super) fn hold(&mut self, conn: QueueConn, message: ToClient, now: std::time::Instant) {
        self.held.push(Held {
            after: self.generation + 1,
            conn,
            message,
            at: now,
        });
    }

    pub(super) fn drop_held(&mut self, conn: QueueConn) {
        self.held.retain(|held| held.conn != conn);
    }

    /// Held tickets older than the confirmation window (the world server
    /// has not answered since they were placed): their connections.
    pub(super) fn expire(&mut self, now: std::time::Instant) -> Vec<QueueConn> {
        let (old, young): (Vec<_>, Vec<_>) = std::mem::take(&mut self.held)
            .into_iter()
            .partition(|held| now.duration_since(held.at) >= crate::door::worlds::CONFIRM_WITHIN);
        self.held = young;
        old.into_iter().map(|held| held.conn).collect()
    }

    /// Whether the directory answered within the confirmation window (or
    /// has not been asked that long).
    pub(super) fn answered_lately(&self, now: std::time::Instant) -> bool {
        let within =
            |at: std::time::Instant| now.duration_since(at) < crate::door::worlds::CONFIRM_WITHIN;
        self.answered_at.is_some_and(within) || self.started_at.is_none_or(within)
    }

    /// Whether an exchange may start now: none in flight, and none started
    /// within [`DIRECTORY_GAP`] (the tick or the answer starts the next).
    pub(super) fn may_start(&self, now: std::time::Instant) -> bool {
        !self.in_flight
            && self
                .started_at
                .is_none_or(|at| now.duration_since(at) >= DIRECTORY_GAP)
    }

    /// Starts an exchange when [`Self::may_start`].
    pub(super) fn start(
        &mut self,
        door: &Arc<Door>,
        worlds: &Worlds,
        hidden: impl Fn(QueueConn, QueueConn) -> bool,
    ) {
        let now = std::time::Instant::now();
        if !self.may_start(now) {
            return;
        }
        let (Some(client), Some(base)) =
            (door.world_status.clone(), door.config.world_status.clone())
        else {
            return;
        };
        let request = self.request(now, worlds, hidden);
        let generation = self.generation;
        let door = door.clone();
        tokio::spawn(async move {
            let reply = exchange(&door, &client, &base, &request).await;
            if reply.is_none() {
                warn_directory_unanswered();
            }
            let _ = door
                .queue
                .send(Command::Directory { generation, reply })
                .await;
        });
    }

    /// Begins exchange `generation + 1`: its request, with a clock that
    /// only rises.
    pub(super) fn request(
        &mut self,
        now: std::time::Instant,
        worlds: &Worlds,
        hidden: impl Fn(QueueConn, QueueConn) -> bool,
    ) -> crate::worlds::DirectoryRequest {
        self.generation += 1;
        self.in_flight = true;
        self.started_at = Some(now);
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        self.last_ms = now_ms.max(self.last_ms + 1);
        let players = worlds.placed_players();
        self.listed_anyone = !players.is_empty();
        crate::worlds::DirectoryRequest {
            now_ms: self.last_ms,
            blocks: worlds.block_pairs(hidden),
            players: Some(players),
        }
    }

    /// Exchange `generation` answered (`answered`) or failed: the tickets
    /// an answer releases (none on failure: they wait for the next).
    pub(super) fn finished(
        &mut self,
        generation: u64,
        answered: bool,
        now: std::time::Instant,
    ) -> Vec<(QueueConn, ToClient)> {
        if generation == self.generation {
            self.in_flight = false;
        }
        if !answered {
            return Vec::new();
        }
        self.answered_at = Some(now);
        let (ready, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.held)
            .into_iter()
            .partition(|held| held.after <= generation);
        self.held = waiting;
        ready
            .into_iter()
            .map(|held| (held.conn, held.message))
            .collect()
    }
}

/// Unanswered directory exchanges leave hub tickets waiting: say so, at
/// most once a minute (apart from match checks, which have their own).
fn warn_directory_unanswered() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = unix_now();
    let last = LAST.load(Ordering::Relaxed);
    if now >= last + 60
        && LAST
            .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    {
        tracing::warn!("the world server did not answer the hub directory; check --world-status");
    }
}

/// One signed `POST /worlds/report`, bounded by a few seconds.
async fn exchange(
    door: &Door,
    client: &reqwest::Client,
    base: &str,
    request: &crate::worlds::DirectoryRequest,
) -> Option<crate::worlds::DirectoryReply> {
    let body = serde_json::to_vec(request).ok()?;
    let tag = door.config.key.sign(crate::worlds::DIRECTORY_LABEL, &body);
    let url = format!("{}/worlds/report", base.trim_end_matches('/'));
    let reply = client
        .post(url)
        .header(crate::worlds::DIRECTORY_SIGNATURE, tag)
        .header("content-type", "application/json")
        .timeout(std::time::Duration::from_secs(3))
        .body(body)
        .send()
        .await
        .ok()?;
    if !reply.status().is_success() {
        return None;
    }
    reply.json().await.ok()
}

/// The connections to join beside when a follow was asked for: the
/// friend's (an accepted friend of the account this tab is logged into),
/// or a party-mate's by name; nobody else (no following strangers).
/// `None` when no follow was asked; the friend's account rides along.
pub(super) fn followed_conns(
    follow: Option<(String, Option<u64>)>,
    account: Option<u64>,
    holder: &Holder,
    by_account: &HashMap<u64, Vec<QueueConn>>,
    party: &[QueueConn],
    holders: &HashMap<QueueConn, Holder>,
) -> Option<(Vec<QueueConn>, Option<u64>)> {
    let (name, friend) = follow?;
    // A friend found for an account this tab has since logged out of no
    // longer counts.
    let friend = friend.filter(|_| account.is_some() && holder.account == account);
    let mut found: Vec<QueueConn> = friend
        .and_then(|account| by_account.get(&account))
        .cloned()
        .unwrap_or_default();
    found.extend(party.iter().copied().filter(|mate| {
        holders
            .get(mate)
            .and_then(|h| h.handle)
            .is_some_and(|h| h.to_string().eq_ignore_ascii_case(&name))
    }));
    Some((found, friend))
}
