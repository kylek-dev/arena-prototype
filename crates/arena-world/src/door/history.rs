//! `GET /api/matches/history` (ADR 0087): the logged-in account's newest
//! matches from the match results database, for the Match history panel.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use tokio::time::Instant;

use super::Door;
use super::auth::{account, no_store, refusal};
use crate::results::store::{HISTORY_LIMIT, HistoryMatch};

pub(super) async fn list(State(door): State<Arc<Door>>, headers: HeaderMap) -> Response {
    let Some(store) = door.matches.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(me) = account(&door, &headers, false).await else {
        return refusal(StatusCode::UNAUTHORIZED, "not_logged_in", None);
    };
    if door.history_reads.take(me.id, Instant::now()).is_err() {
        return refusal(StatusCode::TOO_MANY_REQUESTS, "rate_limited", None);
    }
    let Ok(history) = store.history(me.id, HISTORY_LIMIT).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let matches: Vec<serde_json::Value> = history.iter().map(entry).collect();
    no_store(Json(serde_json::json!({ "matches": matches })).into_response())
}

/// One match as the page reads it.
fn entry(game: &HistoryMatch) -> serde_json::Value {
    let mine = game.players.iter().find(|player| player.me);
    let players: Vec<serde_json::Value> = game
        .players
        .iter()
        .map(|player| {
            serde_json::json!({
                "handle": player.handle.map(|handle| handle.to_string()),
                "team": player.team,
                "me": player.me,
                "standing": player.standing.id(),
                "left": player.left,
                "damage_done": player.score.damage_done,
                "damage_taken": player.score.damage_taken,
                "healing_done": player.score.healing_done,
                "healing_received": player.score.healing_received,
                "killing_blows": player.score.killing_blows,
            })
        })
        .collect();
    serde_json::json!({
        "id": format!("{:016x}", game.match_id),
        "kind": game.kind.id(),
        "mode": game.mode.id(),
        "outcome": game.outcome.id(),
        "standing": mine.map(|player| player.standing.id()),
        "team": mine.map(|player| player.team),
        "seconds": game.ticks / arena_sim::TICKS_PER_SECOND,
        "ended": game.ended,
        "ranked": game.ranked,
        "rating": game.rating.map(|change| serde_json::json!({
            "before": change.before,
            "after": change.after,
            "played": change.played,
            "placed": crate::ranked::placed(change.played),
        })),
        "players": players,
    })
}
