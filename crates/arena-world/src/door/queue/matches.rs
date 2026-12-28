//! Matches from ready to over: tickets, results and ratings.

use super::*;

/// After [`IN_MATCH`], how much longer an issued match waits for its result.
pub(super) const ISSUED_GRACE: Duration = Duration::from_secs(5 * 60);

/// What the door issued for a match: how it was made and who each seat's
/// ticket was for.
pub(super) fn issued_match(
    kind: crate::results::Kind,
    mode: Mode,
    seats: &[QueueConn],
    holders: &HashMap<QueueConn, Holder>,
) -> crate::results::Issued {
    crate::results::Issued {
        kind,
        mode,
        ranked: false,
        seats: seats
            .iter()
            .map(|conn| holders.get(conn).cloned().unwrap_or_default())
            .collect(),
    }
}

/// Checks a signed result against the match the door issued and keeps it
/// in the matches database (off the matchmaker task).
pub(super) fn keep_result(
    door: &Arc<Door>,
    issued: &crate::results::Issued,
    report: &crate::results::MatchReport,
) -> Option<crate::results::Recorded> {
    let recorded = match issued.record(report, unix_now()) {
        Ok(recorded) => recorded,
        Err(crate::results::Refusal::NoAccounts) => return None,
        Err(refusal) => {
            Metrics::add(&door.metrics.results_refused, 1);
            tracing::warn!(
                match_id = %MatchId(report.match_id),
                refusal = ?refusal,
                "match result refused: its seats are not the match issued"
            );
            return None;
        }
    };
    if door.matches.is_none() && door.economy.is_none() {
        return None;
    }
    let door = door.clone();
    let kept = recorded.clone();
    tokio::spawn(async move {
        if let Some(store) = door.matches.clone() {
            match store.record(&recorded).await {
                Ok(kept) => {
                    Metrics::add(&door.metrics.results_recorded, 1);
                    if !kept.changes.is_empty() {
                        let changes = kept.changes;
                        let _ = door.queue.send(Command::Rated { changes }).await;
                    }
                }
                Err(error) => {
                    Metrics::add(&door.metrics.results_failed, 1);
                    tracing::warn!(
                        match_id = %MatchId(recorded.match_id),
                        %error,
                        "match result not kept"
                    );
                }
            }
        }
        // After the rating, so the page hears the rating change first;
        // the economy's ledger pays each account once, kept or not.
        crate::door::rewards::pay(&door, &recorded).await;
    });
    Some(kept)
}

/// Reads `account`'s ratings for ranked matching, off the matchmaker task.
pub(super) fn load_ratings(
    door: &Arc<Door>,
    store: Arc<crate::results::store::MatchStore>,
    account: u64,
) {
    let door = door.clone();
    tokio::spawn(async move {
        match store.ratings(account).await {
            Ok((_, ratings)) => {
                let _ = door.queue.send(Command::Ratings { account, ratings }).await;
            }
            Err(error) => {
                tracing::warn!(%error, "ratings not read; ranked matches by a new rating")
            }
        }
    });
}

/// Asks the world server about each seated match and reports those that
/// ended, and the signed result of each whose round is decided: a live
/// match lingering on its scoreboard reports it too (ADR 0088, amended
/// 2026-12-14), and stays seated until it ends. Unknown matches (no one
/// has joined yet, or a restarted server) stay seated until the in-match
/// window runs out.
pub(super) async fn check_matches(door: Arc<Door>, ids: Vec<u64>) {
    let (Some(client), Some(base)) = (&door.world_status, &door.config.world_status) else {
        return;
    };
    let base = base.trim_end_matches('/');
    // At most this many questions in flight at once.
    let gate = Arc::new(tokio::sync::Semaphore::new(16));
    let mut asks = tokio::task::JoinSet::new();
    for id in ids {
        let (client, gate) = (client.clone(), gate.clone());
        let key = door.config.key.clone();
        let url = format!("{base}/matches/{id:016x}");
        asks.spawn(async move {
            let _permit = gate.acquire_owned().await.ok();
            let reply = client.get(url).send().await.map_err(|_| ())?;
            match reply.status() {
                // Not joined yet, or a restarted server: stays seated.
                reqwest::StatusCode::NOT_FOUND => return Ok(None),
                status if !status.is_success() => return Err(()),
                _ => {}
            }
            let tag = reply
                .headers()
                .get(crate::results::RESULT_SIGNATURE)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            let body = reply.bytes().await.map_err(|_| ())?;
            let status: crate::MatchStatus = serde_json::from_slice(&body).map_err(|_| ())?;
            let ended = status.state == crate::MatchState::Ended;
            // The result counts only when the world server signed it. A
            // live match lingering on its scoreboard has it too, from the
            // tick its round was decided (rewards need not wait out the
            // linger); the match stays seated until it ends.
            let report = crate::results::verified(&key, id, &body, tag.as_deref(), status.result);
            Ok((ended || report.is_some()).then_some((id, ended, report)))
        });
    }
    let (mut ended, mut reports, mut failed) = (Vec::new(), Vec::new(), 0);
    while let Some(answer) = asks.join_next().await {
        match answer {
            Ok(Ok(Some((id, over, report)))) => {
                if over {
                    ended.push(id);
                }
                reports.extend(report);
            }
            Ok(Ok(None)) => {}
            _ => failed += 1,
        }
    }
    if failed > 0 {
        warn_unanswered(failed);
    }
    if !ended.is_empty() || !reports.is_empty() {
        let _ = door
            .queue
            .send(Command::MatchesEnded {
                ids: ended,
                reports,
            })
            .await;
    }
}

/// Unanswered match checks leave players in the 21-minute window: say so,
/// at most once a minute.
fn warn_unanswered(failed: usize) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let last = LAST.load(Ordering::Relaxed);
    if now >= last + 60
        && LAST
            .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    {
        tracing::warn!(
            failed,
            "the world server did not answer match checks; check --world-status"
        );
    }
}

/// A ticket takes its player out of the hub (the door's or a world); others
/// see them go next tick.
pub(super) fn leave_hub_for_match(
    worlds: &mut Worlds,
    directory: &mut DirectoryState,
    conns: &Senders,
    conn: QueueConn,
) {
    directory.drop_held(conn);
    if worlds.leave(conn) {
        send(
            conns,
            conn,
            ToClient::HubLeft {
                reason: hub::Left::Match.id().into(),
            },
        );
    }
}

/// Where a match without custom settings came from.
#[derive(Clone, Copy)]
pub(super) enum Formed {
    Queue,
    /// An accepted 1v1 challenge (ADR 0060).
    Challenge,
}

/// Issues a queue (or challenge) match's tickets; returns its id.
pub(super) fn start_match(
    door: &Door,
    conns: &Senders,
    holders: &HashMap<QueueConn, Holder>,
    mode: Mode,
    seats: &[QueueConn],
    formed: Formed,
) -> u64 {
    let expires = unix_now() + door.config.ticket_ttl.as_secs();
    let seat_accounts: Vec<Holder> = seats
        .iter()
        .map(|conn| door_seat(holders.get(conn).cloned().unwrap_or_default(), false))
        .collect();
    // The queue draws the map here, for ranked matches too; the tickets sign
    // it, so every seat gets the same one. A challenge names no map and is
    // fought in the Colosseum.
    let settings = match formed {
        Formed::Queue => Some(MatchSettings {
            map: MapId::drawn(ticket::random_u64()),
            ..MatchSettings::default()
        }),
        Formed::Challenge => None,
    };
    let created = ticket::issue_seats(
        &door.config.key,
        mode.team_size(),
        settings,
        &seat_accounts,
        &[],
        expires,
    )
    .expect("queue modes have playable team sizes");
    Metrics::add(&door.metrics.issued, 1);
    Metrics::add(&door.metrics.tickets, created.tickets.len() as u64);
    match formed {
        Formed::Queue => {
            Metrics::add(&door.metrics.queue_matches, 1);
            tracing::info!(
                match_id = %MatchId(created.match_id),
                mode = mode.id(),
                team_size = mode.team_size(),
                map = settings.unwrap_or_default().map.id(),
                "match formed from the queue"
            );
        }
        Formed::Challenge => {
            Metrics::add(&door.metrics.challenge_matches, 1);
            tracing::info!(
                match_id = %MatchId(created.match_id),
                mode = mode.id(),
                "match started from a challenge"
            );
        }
    }
    for (seat, (conn, ticket)) in seats.iter().zip(created.tickets).enumerate() {
        if let Some(sender) = conns.get(conn) {
            let _ = sender.try_send(ToClient::Match {
                mode: mode.id().into(),
                match_id: format!("{:016x}", created.match_id),
                seat,
                spectator: false,
                server: door.config.world_server.clone(),
                ticket,
                expires,
            });
        }
    }
    created.match_id
}

#[allow(clippy::too_many_arguments)]
pub(super) fn start_custom_match(
    door: &Door,
    conns: &Senders,
    addresses: &HashMap<QueueConn, IpAddr>,
    holders: &HashMap<QueueConn, Holder>,
    now: Instant,
    host: QueueConn,
    mode: Mode,
    settings: MatchSettings,
    seats: Vec<QueueConn>,
    spectators: Vec<QueueConn>,
) -> Option<u64> {
    if let Some(&address) = addresses.get(&host)
        && door.creations.take(address, now).is_err()
    {
        Metrics::add(&door.metrics.refused_rate, 1);
        send(
            conns,
            host,
            ToClient::Refused {
                code: "rate_limited".into(),
            },
        );
        return None;
    }
    let expires = unix_now() + door.config.ticket_ttl.as_secs();
    let spectators = if settings.allow_spectators {
        spectators
    } else {
        Vec::new()
    };
    let account_of = |conn: &QueueConn| holders.get(conn).cloned().unwrap_or_default();
    let created = ticket::issue_seats(
        &door.config.key,
        mode.team_size(),
        Some(settings),
        &seats
            .iter()
            .map(|conn| door_seat(account_of(conn), true))
            .collect::<Vec<_>>(),
        &spectators.iter().map(account_of).collect::<Vec<_>>(),
        expires,
    )
    .expect("validated custom lobby settings and mode");
    Metrics::add(&door.metrics.issued, 1);
    Metrics::add(&door.metrics.custom_matches, 1);
    Metrics::add(
        &door.metrics.tickets,
        (created.tickets.len() + created.spectator_tickets.len()) as u64,
    );
    crate::control_span!(
        parent: None,
        "lobby.start",
        match_id = %MatchId(created.match_id),
        mode = mode.id()
    )
    .in_scope(|| {
        tracing::info!(
            match_id = %MatchId(created.match_id),
            mode = mode.id(),
            team_size = mode.team_size(),
            map = settings.map.id(),
            round_seconds = settings.round_seconds,
            spectators = spectators.len(),
            "match started from a custom lobby"
        );
    });
    let match_id = format!("{:016x}", created.match_id);
    for (seat, (conn, ticket)) in seats.into_iter().zip(created.tickets).enumerate() {
        if let Some(sender) = conns.get(&conn) {
            let _ = sender.try_send(ToClient::Match {
                mode: mode.id().into(),
                match_id: match_id.clone(),
                seat,
                spectator: false,
                server: door.config.world_server.clone(),
                ticket,
                expires,
            });
        }
    }
    for (conn, ticket) in spectators.into_iter().zip(created.spectator_tickets) {
        if let Some(sender) = conns.get(&conn) {
            let _ = sender.try_send(ToClient::Match {
                mode: mode.id().into(),
                match_id: match_id.clone(),
                seat: 0,
                spectator: true,
                server: door.config.world_server.clone(),
                ticket,
                expires,
            });
        }
    }
    Some(created.match_id)
}
