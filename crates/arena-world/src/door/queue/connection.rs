//! One browser's connection: its handshake, its limits and the requests it
//! may make.

use super::*;

pub(in crate::door) async fn upgrade(
    ws: WebSocketUpgrade,
    State(door): State<Arc<Door>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if !door.config.origins.allows(&headers) {
        Metrics::add(&door.metrics.refused_origin, 1);
        return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
    }
    let address = ingress::client_address(peer, &headers, &door.config.trusted_proxies);
    let Some(slot) = door.queue_open.open(address) else {
        Metrics::add(&door.metrics.refused_rate, 1);
        return (
            StatusCode::TOO_MANY_REQUESTS,
            "too many queue connections from this address",
        )
            .into_response();
    };
    // A logged-in player's account and handle, when the page's origin says
    // it is ours; everyone else plays under the guest handle of the guest id
    // their hello names (`guest_handle_for`).
    let account = crate::door::auth::account(&door, &headers, true).await;
    // What others see of a logged-in player (ADR 0151), as of now; a
    // change later arrives as a `Restyle`.
    let cosmetics = match account.as_ref() {
        Some(account) => crate::door::cosmetics::of(&door, account).await,
        None => Default::default(),
    };
    let holder = Holder {
        account: account.map(|account| account.id),
        handle: account.and_then(|account| account.handle),
        // From deploy configuration, as of this connection.
        admin: account
            .zip(door.identity.as_ref())
            .is_some_and(|(account, identity)| identity.is_admin(account.id)),
        class: None,
        stats: None,
        cosmetics,
    };
    ws.max_message_size(MAX_MESSAGE)
        .max_frame_size(MAX_MESSAGE)
        .on_upgrade(move |mut socket| async move {
            connection(&mut socket, door, address, holder).await;
            // The address keeps its slot until the socket is really gone.
            crate::linger(socket).await;
            drop(slot);
        })
}

async fn say(socket: &mut WebSocket, message: &ToClient) -> bool {
    let text = serde_json::to_string(message).expect("messages serialize");
    socket.send(Message::Text(text.into())).await.is_ok()
}

/// Queue connections closed for floods or garbage: one throttled warning.
static REFUSALS: crate::anomaly::SharedThrottle =
    crate::anomaly::SharedThrottle::new(crate::anomaly::REPORT_EVERY);

pub(super) async fn refuse(socket: &mut WebSocket, code: &str, message: &str) {
    if matches!(code, "rate_limited" | "bad_request")
        && let Some(suppressed) = REFUSALS.allow(std::time::Instant::now())
    {
        tracing::warn!(
            error_code = code,
            suppressed_reports = suppressed,
            reason = "refused",
            "closed a queue connection for flooding or malformed messages"
        );
    }
    let _ = say(socket, &ToClient::error(code, message)).await;
    let _ = socket.send(Message::Close(None)).await;
}

fn decode(message: Message) -> Option<Result<FromClient, ()>> {
    match message {
        Message::Text(text) => Some(serde_json::from_str(&text).map_err(|_| ())),
        Message::Binary(_) | Message::Close(_) => Some(Err(())),
        Message::Ping(_) | Message::Pong(_) => None,
    }
}

/// A request after `hello`, or why the connection must close.
pub(super) fn command(conn: QueueConn, message: FromClient) -> Result<Command, &'static str> {
    Ok(match message {
        FromClient::Hello { .. } => return Err("Send hello only once."),
        FromClient::CreateParty {} => Command::CreateParty { conn },
        FromClient::JoinParty { code } if code.trim().len() == CODE_LENGTH => {
            Command::JoinParty { conn, code }
        }
        // A wrong-length code cannot exist; refuse it like an unknown one.
        FromClient::JoinParty { .. } => Command::JoinParty {
            conn,
            code: String::new(),
        },
        FromClient::LeaveParty {} => Command::LeaveParty { conn },
        FromClient::Queue { mode, .. } => Command::Queue {
            conn,
            mode: Queue::from_id(&mode).ok_or("Unknown queue.")?,
        },
        FromClient::Cancel {} => Command::Cancel { conn },
        FromClient::Accept {} => Command::Accept { conn },
        FromClient::Decline {} => Command::Decline { conn },
        FromClient::CreateLobby { mode, .. } => Command::CreateLobby {
            conn,
            mode: match mode {
                Some(id) => Mode::from_id(&id).ok_or("Unknown match size.")?,
                None => Mode::Duel,
            },
        },
        FromClient::JoinLobby { code, .. } if code.trim().len() == CODE_LENGTH => {
            Command::JoinLobby { conn, code }
        }
        FromClient::JoinLobby { .. } => Command::JoinLobby {
            conn,
            code: String::new(),
        },
        FromClient::LeaveLobby {} => Command::LeaveLobby { conn },
        FromClient::SetLobbySlot { slot } => Command::SetLobbySlot { conn, slot },
        FromClient::MoveLobbyMember { member, slot } => {
            Command::MoveLobbyMember { conn, member, slot }
        }
        FromClient::KickLobbyMember { member } => Command::KickLobbyMember { conn, member },
        FromClient::TransferLobbyHost { member } => Command::TransferLobbyHost { conn, member },
        FromClient::SetLobbyMode { mode } => Command::SetLobbyMode {
            conn,
            mode: Mode::from_id(&mode).ok_or("Unknown match size.")?,
        },
        FromClient::SetLobbySettings { settings } => Command::SetLobbySettings { conn, settings },
        FromClient::StartLobby {} => Command::StartLobby { conn },
        // Needs the store; checked by the connection first.
        FromClient::Invite { .. } => return Err("Invite through the connection."),
        FromClient::Chat { .. } | FromClient::Whisper { .. } => {
            return Err("Chat through the connection.");
        }
        FromClient::Ignore { handle } => Command::Ignore {
            conn,
            handle: handle.to_ascii_lowercase(),
            on: true,
        },
        FromClient::Unignore { handle } => Command::Ignore {
            conn,
            handle: handle.to_ascii_lowercase(),
            on: false,
        },
        // Needs the store to find a friend; checked by the connection first.
        FromClient::WorldJoin { .. } => return Err("Join the hub through the connection."),
        FromClient::WorldLeave {} => Command::WorldLeave { conn },
        // No handle is longer; such a name matches nobody.
        FromClient::Challenge { handle, .. } if handle.len() <= MAX_HANDLE_TEXT => {
            Command::Challenge { conn, handle }
        }
        FromClient::Challenge { .. } => Command::Challenge {
            conn,
            handle: String::new(),
        },
        FromClient::AnswerChallenge { from, accept, .. } if from.len() <= MAX_HANDLE_TEXT => {
            Command::AnswerChallenge { conn, from, accept }
        }
        FromClient::AnswerChallenge { accept, .. } => Command::AnswerChallenge {
            conn,
            from: String::new(),
            accept,
        },
        FromClient::WithdrawChallenge {} => Command::WithdrawChallenge { conn },
        // Checked by the connection first (`requested_class`).
        FromClient::SetClass { .. } => return Err("Set the class through the connection."),
        // Likewise (`requested_stats`).
        FromClient::SetStats { .. } => return Err("Set the build through the connection."),
    })
}

/// The class a request asks to play (ADR 0097): `set_class`, or the
/// optional `class` of an entry request (queue, custom lobby, challenge).
pub(super) fn requested_class(message: &FromClient) -> Option<&str> {
    match message {
        FromClient::SetClass { class } => Some(class),
        FromClient::Queue { class, .. }
        | FromClient::CreateLobby { class, .. }
        | FromClient::JoinLobby { class, .. }
        | FromClient::Challenge { class, .. }
        | FromClient::AnswerChallenge { class, .. } => class.as_deref(),
        _ => None,
    }
}

/// The build a request asks to play with (ADR 0168): `set_stats`, or the
/// optional `stats` of an entry request.
fn requested_stats(message: &FromClient) -> Option<AskedStats> {
    match message {
        FromClient::SetStats { stats } => Some(*stats),
        FromClient::Queue { stats, .. }
        | FromClient::CreateLobby { stats, .. }
        | FromClient::JoinLobby { stats, .. }
        | FromClient::Challenge { stats, .. }
        | FromClient::AnswerChallenge { stats, .. } => *stats,
        _ => None,
    }
}

/// The commands that make `message`'s class (ADR 0097) and build (ADR 0168)
/// the player's, or the refusal of the whole request: nothing of it applies
/// then.
pub(super) fn choices(conn: QueueConn, message: &FromClient) -> Result<Vec<Command>, &'static str> {
    let mut commands = Vec::new();
    if let Some(id) = requested_class(message) {
        let class = checked_class(message, id).map_err(|error| class_refusal(&error))?;
        commands.push(Command::SetClass { conn, class });
    }
    if let Some(asked) = requested_stats(message) {
        let stats = asked.checked().ok_or("invalid_stats")?;
        commands.push(Command::SetStats { conn, stats });
    }
    Ok(commands)
}

/// The refusal for a class nobody may play: `unknown_class` for an id no
/// class has, `class_unavailable` for a class whose kit is not built yet or
/// a test fixture (ADR 0099), `class_custom_only` for a class kept for
/// custom matches (the test class, slice 4.1) asked for a queue or a
/// challenge.
pub(super) fn class_refusal(error: &ticket::ClassError) -> &'static str {
    match error {
        ticket::ClassError::Unknown(_) => "unknown_class",
        ticket::ClassError::NotPlayable(_) | ticket::ClassError::NotOffered(_) => {
            "class_unavailable"
        }
        ticket::ClassError::CustomOnly(_) => "class_custom_only",
    }
}

/// The class a request may ask for (slice 4.1): a custom lobby request and
/// the standing choice (`set_class`) may name a class kept for custom
/// matches; a queue or challenge request may not.
fn checked_class(message: &FromClient, id: &str) -> Result<Class, ticket::ClassError> {
    match message {
        FromClient::SetClass { .. }
        | FromClient::CreateLobby { .. }
        | FromClient::JoinLobby { .. } => ticket::custom_class(Some(id)),
        _ => ticket::offered_class(Some(id)),
    }
}

/// Whether `conn`'s held class is kept for custom matches (slice 4.1), so
/// it may not enter a queue or a challenge with it.
pub(super) fn holds_custom_only(holders: &HashMap<QueueConn, Holder>, conn: QueueConn) -> bool {
    holders
        .get(&conn)
        .and_then(|holder| holder.class)
        .is_some_and(|class| arena_sim::data::CombatData::embedded().is_custom_only(class))
}

/// The class a seat of a door-formed match plays (slice 4.1): the held
/// choice, or the player default ([`Class::PLAYER_DEFAULT`]) for a player
/// who chose none. Outside a custom match (`custom` false) a class kept for
/// custom matches is never played: the queue and challenge requests refuse
/// it first, and a choice changed to it after them plays the player default.
/// Its build is the held one, or the default build (ADR 0168).
pub(super) fn door_seat(holder: Holder, custom: bool) -> Holder {
    let class = match holder.class {
        Some(class) if custom || !arena_sim::data::CombatData::embedded().is_custom_only(class) => {
            class
        }
        _ => Class::PLAYER_DEFAULT,
    };
    Holder {
        class: Some(class),
        stats: Some(holder.stats.unwrap_or_else(StatPoints::default_build)),
        ..holder
    }
}

/// The friend to join beside: the handle asked for, and the friend's account
/// when it is an accepted friend of `account`'s. Looking a friend up reads
/// the store, so it shares the per-account invite budget.
async fn follow_of(
    door: &Door,
    account: Option<u64>,
    friend: Option<String>,
) -> Option<(String, Option<u64>)> {
    let name = friend?;
    let found = match (door.identity.as_ref(), account) {
        (Some(identity), Some(account))
            if name.len() <= 32 && door.invites.take(account, Instant::now()).is_ok() =>
        {
            friend_by_handle(identity, account, &name)
                .await
                .ok()
                .flatten()
        }
        _ => None,
    };
    Some((name, found))
}

/// Checks an invite before it reaches the matchmaker: the inviter is logged
/// in and under its invite limit, and `handle` is a friend of theirs. A
/// stranger and a missing handle get the same refusal.
async fn check_invite(
    door: &Door,
    conn: QueueConn,
    account: Option<u64>,
    handle: String,
) -> Result<Command, &'static str> {
    let (Some(identity), Some(account)) = (door.identity.as_ref(), account) else {
        return Err("not_logged_in");
    };
    if door.invites.take(account, Instant::now()).is_err() {
        return Err("rate_limited");
    }
    if handle.len() > 32 {
        return Err("no_such_friend");
    }
    match friend_by_handle(identity, account, &handle).await {
        Ok(Some(to)) => Ok(Command::Invite {
            conn,
            from: account,
            to,
            to_handle: handle,
        }),
        Ok(None) => Err("no_such_friend"),
        Err(_) => Err("unavailable"),
    }
}

/// Sends a checked command to the matchmaker task, or the refusal to the
/// client; `false` once the connection should end.
async fn forward_or_refuse(
    socket: &mut WebSocket,
    door: &Door,
    checked: Result<Command, &'static str>,
) -> bool {
    match checked {
        Ok(command) => door.queue.send(command).await.is_ok(),
        Err(code) => say(socket, &ToClient::Refused { code: code.into() }).await,
    }
}

/// The friend of `account` holding `handle`; `None` for a stranger, a
/// block or no such handle alike.
pub(super) async fn friend_by_handle(
    identity: &crate::identity::Identity,
    account: u64,
    handle: &str,
) -> Result<Option<u64>, crate::identity::store::StoreError> {
    let Some(other) = identity.store.find_handle(handle).await? else {
        return Ok(None);
    };
    Ok(identity
        .store
        .are_friends(account, other)
        .await?
        .then_some(other))
}

async fn connection(socket: &mut WebSocket, door: Arc<Door>, address: IpAddr, holder: Holder) {
    let conn = door.next_conn.fetch_add(1, Ordering::Relaxed);
    let mut rate = RateWindow::new(MESSAGES_PER_SECOND, Instant::now());
    let mut stop = door.shutdown.subscribe();
    let mut chat_budget = ChatBudget::new(Instant::now());
    enum FirstError {
        RateLimited,
        BadRequest,
    }
    let first = tokio::time::timeout(HELLO_TIMEOUT, async {
        loop {
            match socket.recv().await {
                // Closing is leaving, not a malformed message.
                Some(Ok(Message::Close(_))) => return None,
                Some(Ok(message)) => match decode(message) {
                    None => {
                        if !rate.allow(Instant::now()) {
                            return Some(Err(FirstError::RateLimited));
                        }
                        continue;
                    }
                    Some(decoded) => return Some(decoded.map_err(|()| FirstError::BadRequest)),
                },
                _ => return None,
            }
        }
    })
    .await;
    let guest = match first {
        Err(_) => return refuse(socket, "bad_request", "Send hello within 5 s.").await,
        Ok(None) => return,
        Ok(Some(Err(FirstError::RateLimited))) => {
            return refuse(socket, "rate_limited", "Too many messages.").await;
        }
        Ok(Some(Ok(FromClient::Hello { guest }))) => match parse_guest(&guest) {
            Some(guest) => guest,
            None => return refuse(socket, "bad_request", "Unreadable guest id.").await,
        },
        Ok(Some(_)) => return refuse(socket, "bad_request", "Send hello first.").await,
    };
    let (sender, mut outbox) = mpsc::channel(OUTBOUND_QUEUE);
    let account = holder.account;
    let hello = Command::Hello {
        conn,
        guest,
        address,
        holder,
        out: sender,
    };
    if door.queue.send(hello).await.is_err() {
        return refuse(socket, "shutdown", "The matchmaker is not running.").await;
    }
    // Players this account blocked: their chat never reaches it. Read
    // after the hello, so a block made meanwhile arrives as a SetBlock.
    if let (Some(account), Some(identity)) = (account, door.identity.as_ref()) {
        let blocked = identity.store.blocked_by(account).await.unwrap_or_default();
        if !blocked.is_empty() {
            let _ = door.queue.send(Command::Blocks { conn, blocked }).await;
        }
    }
    loop {
        tokio::select! {
            // Drop the borrow `wait_for` returns before awaiting the refusal.
            _ = async { let _ = stop.wait_for(|stop| *stop).await; } => {
                refuse(socket, "shutdown", "The matchmaker is restarting. Try again in a moment.").await;
                break;
            }
            incoming = socket.recv() => {
                let message = match incoming {
                    Some(Ok(Message::Close(_))) => break,
                    Some(Ok(message)) => {
                        let decoded = decode(message);
                        // Every message, control frames included, spends
                        // the connection's budget.
                        if !rate.allow(Instant::now()) {
                            refuse(socket, "rate_limited", "Too many messages.").await;
                            break;
                        }
                        match decoded {
                            None => continue,
                            Some(message) => message,
                        }
                    }
                    _ => break,
                };
                // Chat is cleaned, masked and rate-limited here.
                let message = match message {
                    Ok(FromClient::Chat { channel, text }) => {
                        let checked = check_chat(&door, &mut chat_budget, &text).and_then(|text| {
                            Channel::from_id(&channel)
                                .map(|channel| Command::Chat { conn, channel, text })
                                .ok_or("no_such_channel")
                        });
                        if !forward_or_refuse(socket, &door, checked).await {
                            break;
                        }
                        continue;
                    }
                    Ok(FromClient::Whisper { to, text }) => {
                        let checked = match check_chat(&door, &mut chat_budget, &text) {
                            Ok(text) => check_whisper(&door, conn, account, to, text).await,
                            Err(code) => Err(code),
                        };
                        if !forward_or_refuse(socket, &door, checked).await {
                            break;
                        }
                        continue;
                    }
                    other => other,
                };
                // Invites need the store, so they are checked here.
                let message = match message {
                    Ok(FromClient::WorldJoin { friend }) => {
                        let follow = follow_of(&door, account, friend).await;
                        if door
                            .queue
                            .send(Command::WorldJoin {
                                conn,
                                follow,
                                account,
                            })
                            .await
                            .is_err()
                        {
                            break;
                        }
                        continue;
                    }
                    Ok(FromClient::Invite { handle }) => {
                        match check_invite(&door, conn, account, handle).await {
                            Ok(command) => {
                                if door.queue.send(command).await.is_err() {
                                    break;
                                }
                            }
                            Err(code) => {
                                if !say(socket, &ToClient::Refused { code: code.into() }).await {
                                    break;
                                }
                            }
                        }
                        continue;
                    }
                    other => other,
                };
                // A class to play is checked here (ADR 0097): one nobody may
                // play, a test fixture (ADR 0099), or a class kept for
                // custom matches with a queue or challenge request (slice
                // 4.1) refuses the whole request, which then changes
                // nothing; an offered one is the player's before the
                // request runs. So is a build (ADR 0168): one over the
                // budget refuses the request.
                if let Ok(asked) = &message {
                    let chosen = match choices(conn, asked) {
                        Ok(chosen) => chosen,
                        Err(code) => {
                            if !say(socket, &ToClient::Refused { code: code.into() }).await {
                                break;
                            }
                            continue;
                        }
                    };
                    let mut closed = false;
                    for command in chosen {
                        closed |= door.queue.send(command).await.is_err();
                    }
                    if closed {
                        break;
                    }
                    if matches!(asked, FromClient::SetClass { .. } | FromClient::SetStats { .. }) {
                        continue;
                    }
                }
                let command = match message.map_err(|()| "Unreadable message.").and_then(|m| command(conn, m)) {
                    Ok(command) => command,
                    Err(why) => {
                        refuse(socket, "bad_request", why).await;
                        break;
                    }
                };
                if door.queue.send(command).await.is_err() {
                    break;
                }
            }
            outgoing = outbox.recv() => {
                let Some(message) = outgoing else { break };
                // The connection stays open after a match is found, so the
                // party can queue again when the match is over.
                let last = matches!(message, ToClient::Error { .. });
                if !say(socket, &message).await {
                    break;
                }
                if last {
                    let _ = socket.send(Message::Close(None)).await;
                    // Already out of the matchmaker.
                    return;
                }
            }
        }
    }
    let _ = door.queue.send(Command::Gone { conn }).await;
}
