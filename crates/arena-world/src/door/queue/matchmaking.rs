//! The one task that owns the [`Matchmaker`], and the commands it takes.

use super::*;

pub(in crate::door) enum Command {
    Hello {
        conn: QueueConn,
        guest: Guest,
        address: IpAddr,
        /// The logged-in account (ADR 0055) and the handle to show, signed
        /// into this player's tickets.
        holder: Holder,
        out: mpsc::Sender<ToClient>,
    },
    CreateParty {
        conn: QueueConn,
    },
    JoinParty {
        conn: QueueConn,
        code: String,
    },
    LeaveParty {
        conn: QueueConn,
    },
    Queue {
        conn: QueueConn,
        mode: Queue,
    },
    Cancel {
        conn: QueueConn,
    },
    Accept {
        conn: QueueConn,
    },
    Decline {
        conn: QueueConn,
    },
    CreateLobby {
        conn: QueueConn,
        mode: Mode,
    },
    JoinLobby {
        conn: QueueConn,
        code: String,
    },
    LeaveLobby {
        conn: QueueConn,
    },
    SetLobbySlot {
        conn: QueueConn,
        slot: LobbySlot,
    },
    MoveLobbyMember {
        conn: QueueConn,
        member: u32,
        slot: LobbySlot,
    },
    KickLobbyMember {
        conn: QueueConn,
        member: u32,
    },
    TransferLobbyHost {
        conn: QueueConn,
        member: u32,
    },
    SetLobbyMode {
        conn: QueueConn,
        mode: Mode,
    },
    SetLobbySettings {
        conn: QueueConn,
        settings: MatchSettings,
    },
    StartLobby {
        conn: QueueConn,
    },
    Gone {
        conn: QueueConn,
    },
    WorldJoin {
        conn: QueueConn,
        follow: Option<(String, Option<u64>)>,
        account: Option<u64>,
    },
    WorldLeave {
        conn: QueueConn,
    },
    Challenge {
        conn: QueueConn,
        handle: String,
    },
    AnswerChallenge {
        conn: QueueConn,
        from: String,
        accept: bool,
    },
    WithdrawChallenge {
        conn: QueueConn,
    },
    /// The connection's player plays `class` in its next matches (ADR
    /// 0097); already checked by the connection.
    SetClass {
        conn: QueueConn,
        class: Class,
    },
    /// The connection's player plays its next matches with the build
    /// `stats` (ADR 0168); already checked by the connection.
    SetStats {
        conn: QueueConn,
        stats: StatPoints,
    },
    /// The world server's instance directory answered exchange
    /// `generation` (`None` when it did not).
    Directory {
        generation: u64,
        reply: Option<crate::worlds::DirectoryReply>,
    },
    /// The world server reports these matches ended: their players and
    /// spectators are no longer in a match (presence, whispers, chat).
    /// `reports` holds the signed results of those played out to one, and
    /// of live matches whose round is decided (ADR 0087), which `ids` does
    /// not name: they stay seated until they end.
    MatchesEnded {
        ids: Vec<u64>,
        reports: Vec<crate::results::MatchReport>,
    },
    /// An account's ratings, read when it said hello (ADR 0089).
    Ratings {
        account: u64,
        ratings: Vec<crate::results::store::BracketRating>,
    },
    /// A kept ranked result changed these ratings.
    Rated {
        changes: Vec<crate::results::store::RatingChange>,
    },
    /// A match paid `account`: tell its connections.
    Rewarded {
        account: u64,
        message: ToClient,
    },
    /// The account was deleted or logged out everywhere: its open queue
    /// connections stop signing it into tickets at once (ADR 0055).
    Revoke {
        account: u64,
    },
    /// The account picked a new handle (`Some`), or an admin cleared it
    /// (`None`, each connection then shows its browser's guest name): its
    /// open connections use it.
    Rename {
        account: u64,
        handle: Option<Handle>,
    },
    /// The account's cosmetics changed (ADR 0151): its open connections
    /// sign them into their tickets from now on, and one in a hub world
    /// hears a `restyle` ticket to show them there at once.
    Restyle {
        account: u64,
        cosmetics: arena_protocol::Cosmetics,
    },
    /// Deliver an invite from `conn` to the friend `to` (already checked).
    Invite {
        conn: QueueConn,
        /// The inviter's account as the connection last knew it; refused
        /// unless the connection still holds it (logged out everywhere).
        from: u64,
        to: u64,
        to_handle: String,
    },
    /// Chat already cleaned, masked and within the sender's budget.
    Chat {
        conn: QueueConn,
        channel: Channel,
        text: String,
    },
    /// A whisper to the friend `to`, checked like an invite.
    Whisper {
        conn: QueueConn,
        from: u64,
        to: u64,
        to_handle: String,
        text: String,
    },
    /// Ignore (`on`) or stop ignoring `handle` (lowercase) on `conn`.
    Ignore {
        conn: QueueConn,
        handle: String,
        on: bool,
    },
    /// `account` blocked (or unblocked) `other`: their chat stops (or
    /// resumes) reaching `account`'s open connections.
    SetBlock {
        account: u64,
        other: u64,
        blocked: bool,
    },
    /// Accounts `conn`'s player blocked, read after its hello so no block
    /// slips between the read and [`Command::SetBlock`].
    Blocks {
        conn: QueueConn,
        blocked: Vec<u64>,
    },
    /// Tell every open connection of `account`.
    Notify {
        account: u64,
        message: ToClient,
    },
    /// Where these accounts are now, in order.
    Presence {
        accounts: Vec<u64>,
        reply: tokio::sync::oneshot::Sender<Vec<Presence>>,
    },
}

pub(super) type Senders = HashMap<QueueConn, mpsc::Sender<ToClient>>;

/// Each searching player's trace (ADR 0054): a `queue.search` span from
/// entering a queue until a ticket, a stop or leaving, with a child span per
/// step (ready check offered, accepted, declined, requeued, ticket minted).
/// Spans only: these steps write no log lines.
#[derive(Default)]
struct Searches(HashMap<QueueConn, Span>);

impl Searches {
    fn observe(&mut self, out: &Out) {
        match out {
            Out::Party { conn, view } => match view.queue {
                Some(mode) => {
                    self.0.entry(*conn).or_insert_with(|| {
                        crate::control_span!(
                            parent: None,
                            "queue.search",
                            conn_id = *conn,
                            mode = mode.id(),
                            party_size = view.members,
                            outcome = tracing::field::Empty,
                            match_id = tracing::field::Empty
                        )
                    });
                }
                None => self.end(*conn, "idle"),
            },
            Out::ReadyCheck { conn, check } if check.accepted == 0 => {
                self.step(*conn, "ready_check.offer");
            }
            Out::Requeued { conn, .. } => self.step(*conn, "queue.requeue"),
            Out::Stopped { conn, reason } => self.end(*conn, reason.code()),
            _ => {}
        }
    }

    fn step(&self, conn: QueueConn, name: &'static str) {
        if let Some(search) = self.0.get(&conn) {
            drop(crate::control_span!(parent: search, "queue.step", step = name));
        }
    }

    fn end(&mut self, conn: QueueConn, outcome: &str) {
        if let Some(search) = self.0.remove(&conn) {
            search.record("outcome", outcome);
        }
    }

    fn matched(&mut self, conn: QueueConn, match_id: u64) {
        if let Some(search) = self.0.remove(&conn) {
            drop(crate::control_span!(
                parent: &search,
                "queue.step",
                step = "ticket.mint",
                match_id = %MatchId(match_id)
            ));
            search.record("outcome", "matched");
            search.record("match_id", tracing::field::display(MatchId(match_id)));
        }
    }
}

pub(super) fn send(conns: &Senders, conn: QueueConn, message: ToClient) {
    if let Some(sender) = conns.get(&conn) {
        // A full outbox means a stalled client; it misses this message.
        let _ = sender.try_send(message);
    }
}

/// The task that owns the matchmaker. Ends when the door stops, telling
/// every connected player.
pub(in crate::door) async fn run(door: Arc<Door>, mut commands: mpsc::Receiver<Command>) {
    let mut mm = Matchmaker::new(door.config.ready_timeout, random_below);
    let mut conns: Senders = HashMap::new();
    let mut addresses: HashMap<QueueConn, IpAddr> = HashMap::new();
    let mut holders: HashMap<QueueConn, Holder> = HashMap::new();
    // When each connection last got a match ticket (for presence).
    let mut matched_at: HashMap<QueueConn, Instant> = HashMap::new();
    // Each logged-in account's open connections, kept with `holders`.
    let mut by_account: HashMap<u64, Vec<QueueConn>> = HashMap::new();
    let mut chat = ChatState::default();
    let mut searches = Searches::default();
    // Hub worlds on the world server (ADR 0057): placements, the directory
    // exchange (one at a time) and tickets held until the exchange after
    // their placement has told the world server about blocks.
    let mut worlds = Worlds::default();
    let mut directory_tick = tokio::time::interval(crate::worlds::DIRECTORY_EVERY);
    directory_tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut directory = DirectoryState::default();
    let mut tick = tokio::time::interval(TICK_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut status_at = Instant::now() + STATUS_EVERY;
    let mut check = tokio::time::interval(door.config.match_check_every);
    check.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut checking: Option<tokio::task::JoinHandle<()>> = None;
    // Matches this door issued, kept until their result arrives (ADR 0087).
    let mut issued: HashMap<u64, (crate::results::Issued, Instant)> = HashMap::new();
    let mut ranked = crate::door::ranked::Ranked::default();
    let mut stop = door.shutdown.subscribe();
    loop {
        let now = Instant::now();
        // A party that just queued gets an immediate status; everyone else
        // updates on the periodic cadence (avoiding an O(N^2) broadcast storm
        // on queue arrivals).
        let mut queued_conn = None;
        let out = tokio::select! {
            _ = stop.wait_for(|stop| *stop) => break,
            _ = tick.tick() => {
                let mut out = mm.tick(now);
                // A challenge stands only while both players share a world.
                out.extend(mm.prune_challenges(
                    |a, b| together(&worlds, &chat, &holders, a, b),
                    |conn| worlds.instance_of(conn).is_some(),
                ));
                out
            }
            _ = directory_tick.tick(), if door.world_status.is_some() => {
                if worlds.is_empty()
                    && directory.held.is_empty()
                    && !directory.draining
                    && !directory.listed_anyone
                {
                    // Nobody placed: an old report would only mislead.
                    worlds.forget_reports();
                } else {
                    // Tickets the world server never heard about in time,
                    // and placements it never confirmed while unreachable.
                    for conn in directory.expire(now.into_std()) {
                        worlds.leave(conn);
                        send(&conns, conn, ToClient::Refused { code: "hub_unavailable".into() });
                    }
                    if !directory.answered_lately(now.into_std()) {
                        for conn in worlds.expire(now.into_std()) {
                            send(&conns, conn, ToClient::HubLeft { reason: hub::Left::Left.id().into() });
                        }
                    }
                    directory.start(&door, &worlds, |a, b| hidden(&chat, &holders, a, b));
                }
                Vec::new()
            }
            _ = check.tick(), if door.world_status.is_some() => {
                // Past the in-match window a seat counts for nothing: forget
                // it rather than ask about its match forever.
                for id in chat.stale_matches(now) {
                    for conn in chat.end_match(id) {
                        matched_at.remove(&conn);
                    }
                }
                // A result comes with the first answer that the match ended;
                // past the in-match window none will.
                issued.retain(|_, (_, at)| now.saturating_duration_since(*at) < IN_MATCH + ISSUED_GRACE);
                // Seated matches, and every issued match still owed a result
                // (its players may all have closed their tabs).
                if checking.as_ref().is_none_or(|task| task.is_finished())
                    && !(chat.members.is_empty() && issued.is_empty())
                {
                    let ids: HashSet<u64> = chat.members.keys().chain(issued.keys()).copied().collect();
                    checking = Some(tokio::spawn(check_matches(door.clone(), ids.into_iter().collect())));
                }
                Vec::new()
            }
            command = commands.recv() => match command {
                None => break,
                Some(Command::Hello { conn, guest, address, mut holder, out }) => {
                    // Without a chosen name, the browser's own guest name.
                    holder.handle.get_or_insert_with(|| crate::door::auth::guest_handle_for(guest));
                    conns.insert(conn, out);
                    addresses.insert(conn, address);
                    chat.guests.insert(conn, guest);
                    if let Some(account) = holder.account {
                        let first = !by_account.contains_key(&account);
                        by_account.entry(account).or_default().push(conn);
                        if first && let Some(store) = door.matches.clone() {
                            load_ratings(&door, store, account);
                        }
                    }
                    holders.insert(conn, holder);
                    mm.connect(conn, guest, now)
                }
                // Never record the invite code: it lets anyone join.
                Some(Command::CreateParty { conn }) => {
                    crate::control_span!(parent: None, "party.create", conn_id = conn)
                        .in_scope(|| mm.create_party(conn, now))
                }
                Some(Command::JoinParty { conn, code }) => {
                    crate::control_span!(parent: None, "party.join", conn_id = conn)
                        .in_scope(|| mm.join_party(conn, &code, now))
                }
                Some(Command::LeaveParty { conn }) => mm.leave_party(conn, now),
                // A party whose member holds a class kept for custom
                // matches does not queue (slice 4.1): `class_custom_only`
                // when it is the requester's own class,
                // `party_class_custom_only` when another member's.
                Some(Command::Queue { conn, .. })
                    if holds_custom_only(&holders, conn)
                        || mm
                            .party_members(conn)
                            .iter()
                            .any(|&member| holds_custom_only(&holders, member)) =>
                {
                    let code = if holds_custom_only(&holders, conn) {
                        "class_custom_only"
                    } else {
                        "party_class_custom_only"
                    };
                    send(&conns, conn, ToClient::Refused { code: code.into() });
                    Vec::new()
                }
                Some(Command::Queue { conn, mode }) => {
                    queued_conn = Some(conn);
                    // Ranked takes logged-in parties only, matched by rating
                    // (ADR 0089).
                    let accounts: Vec<Option<u64>> = mm
                        .party_members(conn)
                        .iter()
                        .map(|member| holders.get(member).and_then(|holder| holder.account))
                        .collect();
                    match ranked.entry(door.matches.is_some(), mode, &accounts, now) {
                        Ok(rating) => mm.queue(conn, mode, rating, now),
                        Err(code) => {
                            send(&conns, conn, ToClient::Refused { code: code.into() });
                            Vec::new()
                        }
                    }
                }
                Some(Command::Cancel { conn }) => mm.cancel(conn),
                Some(Command::Accept { conn }) => {
                    searches.step(conn, "ready_check.accept");
                    mm.accept(conn, now)
                }
                Some(Command::Decline { conn }) => {
                    searches.step(conn, "ready_check.decline");
                    mm.decline(conn, now)
                }
                Some(Command::CreateLobby { conn, mode }) => mm.create_lobby(conn, mode, now),
                Some(Command::JoinLobby { conn, code }) => mm.join_lobby(conn, &code, now),
                Some(Command::LeaveLobby { conn }) => mm.leave_lobby(conn),
                Some(Command::SetLobbySlot { conn, slot }) => mm.set_lobby_slot(conn, slot),
                Some(Command::MoveLobbyMember { conn, member, slot }) => {
                    mm.move_lobby_member(conn, member, slot)
                }
                Some(Command::KickLobbyMember { conn, member }) => {
                    mm.kick_lobby_member(conn, member)
                }
                Some(Command::TransferLobbyHost { conn, member }) => {
                    mm.transfer_lobby_host(conn, member)
                }
                Some(Command::SetLobbyMode { conn, mode }) => mm.set_lobby_mode(conn, mode),
                Some(Command::SetLobbySettings { conn, settings }) => {
                    mm.set_lobby_settings(conn, settings)
                }
                Some(Command::StartLobby { conn }) => mm.start_lobby(conn),
                Some(Command::MatchesEnded { ids, reports }) => {
                    for &id in &ids {
                        for conn in chat.end_match(id) {
                            matched_at.remove(&conn);
                        }
                    }
                    for report in reports {
                        if let Some((match_issued, _)) = issued.remove(&report.match_id)
                            && let Some(recorded) = keep_result(&door, &match_issued, &report)
                        {
                            ranked.leavers(&recorded, now);
                        }
                    }
                    // Ended without a result (never played out): nothing to keep.
                    for id in &ids {
                        issued.remove(id);
                    }
                    Vec::new()
                }
                Some(Command::Ratings { account, ratings }) => {
                    if by_account.contains_key(&account) {
                        ranked.loaded(account, &ratings);
                    }
                    Vec::new()
                }
                Some(Command::Rewarded { account, message }) => {
                    let own: Vec<QueueConn> =
                        by_account.get(&account).into_iter().flatten().copied().collect();
                    for conn in &own {
                        send(&conns, *conn, message.clone());
                    }
                    if let ToClient::Rewarded {
                        drop: Some(drop), ..
                    } = &message
                    {
                        for (mate, notice) in party_drop(&mm, &holders, &chat, &own, drop) {
                            send(&conns, mate, notice);
                        }
                    }
                    Vec::new()
                }
                Some(Command::Rated { changes }) => {
                    for change in &changes {
                        ranked.rated(change);
                        let message = crate::door::ranked::rated_message(change);
                        for conn in by_account.get(&change.account).into_iter().flatten() {
                            send(&conns, *conn, message.clone());
                        }
                    }
                    Vec::new()
                }
                Some(Command::Revoke { account }) => {
                    by_account.remove(&account);
                    let mut renamed = Vec::new();
                    for (conn, holder) in holders.iter_mut() {
                        if holder.account == Some(account) {
                            // A mute outlives logging out.
                            chat.formerly.insert(*conn, account);
                            *holder = Holder {
                                account: None,
                                handle: Some(chat.guests.get(conn).map_or_else(
                                    crate::door::auth::guest_handle,
                                    |guest| crate::door::auth::guest_handle_for(*guest),
                                )),
                                admin: false,
                                // The class choice is the player's, not the account's.
                                class: holder.class,
                                // Nor is the build.
                                stats: holder.stats,
                                // A guest shows only the guest name.
                                cosmetics: Default::default(),
                            };
                            renamed.push(*conn);
                        }
                    }
                    // A world shows the name its ticket carried: leave it,
                    // and the page asks again with the new one.
                    for conn in &renamed {
                        directory.drop_held(*conn);
                        if worlds.leave(*conn) {
                            send(&conns, *conn, ToClient::HubLeft { reason: "renamed".into() });
                        }
                    }
                    // Lobby- and party-mates see the new (guest) name at once.
                    let mut out = mm.announce_lobbies_of(renamed.iter().copied());
                    out.extend(mm.announce_parties_of(renamed));
                    out
                }
                Some(Command::Rename { account, handle }) => {
                    let mut renamed = Vec::new();
                    for (conn, holder) in holders.iter_mut() {
                        if holder.account == Some(account) {
                            // An admin's clearing takes the chosen display
                            // name with the handle (ADR 0151).
                            if handle.is_none() {
                                holder.cosmetics.name = None;
                            }
                            holder.handle = Some(handle.unwrap_or_else(|| {
                                chat.guests.get(conn).map_or_else(
                                    crate::door::auth::guest_handle,
                                    |guest| crate::door::auth::guest_handle_for(*guest),
                                )
                            }));
                            renamed.push(*conn);
                        }
                    }
                    // A world shows the name its ticket carried: leave it,
                    // and the page asks again with the new one.
                    for conn in &renamed {
                        directory.drop_held(*conn);
                        if worlds.leave(*conn) {
                            send(&conns, *conn, ToClient::HubLeft { reason: "renamed".into() });
                        }
                    }
                    let mut out = mm.announce_lobbies_of(renamed.iter().copied());
                    out.extend(mm.announce_parties_of(renamed));
                    out
                }
                Some(Command::Restyle { account, cosmetics }) => {
                    for (conn, holder) in holders.iter_mut() {
                        if holder.account != Some(account) {
                            continue;
                        }
                        holder.cosmetics = cosmetics.clone();
                        // A world shows the cosmetics its ticket carried:
                        // a fresh one for the same world and player shows
                        // the new ones there at once.
                        if let Some(instance) = worlds.instance_of(*conn) {
                            let player = worlds.player_for(*conn, ticket::random_u64);
                            let expires = unix_now() + door.config.ticket_ttl.as_secs();
                            let pass = ticket::issue_hub(
                                &door.config.key, instance, player, holder.clone(), expires,
                            );
                            send(&conns, *conn, ToClient::Restyle { ticket: ticket::to_hex(&pass) });
                        }
                    }
                    Vec::new()
                }
                Some(Command::Invite { conn, from, to, to_handle }) => {
                    if holders.get(&conn).and_then(|h| h.account) == Some(from) {
                        invite(&mut mm, &conns, &holders, &by_account, now, conn, to, to_handle)
                    } else {
                        send(&conns, conn, ToClient::Refused { code: "not_logged_in".into() });
                        Vec::new()
                    }
                }
                Some(Command::Chat { conn, channel, text }) => {
                    // Public posts also spend the account's allowance, so
                    // more tabs are not more messages.
                    let account = holders.get(&conn).and_then(|holder| holder.account);
                    let over = channel == Channel::Public
                        && account.is_some_and(|account| {
                            !chat
                                .public
                                .entry(account)
                                .or_insert_with(|| ChatBudget::new(now))
                                .take(now)
                        });
                    if over {
                        send(&conns, conn, ToClient::Refused { code: "rate_limited".into() });
                    } else {
                        Chat {
                            mm: &mm,
                            worlds: &worlds,
                            conns: &conns,
                            holders: &holders,
                            state: &chat,
                            muted: &door.muted,
                            now,
                        }
                        .post(conn, channel, text);
                    }
                    Vec::new()
                }
                Some(Command::Whisper { conn, from, to, to_handle, text }) => {
                    Chat {
                        mm: &mm,
                        worlds: &worlds,
                        conns: &conns,
                        holders: &holders,
                        state: &chat,
                        muted: &door.muted,
                        now,
                    }
                    .whisper(&by_account, conn, from, to, to_handle, text);
                    Vec::new()
                }
                Some(Command::Ignore { conn, handle, on }) => {
                    ignore(&conns, &holders, &mut chat, conn, &handle, on);
                    Vec::new()
                }
                Some(Command::SetBlock { account, other, blocked }) => {
                    for conn in by_account.get(&account).into_iter().flatten() {
                        let set = chat.blocks.entry(*conn).or_default();
                        if blocked {
                            set.insert(other);
                        } else {
                            set.remove(&other);
                        }
                    }
                    Vec::new()
                }
                Some(Command::Blocks { conn, blocked }) => {
                    if conns.contains_key(&conn) {
                        chat.blocks.entry(conn).or_default().extend(blocked);
                    }
                    Vec::new()
                }
                Some(Command::Notify { account, message }) => {
                    for conn in by_account.get(&account).into_iter().flatten() {
                        send(&conns, *conn, message.clone());
                    }
                    Vec::new()
                }
                Some(Command::Presence { accounts, reply }) => {
                    let presence = accounts
                        .iter()
                        .map(|account| presence(&mm, &by_account, &matched_at, now, *account))
                        .collect();
                    let _ = reply.send(presence);
                    Vec::new()
                }
                Some(Command::WorldJoin { conn, follow, account }) => {
                    let party: Vec<QueueConn> = mm.party_mates(conn);
                    let Some(holder) = holders.get(&conn).cloned() else {
                        continue;
                    };
                    if holder.handle.is_none() {
                        send(&conns, conn, ToClient::Refused { code: "no_name".into() });
                        continue;
                    }
                    if directory.draining {
                        send(&conns, conn, ToClient::Refused { code: "hub_unavailable".into() });
                        continue;
                    }
                    let followed = followed_conns(
                        follow, account, &holder, &by_account, &party, &holders,
                    );
                    let player = worlds.player_for(conn, ticket::random_u64);
                    let answer = match &followed {
                        Some((found, friend)) if found.is_empty() && friend.is_none() => {
                            Err("not_friends")
                        }
                        _ => worlds.place(
                            conn,
                            player,
                            WorldPlacement {
                                follow: followed.as_ref().map_or(&[][..], |(found, _)| found),
                                following: followed.is_some(),
                                party: &party,
                            },
                            |a, b| hidden(&chat, &holders, a, b),
                            ticket::random_u64,
                            now.into_std(),
                        ),
                    };
                    match answer {
                        Ok(instance) => {
                            let expires = unix_now() + door.config.ticket_ttl.as_secs();
                            let pass = ticket::issue_hub(&door.config.key, instance, player, holder, expires);
                            Metrics::add(&door.metrics.tickets, 1);
                            let message = ToClient::World {
                                instance: format!("{instance:016x}"),
                                server: door.config.world_server.clone(),
                                ticket: ticket::to_hex(&pass),
                                expires,
                            };
                            if door.world_status.is_some() {
                                // Tell the world server about blocks first.
                                directory.hold(conn, message, now.into_std());
                                directory.start(&door, &worlds, |a, b| hidden(&chat, &holders, a, b));
                            } else {
                                send(&conns, conn, message);
                            }
                        }
                        Err(code) => send(&conns, conn, ToClient::Refused { code: code.into() }),
                    }
                    Vec::new()
                }
                Some(Command::WorldLeave { conn }) => {
                    directory.drop_held(conn);
                    if worlds.leave(conn) {
                        send(&conns, conn, ToClient::HubLeft { reason: hub::Left::Left.id().into() });
                    }
                    Vec::new()
                }
                // Nor does a challenge, sent or accepted (slice 4.1).
                Some(Command::Challenge { conn, .. }) if holds_custom_only(&holders, conn) => {
                    send(&conns, conn, ToClient::Refused { code: "class_custom_only".into() });
                    Vec::new()
                }
                Some(Command::AnswerChallenge {
                    conn, accept: true, ..
                }) if holds_custom_only(&holders, conn) => {
                    send(&conns, conn, ToClient::Refused { code: "class_custom_only".into() });
                    Vec::new()
                }
                Some(Command::Challenge { conn, handle }) => {
                    challenge(&mut mm, &worlds, &conns, &holders, &chat, now, conn, &handle)
                }
                Some(Command::AnswerChallenge { conn, from, accept }) => mm.answer_challenge(
                    conn,
                    &from,
                    accept,
                    |a, b| together(&worlds, &chat, &holders, a, b),
                    now,
                ),
                Some(Command::WithdrawChallenge { conn }) => mm.withdraw_challenge(conn),
                Some(Command::SetClass { conn, class }) => {
                    // Signed into the seat tickets of this player's next
                    // match (`issue_seats`); a match already issued keeps
                    // the class it was issued with.
                    if let Some(holder) = holders.get_mut(&conn) {
                        holder.class = Some(class);
                    }
                    Vec::new()
                }
                Some(Command::SetStats { conn, stats }) => {
                    // As the class: a match already issued keeps its builds.
                    if let Some(holder) = holders.get_mut(&conn) {
                        holder.stats = Some(stats);
                    }
                    Vec::new()
                }
                Some(Command::Directory { generation, reply }) => {
                    if let Some(reply) = &reply {
                        directory.draining = reply.draining;
                        for conn in worlds.reconcile(reply, now.into_std()) {
                            directory.drop_held(conn);
                            send(&conns, conn, ToClient::HubLeft { reason: hub::Left::Left.id().into() });
                        }
                    }
                    // Only an answer releases tickets (the world server then
                    // knows the newcomers' blocks); a failure keeps them for
                    // the next exchange, until they expire.
                    for (conn, message) in directory.finished(generation, reply.is_some(), now.into_std()) {
                        // Still placed (not left or matched meanwhile).
                        if worlds.instance_of(conn).is_some() {
                            send(&conns, conn, message);
                        }
                    }
                    if !directory.held.is_empty() {
                        directory.start(&door, &worlds, |a, b| hidden(&chat, &holders, a, b));
                    }
                    Vec::new()
                }
                Some(Command::Gone { conn }) => {
                    worlds.gone(conn);
                    directory.drop_held(conn);
                    searches.end(conn, "left");
                    conns.remove(&conn);
                    addresses.remove(&conn);
                    unindex(&mut by_account, &holders, conn);
                    if let Some(account) = holders.get(&conn).and_then(|holder| holder.account)
                        && !by_account.contains_key(&account)
                    {
                        ranked.gone(account);
                    }
                    holders.remove(&conn);
                    matched_at.remove(&conn);
                    chat.forget(conn);
                    mm.disconnect(conn, now)
                }
            },
        };
        for action in out {
            searches.observe(&action);
            match action {
                Out::Party { conn, view } => {
                    let mates = mm
                        .party_mates(conn)
                        .into_iter()
                        .map(|mate| {
                            holders
                                .get(&mate)
                                .and_then(|holder| holder.handle)
                                .map(|handle| handle.to_string())
                        })
                        .collect();
                    send(&conns, conn, ToClient::party(view, mates));
                }
                Out::ReadyCheck { conn, check } => send(
                    &conns,
                    conn,
                    ToClient::ReadyCheck {
                        mode: check.mode.id().into(),
                        accepted: check.accepted,
                        total: check.total,
                        you: check.you,
                        remaining_ms: check.remaining.as_millis() as u64,
                    },
                ),
                Out::Requeued { conn, mode } => send(
                    &conns,
                    conn,
                    ToClient::Requeued {
                        mode: mode.id().into(),
                    },
                ),
                Out::Stopped { conn, reason } => send(
                    &conns,
                    conn,
                    ToClient::Stopped {
                        reason: reason.code().into(),
                    },
                ),
                Out::Refused { conn, reason } => send(
                    &conns,
                    conn,
                    ToClient::Refused {
                        code: reason.code().into(),
                    },
                ),
                Out::Close {
                    conn,
                    reason: Closed::Replaced,
                } => {
                    // The replaced connection's task leaves without a Gone.
                    searches.end(conn, "replaced");
                    send(
                        &conns,
                        conn,
                        ToClient::error(
                            "replaced",
                            "You opened the game in another tab or window.",
                        ),
                    );
                    conns.remove(&conn);
                    addresses.remove(&conn);
                    unindex(&mut by_account, &holders, conn);
                    holders.remove(&conn);
                    matched_at.remove(&conn);
                    chat.forget(conn);
                    worlds.gone(conn);
                    directory.drop_held(conn);
                }
                Out::Start { mode, seats } => {
                    let match_id =
                        start_match(&door, &conns, &holders, mode.mode, &seats, Formed::Queue);
                    let mut made =
                        issued_match(crate::results::Kind::Queue, mode.mode, &seats, &holders);
                    made.ranked = mode.ranked;
                    issued.insert(match_id, (made, now));
                    for (seat, conn) in seats.iter().enumerate() {
                        matched_at.insert(*conn, now);
                        chat.seat(
                            *conn,
                            ChatSeat {
                                match_id,
                                team: Some((seat % 2) as u8),
                                at: now,
                            },
                        );
                    }
                    for conn in seats {
                        searches.matched(conn, match_id);
                        leave_hub_for_match(&mut worlds, &mut directory, &conns, conn);
                    }
                }
                Out::Challenged {
                    conn,
                    from,
                    remaining,
                } => send(
                    &conns,
                    conn,
                    ToClient::Challenged {
                        from,
                        remaining_ms: remaining.as_millis() as u64,
                    },
                ),
                Out::ChallengeSent { conn, to } => {
                    send(&conns, conn, ToClient::ChallengeSent { to })
                }
                Out::ChallengeEnded { conn, with, reason } => send(
                    &conns,
                    conn,
                    ToClient::ChallengeEnded {
                        with,
                        reason: reason.code().into(),
                    },
                ),
                Out::StartChallenge { seats } => {
                    let match_id = start_match(
                        &door,
                        &conns,
                        &holders,
                        Mode::Duel,
                        &seats,
                        Formed::Challenge,
                    );
                    issued.insert(
                        match_id,
                        (
                            issued_match(
                                crate::results::Kind::Challenge,
                                Mode::Duel,
                                &seats,
                                &holders,
                            ),
                            now,
                        ),
                    );
                    for (seat, conn) in seats.into_iter().enumerate() {
                        matched_at.insert(conn, now);
                        chat.seat(
                            conn,
                            ChatSeat {
                                match_id,
                                team: Some((seat % 2) as u8),
                                at: now,
                            },
                        );
                        leave_hub_for_match(&mut worlds, &mut directory, &conns, conn);
                    }
                }
                Out::Lobby { conn, mut view } => {
                    for member in &mut view.members {
                        member.handle = holders
                            .get(&member.conn)
                            .and_then(|holder| holder.handle)
                            .map(|handle| handle.to_string());
                    }
                    send(&conns, conn, ToClient::Lobby(view));
                }
                Out::LobbyLeft { conn, reason } => send(
                    &conns,
                    conn,
                    ToClient::LobbyLeft {
                        reason: reason.code().into(),
                    },
                ),
                Out::StartCustom {
                    host,
                    mode,
                    settings,
                    seats,
                    spectators,
                } => {
                    // Spectators count only when the lobby lets them watch.
                    let watchers: &[QueueConn] = if settings.allow_spectators {
                        &spectators
                    } else {
                        &[]
                    };
                    let players: Vec<QueueConn> = seats.iter().chain(watchers).copied().collect();
                    let custom = issued_match(crate::results::Kind::Custom, mode, &seats, &holders);
                    let teams: Vec<Option<u8>> = (0..seats.len())
                        .map(|seat| Some((seat % 2) as u8))
                        .chain(watchers.iter().map(|_| None))
                        .collect();
                    if let Some(match_id) = start_custom_match(
                        &door, &conns, &addresses, &holders, now, host, mode, settings, seats,
                        spectators,
                    ) {
                        issued.insert(match_id, (custom, now));
                        for (conn, team) in players.into_iter().zip(teams) {
                            leave_hub_for_match(&mut worlds, &mut directory, &conns, conn);
                            matched_at.insert(conn, now);
                            chat.seat(
                                conn,
                                ChatSeat {
                                    match_id,
                                    team,
                                    at: now,
                                },
                            );
                        }
                    }
                }
            }
        }
        if now >= status_at {
            status_at = now + STATUS_EVERY;
            let waiting = mm.waiting();
            let expected = Queue::ALL.map(|mode| mm.expected_wait(mode));
            for (conn, mode, since) in mm.searching() {
                send(
                    &conns,
                    conn,
                    ToClient::Queued {
                        mode: mode.id().into(),
                        waiting: waiting[mode.index()],
                        waited_ms: now.saturating_duration_since(since).as_millis() as u64,
                        expected_ms: expected[mode.index()].map(|wait| wait.as_millis() as u64),
                    },
                );
            }
        } else if let Some(conn) = queued_conn
            && let Some((mode, since, members)) = mm.searching_party(conn)
        {
            let waiting = mm.waiting()[mode.index()];
            let expected_ms = mm.expected_wait(mode).map(|wait| wait.as_millis() as u64);
            let waited_ms = now.saturating_duration_since(since).as_millis() as u64;
            for member in members {
                send(
                    &conns,
                    member,
                    ToClient::Queued {
                        mode: mode.id().into(),
                        waiting,
                        waited_ms,
                        expected_ms,
                    },
                );
            }
        }
        publish_metrics(&door, &mut mm, conns.len(), worlds.counts());
        debug_assert!(
            searches.0.len() <= conns.len(),
            "a search outlived its connection"
        );
    }
    for sender in conns.values() {
        let _ = sender.try_send(ToClient::error(
            "shutdown",
            "The matchmaker is restarting. Try again in a moment.",
        ));
    }
}

/// Copies the matchmaker's gauges and totals into the door's `/metrics`.
fn publish_metrics(door: &Door, mm: &mut Matchmaker, connections: usize, hub: (usize, usize)) {
    let metrics = &door.metrics;
    metrics.hub_players.store(hub.0 as u64, Ordering::Relaxed);
    metrics.hub_instances.store(hub.1 as u64, Ordering::Relaxed);
    let waiting = mm.waiting();
    metrics
        .queued
        .store(waiting.iter().sum::<usize>() as u64, Ordering::Relaxed);
    for (gauge, count) in metrics.queued_by_mode.iter().zip(waiting) {
        gauge.store(count as u64, Ordering::Relaxed);
    }
    metrics
        .queue_connections
        .store(connections as u64, Ordering::Relaxed);
    metrics
        .parties
        .store(mm.parties() as u64, Ordering::Relaxed);
    metrics
        .lobbies
        .store(mm.lobbies() as u64, Ordering::Relaxed);
    let stats = mm.stats();
    for (counter, total) in [
        (&metrics.checks_started, stats.checks_started),
        (&metrics.checks_completed, stats.checks_completed),
        (&metrics.checks_failed, stats.checks_failed),
        (&metrics.accepts, stats.accepts),
        (&metrics.declines, stats.declines),
    ] {
        counter.store(total, Ordering::Relaxed);
    }
    for (counter, total) in metrics.searches_by_size.iter().zip(stats.searches_by_size) {
        counter.store(total, Ordering::Relaxed);
    }
    for (_, waited) in mm.take_found_waits() {
        metrics
            .queue_wait
            .0
            .record(u64::try_from(waited.as_millis()).unwrap_or(u64::MAX));
    }
}
