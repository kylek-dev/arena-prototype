//! `GET /api/queue`: parties, queues, and private custom lobbies over a WebSocket (ADR 0046).
//!
//! The browser sends small JSON messages and receives the same.
//!
//! From the browser:
//! - `{"type":"hello","guest":"<32 hex>"}` first, within 5 s.
//! - `{"type":"create_party"}`, `{"type":"join_party","code":"K7P2QX"}`,
//!   `{"type":"leave_party"}`.
//! - `{"type":"queue","mode":"1v1"|"2v2"|"3v3"}` (party leader only),
//!   `{"type":"cancel"}`.
//! - `{"type":"accept"}` or `{"type":"decline"}` when a match is ready.
//! - `{"type":"create_lobby","mode":"1v1"|"2v2"|"3v3"}`,
//!   `{"type":"join_lobby","code":"K7P2QX"}`, `{"type":"leave_lobby"}`.
//! - `{"type":"set_lobby_slot","slot":"team_a"|"team_b"|"spectator"}`.
//! - Host-only custom lobby controls: `move_lobby_member`, `kick_lobby_member`,
//!   `transfer_lobby_host`, `set_lobby_mode`, `set_lobby_settings`, and
//!   `start_lobby` (rate-limited per client address via `door.creations`).
//! - `{"type":"set_class","class":"plaguedoctor"}`: the class (a data id) the
//!   player plays in its next matches (ADR 0097). `queue`, `create_lobby`,
//!   `join_lobby`, `challenge` and `answer_challenge` take the same optional
//!   `class`. A class no class file has is refused `unknown_class`, one whose
//!   kit is not built yet (`playable = false`) `class_unavailable`, and the
//!   request then changes nothing. Without a choice a seat plays the default
//!   class (ADR 0095).
//! - `{"type":"set_stats","stats":{"cast_speed":10,"crit":10,"defense":10,"ruin":0}}`:
//!   the build (stat points, ADR 0168) the player's next matches are played
//!   with. Every request that takes `class` takes the same optional `stats`.
//!   A negative number or a build over the budget is refused `invalid_stats`
//!   and the request then changes nothing, its `class` included. Without a
//!   choice a seat has the default build.
//!
//! From the door:
//! - `party` describes the player's party whenever it changes.
//! - `queued` while searching, every 2 s: how many wait in that queue, how
//!   long this search has run and the expected wait (when known).
//! - `ready_check` when a match is ready to accept and whenever someone
//!   accepts: how many accepted out of how many, whether this player did,
//!   and the time left. `requeued` when it failed because of someone else,
//!   and `stopped` when the party's search ended.
//! - `lobby` describes the player's private custom lobby whenever it changes;
//!   `lobby_left` notes leaving or being removed.
//! - `refused` turns a request down; the connection stays open.
//! - `match` carries the player's own seat ticket (or watch-only spectator
//!   ticket when `spectator` is true). The connection stays open, so the party
//!   or custom lobby stays together when the match is over.
//! - `error` comes before the door closes the connection.
//!
//! One task owns the [`Matchmaker`]; connections talk to it over channels.

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio::time::{Instant, MissedTickBehavior};
use tracing::Span;

use super::chat::{self as chat_rules, Channel, ChatBudget, ChatSeat};
use super::hub;
use super::worlds::{Placement as WorldPlacement, Worlds};
use super::{Door, unix_now};
use crate::RateWindow;
use crate::ingress;
use crate::logging::MatchId;
use crate::matchmaker::{
    CODE_LENGTH, Closed, Guest, LobbySlot, LobbyView, Matchmaker, Mode, Out, PartyView, Queue,
    QueueConn,
};
use crate::metrics::Metrics;
use crate::ticket::{self, Holder, MapId, MatchSettings};
use arena_protocol::Handle;
use arena_sim::classes::Class;
use arena_sim::stats::StatPoints;

mod messages;
pub use messages::*;
mod matchmaking;
pub(super) use matchmaking::*;
mod presence;
pub(super) use presence::*;
mod chat;
use chat::*;
mod matches;
use matches::*;
mod connection;
pub(super) use connection::*;

/// Largest message a queue client may send: room for 200 characters of chat
/// even when each is a 4-byte character escaped by the client.
const MAX_MESSAGE: usize = 4096;
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
const MESSAGES_PER_SECOND: u32 = 10;
const STATUS_EVERY: Duration = Duration::from_secs(2);
const TICK_EVERY: Duration = Duration::from_millis(250);
/// Messages buffered per connection; status updates are skipped when full.
const OUTBOUND_QUEUE: usize = 32;
/// Longest `Name#1234` a challenge names: anything longer names nobody.
const MAX_HANDLE_TEXT: usize = 32;

fn random_below(bound: usize) -> usize {
    (ticket::random_u64() % bound as u64) as usize
}

#[cfg(test)]
mod tests;
