//! `/api/preferences` (ADR 0205): the logged-in account's settings profiles
//! (keys, bars, layout, interface), so they follow the player between
//! browsers. The door keeps the page's JSON text without reading into it;
//! the page checks what it gets back like any imported profile file.

use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use tokio::time::Instant;

use super::auth::{account, no_store, refusal};
use super::{Door, unix_now};
use crate::identity::cookie_allowed;
use crate::identity::store::Preferences;

/// The largest profiles kept, in bytes. The page reads at most 200,000
/// characters (`parsePreferences`).
const MAX_PREFERENCES: usize = 256 * 1024;
/// The largest request: the text again as a JSON string, its quotes escaped.
pub(super) const MAX_BODY: usize = 2 * MAX_PREFERENCES;

#[derive(Debug, Deserialize)]
pub(super) struct Read {
    /// The revision the page has already.
    #[serde(default)]
    have: u64,
}

/// What is stored, or revision 0 for nothing. `age` (seconds since the
/// save) spares the page from trusting its own clock against ours.
fn shown(stored: Option<Preferences>, have: u64, error: Option<&str>) -> serde_json::Value {
    let mut body = match stored {
        Some(stored) if stored.revision == have => {
            serde_json::json!({ "revision": stored.revision })
        }
        Some(stored) => serde_json::json!({
            "revision": stored.revision,
            "preferences": stored.data,
            "age": unix_now().saturating_sub(stored.saved),
        }),
        None => serde_json::json!({ "revision": 0 }),
    };
    if let Some(error) = error {
        body["error"] = error.into();
    }
    body
}

/// `GET /api/preferences[?have=<revision>]`.
pub(super) async fn read(
    State(door): State<Arc<Door>>,
    headers: HeaderMap,
    Query(asked): Query<Read>,
) -> Response {
    let Some(identity) = door.identity.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(me) = account(&door, &headers, false).await else {
        return refusal(StatusCode::UNAUTHORIZED, "not_logged_in", None);
    };
    if door.preferences.take(me.id, Instant::now()).is_err() {
        return refusal(StatusCode::TOO_MANY_REQUESTS, "rate_limited", None);
    }
    let Ok(stored) = identity.store.preferences(me.id).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    no_store(Json(shown(stored, asked.have, None)).into_response())
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Save {
    /// The revision these profiles were changed from; 0 for none.
    base: u64,
    /// The profiles as JSON text.
    preferences: String,
}

/// Whether `text` is one JSON object. Only its syntax is checked.
fn is_object(text: &str) -> bool {
    text.trim_start().starts_with('{')
        && serde_json::from_str::<serde::de::IgnoredAny>(text).is_ok()
}

/// `POST /api/preferences` `{"base", "preferences"}`.
pub(super) async fn save(
    State(door): State<Arc<Door>>,
    headers: HeaderMap,
    body: Result<Json<Save>, JsonRejection>,
) -> Response {
    let Some(identity) = door.identity.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !cookie_allowed(&door.config.origins, &headers, true) {
        return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
    }
    let Some(me) = account(&door, &headers, true).await else {
        return refusal(StatusCode::UNAUTHORIZED, "not_logged_in", None);
    };
    if door.preferences.take(me.id, Instant::now()).is_err() {
        return refusal(StatusCode::TOO_MANY_REQUESTS, "rate_limited", None);
    }
    let save = match body {
        Ok(Json(save)) => save,
        Err(problem) if problem.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            return refusal(StatusCode::PAYLOAD_TOO_LARGE, "too_large", None);
        }
        Err(_) => return refusal(StatusCode::UNPROCESSABLE_ENTITY, "invalid", None),
    };
    if save.preferences.len() > MAX_PREFERENCES {
        return refusal(StatusCode::PAYLOAD_TOO_LARGE, "too_large", None);
    }
    if !is_object(&save.preferences) || i64::try_from(save.base).is_err() {
        return refusal(StatusCode::UNPROCESSABLE_ENTITY, "invalid", None);
    }
    let saved = identity
        .store
        .save_preferences(me.id, save.base, &save.preferences, unix_now())
        .await;
    match saved {
        Ok(Some(revision)) => {
            no_store(Json(serde_json::json!({ "revision": revision })).into_response())
        }
        // Another device saved first: the page gets that save to merge.
        Ok(None) => match identity.store.preferences(me.id).await {
            Ok(stored) => no_store(
                (
                    StatusCode::CONFLICT,
                    Json(shown(stored, 0, Some("changed"))),
                )
                    .into_response(),
            ),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
