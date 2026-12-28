//! Chat, ignoring, invites and challenges between players.

use super::*;

/// Players one connection may ignore.
const MAX_IGNORED: usize = 200;
/// Outbox slots chat leaves free, so a busy channel never pushes out a
/// ticket or ready check.
const CHAT_RESERVE: usize = 8;

/// Who said something, independent of the name shown: ignores and mutes
/// follow this, so renaming or sharing a guest number changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Speaker {
    Account(u64),
    Guest(Guest),
}

/// Chat state the matchmaker task keeps per connection.
#[derive(Default)]
pub(super) struct ChatState {
    /// Each connection's guest id.
    pub(super) guests: HashMap<QueueConn, Guest>,
    /// Accounts whose connections were logged out (still muted).
    pub(super) formerly: HashMap<QueueConn, u64>,
    /// Each connection's last seat, and the connections seated per match.
    pub(super) seats: HashMap<QueueConn, ChatSeat>,
    pub(super) members: HashMap<u64, Vec<QueueConn>>,
    /// Speakers each connection ignores, with the handle used to ignore.
    ignores: HashMap<QueueConn, HashMap<Speaker, String>>,
    /// Accounts each connection's account blocked.
    pub(super) blocks: HashMap<QueueConn, HashSet<u64>>,
    /// `public` allowance per account, across its tabs.
    pub(super) public: HashMap<u64, ChatBudget>,
}

impl ChatState {
    pub(super) fn seat(&mut self, conn: QueueConn, seat: ChatSeat) {
        self.unseat(conn);
        self.members.entry(seat.match_id).or_default().push(conn);
        self.seats.insert(conn, seat);
    }

    /// Matches whose seats are all past the in-match window.
    pub(super) fn stale_matches(&self, now: Instant) -> Vec<u64> {
        self.members
            .iter()
            .filter(|(_, conns)| {
                conns.iter().all(|conn| {
                    self.seats
                        .get(conn)
                        .is_none_or(|seat| now.saturating_duration_since(seat.at) >= IN_MATCH)
                })
            })
            .map(|(id, _)| *id)
            .collect()
    }

    /// Unseats everyone still seated in `match_id`, returning them.
    pub(super) fn end_match(&mut self, match_id: u64) -> Vec<QueueConn> {
        let conns = self.members.remove(&match_id).unwrap_or_default();
        for conn in &conns {
            self.seats.remove(conn);
        }
        conns
    }

    fn unseat(&mut self, conn: QueueConn) {
        if let Some(old) = self.seats.remove(&conn)
            && let Some(list) = self.members.get_mut(&old.match_id)
        {
            list.retain(|other| *other != conn);
            if list.is_empty() {
                self.members.remove(&old.match_id);
            }
        }
    }

    fn speaker(&self, conn: QueueConn, holder: &Holder) -> Option<Speaker> {
        match holder.account {
            Some(account) => Some(Speaker::Account(account)),
            None => self.guests.get(&conn).copied().map(Speaker::Guest),
        }
    }

    pub(super) fn forget(&mut self, conn: QueueConn) {
        self.unseat(conn);
        self.guests.remove(&conn);
        self.formerly.remove(&conn);
        self.ignores.remove(&conn);
        self.blocks.remove(&conn);
    }
}

/// What chat routing reads from the matchmaker task. One rule keeps
/// spectators from feeding players (ghosting): a player in a live match
/// hears only `match` and `team`, and only players of that match post there.
pub(super) struct Chat<'a> {
    pub(super) mm: &'a Matchmaker,
    pub(super) worlds: &'a Worlds,
    pub(super) conns: &'a Senders,
    pub(super) holders: &'a HashMap<QueueConn, Holder>,
    pub(super) state: &'a ChatState,
    pub(super) muted: &'a std::sync::Mutex<HashMap<u64, Instant>>,
    pub(super) now: Instant,
}

impl Chat<'_> {
    /// `conn`'s seat in a match still under way, if any.
    pub(super) fn seat(&self, conn: QueueConn) -> Option<ChatSeat> {
        self.state.seats.get(&conn).copied().filter(|seat| {
            self.now.saturating_duration_since(seat.at) < IN_MATCH && !self.mm.is_searching(conn)
        })
    }

    /// Whether `conn` plays (not watches) in a live match.
    fn playing(&self, conn: QueueConn) -> bool {
        self.seat(conn).is_some_and(|seat| seat.team.is_some())
    }

    /// The live match's seated connections whose team (`Some` for players,
    /// `None` for spectators) is `wanted`.
    fn seated(&self, match_id: u64, wanted: impl Fn(Option<u8>) -> bool) -> Vec<QueueConn> {
        self.state
            .members
            .get(&match_id)
            .into_iter()
            .flatten()
            .copied()
            .filter(|other| {
                self.seat(*other)
                    .is_some_and(|seat| seat.match_id == match_id && wanted(seat.team))
            })
            .collect()
    }

    fn speaker(&self, conn: QueueConn, holder: &Holder) -> Option<Speaker> {
        self.state.speaker(conn, holder)
    }

    fn refuse(&self, conn: QueueConn, code: &str) {
        send(self.conns, conn, ToClient::Refused { code: code.into() });
    }

    /// Whether `conn`'s account (or the account it was logged out of) is
    /// muted.
    pub(super) fn muted(&self, conn: QueueConn, holder: &Holder) -> bool {
        let Some(account) = holder
            .account
            .or_else(|| self.state.formerly.get(&conn).copied())
        else {
            return false;
        };
        let muted = self
            .muted
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        muted.get(&account).is_some_and(|until| self.now < *until)
    }

    /// Whether `to` hears `speaker`: not ignored, not blocked.
    fn hears(&self, to: QueueConn, speaker: Speaker) -> bool {
        let ignored = self
            .state
            .ignores
            .get(&to)
            .is_some_and(|ignored| ignored.contains_key(&speaker));
        let blocked = match speaker {
            Speaker::Account(account) => self
                .state
                .blocks
                .get(&to)
                .is_some_and(|set| set.contains(&account)),
            Speaker::Guest(_) => false,
        };
        !(ignored || blocked)
    }

    /// Sends to each recipient that hears the speaker and has outbox room
    /// beyond [`CHAT_RESERVE`].
    fn deliver(&self, recipients: &[QueueConn], speaker: Speaker, message: &ToClient) {
        for to in recipients {
            let room = self
                .conns
                .get(to)
                .is_some_and(|out| out.capacity() > CHAT_RESERVE);
            if room && self.hears(*to, speaker) {
                send(self.conns, *to, message.clone());
            }
        }
    }

    /// Routes a message to its channel's listeners (the sender included).
    pub(super) fn post(&self, conn: QueueConn, channel: Channel, text: String) -> Option<u64> {
        let from = self.holders.get(&conn)?.clone();
        let (Some(handle), Some(speaker)) = (from.handle, self.speaker(conn, &from)) else {
            self.refuse(conn, "no_name");
            return None;
        };
        if self.muted(conn, &from) {
            self.refuse(conn, "muted");
            return None;
        }
        let seat = self.seat(conn);
        let spectating = seat.is_some_and(|seat| seat.team.is_none());
        if spectating && channel != Channel::Spectator {
            self.refuse(conn, "spectators_only");
            return None;
        }
        let mut charge = None;
        let recipients: Vec<QueueConn> = match (channel, seat) {
            (Channel::Public, _) => {
                // Guests have no account to mute or block, so only
                // logged-in players speak in public.
                let Some(account) = from.account else {
                    self.refuse(conn, "log_in");
                    return None;
                };
                charge = Some(account);
                self.holders
                    .keys()
                    .copied()
                    .filter(|other| *other == conn || !self.playing(*other))
                    .collect()
            }
            (Channel::Match, Some(mine)) if mine.team.is_some() => {
                self.seated(mine.match_id, |team| team.is_some())
            }
            (Channel::Match, _) => {
                self.refuse(conn, "not_in_match");
                return None;
            }
            (Channel::Team, Some(mine)) if mine.team.is_some() => {
                self.seated(mine.match_id, |team| team == mine.team)
            }
            (Channel::Team, _) => {
                let lobby = self.mm.lobby_members(conn);
                let group = if lobby.is_empty() {
                    self.mm.party_members(conn)
                } else {
                    lobby
                };
                // Lobby-mates now playing hear only their match.
                group
                    .into_iter()
                    .filter(|other| *other == conn || !self.playing(*other))
                    .collect()
            }
            (Channel::Spectator, Some(mine)) if spectating => {
                self.seated(mine.match_id, |team| team.is_none())
            }
            (Channel::Spectator, _) => {
                self.refuse(conn, "not_spectating");
                return None;
            }
            // Everyone in the speaker's hub instance (ADR 0056); blocks
            // and ignores apply as everywhere. Like `public`, only
            // logged-in players speak, since guests cannot be muted or
            // blocked.
            (Channel::Hub, _) => {
                if from.account.is_none() {
                    self.refuse(conn, "log_in");
                    return None;
                }
                // Everyone in the speaker's hub world (ADR 0057).
                let members = self.worlds.members(conn);
                if members.is_empty() {
                    self.refuse(conn, "not_in_hub");
                    return None;
                }
                // Blocks hide players both ways in the hub, chat included.
                members
                    .into_iter()
                    .filter(|member| !hidden(self.state, self.holders, conn, *member))
                    .collect()
            }
        };
        let message = ToClient::Chat {
            channel: channel.id().into(),
            from: handle.to_string(),
            to: None,
            admin: from.admin,
            text,
        };
        self.deliver(&recipients, speaker, &message);
        charge
    }

    /// Delivers a whisper to the open connections of the friend `to` that
    /// are not playing a live match, and a copy (with `to`) to the sender.
    pub(super) fn whisper(
        &self,
        by_account: &HashMap<u64, Vec<QueueConn>>,
        conn: QueueConn,
        from: u64,
        to: u64,
        to_handle: String,
        text: String,
    ) {
        let Some(sender) = self.holders.get(&conn).cloned() else {
            return;
        };
        if sender.account != Some(from) {
            return self.refuse(conn, "not_logged_in");
        }
        if self.muted(conn, &sender) {
            return self.refuse(conn, "muted");
        }
        let Some(handle) = sender.handle else {
            return self.refuse(conn, "no_name");
        };
        if self.seat(conn).is_some_and(|seat| seat.team.is_none()) {
            return self.refuse(conn, "spectators_only");
        }
        let open = by_account.get(&to).cloned().unwrap_or_default();
        if open.is_empty() {
            return self.refuse(conn, "offline");
        }
        let targets: Vec<QueueConn> = open
            .into_iter()
            .filter(|other| !self.playing(*other))
            .collect();
        if targets.is_empty() {
            return self.refuse(conn, "in_match");
        }
        // Someone ignoring the sender just does not hear it; the sender is
        // not told (as with a block).
        let message = ToClient::Chat {
            channel: "whisper".into(),
            from: handle.to_string(),
            to: None,
            admin: sender.admin,
            text,
        };
        self.deliver(&targets, Speaker::Account(from), &message);
        let ToClient::Chat { text, .. } = message else {
            unreachable!()
        };
        send(
            self.conns,
            conn,
            ToClient::Chat {
                channel: "whisper".into(),
                from: handle.to_string(),
                to: Some(to_handle),
                admin: sender.admin,
                text,
            },
        );
    }
}

/// Ignores (or stops ignoring) whoever is connected as `handle`, keyed on
/// who they are rather than the name: a rename or a new guest with the same
/// number changes nothing.
pub(super) fn ignore(
    conns: &Senders,
    holders: &HashMap<QueueConn, Holder>,
    state: &mut ChatState,
    conn: QueueConn,
    handle: &str,
    on: bool,
) {
    let me = holders
        .get(&conn)
        .and_then(|holder| state.speaker(conn, holder));
    let found: HashSet<Speaker> = holders
        .iter()
        .filter(|(_, holder)| {
            holder
                .handle
                .is_some_and(|h| h.to_string().eq_ignore_ascii_case(handle))
        })
        .filter_map(|(other, holder)| state.speaker(*other, holder))
        .filter(|speaker| Some(*speaker) != me)
        .collect();
    let ignored = state.ignores.entry(conn).or_default();
    if !on {
        ignored
            .retain(|speaker, name| !name.eq_ignore_ascii_case(handle) && !found.contains(speaker));
        return;
    }
    let refusal = if found.is_empty() {
        "no_such_player"
    } else if ignored.len() + found.len() > MAX_IGNORED {
        "too_many"
    } else {
        for speaker in found {
            ignored.insert(speaker, handle.to_owned());
        }
        return;
    };
    send(
        conns,
        conn,
        ToClient::Refused {
            code: refusal.into(),
        },
    );
}

/// Delivers a friend's invite: the inviter's lobby or party code, to every
/// open connection of `to`. Refuses `offline` when there is none.
#[allow(clippy::too_many_arguments)]
pub(super) fn invite(
    mm: &mut Matchmaker,
    conns: &Senders,
    holders: &HashMap<QueueConn, Holder>,
    by_account: &HashMap<u64, Vec<QueueConn>>,
    now: Instant,
    conn: QueueConn,
    to: u64,
    to_handle: String,
) -> Vec<Out> {
    let targets: Vec<QueueConn> = by_account
        .get(&to)
        .into_iter()
        .flatten()
        .copied()
        .filter(|target| *target != conn)
        .collect();
    let from = holders.get(&conn).and_then(|holder| holder.handle);
    let (Some(from), false) = (from, targets.is_empty()) else {
        send(
            conns,
            conn,
            ToClient::Refused {
                code: "offline".into(),
            },
        );
        return Vec::new();
    };
    let (code, out) = mm.invite_code(conn, now);
    let Some(code) = code else {
        // The matchmaker said why (in a ready check, in a lobby, ...).
        return out;
    };
    let (kind, code) = match code {
        crate::matchmaker::Invite::Party(code) => ("party", code),
        crate::matchmaker::Invite::Lobby(code) => ("lobby", code),
    };
    for target in targets {
        send(
            conns,
            target,
            ToClient::Invite {
                from: from.to_string(),
                kind: kind.into(),
                code: code.clone(),
            },
        );
    }
    send(conns, conn, ToClient::InviteSent { to: to_handle });
    out
}

/// Sends `conn`'s challenge to the one player named `handle` in its hub
/// world (ADR 0060). Nobody else can be challenged: a player elsewhere, a
/// name two players in the world share, or a player either side blocked
/// all get `no_such_player`, as a missing one does.
#[allow(clippy::too_many_arguments)]
pub(super) fn challenge(
    mm: &mut Matchmaker,
    worlds: &Worlds,
    conns: &Senders,
    holders: &HashMap<QueueConn, Holder>,
    chat: &ChatState,
    now: Instant,
    conn: QueueConn,
    handle: &str,
) -> Vec<Out> {
    let name = |conn: &QueueConn| {
        holders
            .get(conn)
            .and_then(|holder| holder.handle)
            .map(|handle| handle.to_string())
    };
    if worlds.instance_of(conn).is_none() {
        send(
            conns,
            conn,
            ToClient::Refused {
                code: "not_in_hub".into(),
            },
        );
        return Vec::new();
    }
    // Before the search through the world, so a flood costs nothing.
    if !mm.challenge_turn(conn, now) {
        send(
            conns,
            conn,
            ToClient::Refused {
                code: "rate_limited".into(),
            },
        );
        return Vec::new();
    }
    let mut found = worlds.members(conn).into_iter().filter(|other| {
        *other != conn
            && name(other).is_some_and(|other| other.eq_ignore_ascii_case(handle))
            && !hidden(chat, holders, conn, *other)
    });
    let (Some(from), Some(to), None) = (name(&conn), found.next(), found.next()) else {
        send(
            conns,
            conn,
            ToClient::Refused {
                code: "no_such_player".into(),
            },
        );
        return Vec::new();
    };
    let to_handle = name(&to).expect("matched by name");
    mm.challenge(conn, to, from, to_handle, now)
}

/// Whether a challenge between two connections may stand (ADR 0060): both
/// in one hub world, neither having blocked the other since it was sent.
pub(super) fn together(
    worlds: &Worlds,
    chat: &ChatState,
    holders: &HashMap<QueueConn, Holder>,
    a: QueueConn,
    b: QueueConn,
) -> bool {
    worlds.instance_of(a).is_some()
        && worlds.instance_of(a) == worlds.instance_of(b)
        && !hidden(chat, holders, a, b)
}

/// Whether either of two connections' accounts blocked the other's: such
/// players never see each other in the hub (ADR 0056).
pub(super) fn hidden(
    chat: &ChatState,
    holders: &HashMap<QueueConn, Holder>,
    a: QueueConn,
    b: QueueConn,
) -> bool {
    let account = |conn: QueueConn| holders.get(&conn).and_then(|holder| holder.account);
    let blocks = |by: QueueConn, of: QueueConn| {
        account(of)
            .is_some_and(|other| chat.blocks.get(&by).is_some_and(|set| set.contains(&other)))
    };
    blocks(a, b) || blocks(b, a)
}

/// Who hears that the account on `own` (its open connections) found
/// `drop`: the other members of those connections' parties, each once,
/// never the account's own other tabs, and never anyone either side
/// blocked.
pub(super) fn party_drop(
    mm: &Matchmaker,
    holders: &HashMap<QueueConn, Holder>,
    chat: &ChatState,
    own: &[QueueConn],
    drop: &crate::door::rewards::ShownDrop,
) -> Vec<(QueueConn, ToClient)> {
    let Some(from) = own
        .iter()
        .find_map(|conn| holders.get(conn).and_then(|holder| holder.handle))
    else {
        return Vec::new();
    };
    let account = own
        .iter()
        .find_map(|conn| holders.get(conn).and_then(|holder| holder.account));
    let mut heard: Vec<QueueConn> = Vec::new();
    for &conn in own {
        for mate in mm.party_mates(conn) {
            let same_account = account.is_some()
                && holders.get(&mate).and_then(|holder| holder.account) == account;
            if same_account
                || own.contains(&mate)
                || heard.contains(&mate)
                || hidden(chat, holders, conn, mate)
            {
                continue;
            }
            heard.push(mate);
        }
    }
    heard
        .into_iter()
        .map(|mate| {
            let notice = ToClient::PartyDrop {
                from: from.to_string(),
                drop: drop.clone(),
            };
            (mate, notice)
        })
        .collect()
}

/// A chat message within the connection's budget, cleaned and masked.
pub(super) fn check_chat(
    door: &Door,
    budget: &mut ChatBudget,
    text: &str,
) -> Result<String, &'static str> {
    if !budget.take(Instant::now()) {
        return Err("rate_limited");
    }
    let text = chat_rules::clean(text)?;
    Ok(door.words.mask(&text))
}

/// A whisper is for a friend of a logged-in player, found by handle; a
/// stranger and a missing handle get the same refusal.
pub(super) async fn check_whisper(
    door: &Door,
    conn: QueueConn,
    account: Option<u64>,
    handle: String,
    text: String,
) -> Result<Command, &'static str> {
    let (Some(identity), Some(account)) = (door.identity.as_ref(), account) else {
        return Err("not_logged_in");
    };
    if handle.len() > 32 {
        return Err("no_such_friend");
    }
    match friend_by_handle(identity, account, &handle).await {
        Ok(Some(to)) => Ok(Command::Whisper {
            conn,
            from: account,
            to,
            to_handle: handle,
            text,
        }),
        Ok(None) => Err("no_such_friend"),
        Err(_) => Err("unavailable"),
    }
}
