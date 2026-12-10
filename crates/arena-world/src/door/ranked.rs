//! Ranked in the door (ADR 0089): who may queue ranked, the ratings the
//! queue matches by, the leaver lockout, and `GET /api/ranked`.
//!
//! The ratings themselves live in the match results database and change
//! only when a ranked result is kept (`results::store`). The door keeps a
//! copy of each connected account's means, read when it says hello and
//! updated after each of its ranked matches, so queueing never waits on
//! the database.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use tokio::time::Instant;

use super::Door;
use super::auth::{account, no_store, refusal};
use crate::matchmaker::Queue;
use crate::ranked::{self, LEAVER_LOCKOUT, Rank, Skill, Tier};
use crate::results::Recorded;
use crate::results::store::{BracketRating, RatingChange};

/// The queue task's ranked state.
#[derive(Default)]
pub(super) struct Ranked {
    /// Each connected account's mean rating per bracket, whole points.
    means: HashMap<u64, [i64; 3]>,
    /// Accounts that left a ranked match, and until when they may not
    /// queue ranked.
    locked: HashMap<u64, Instant>,
}

impl Ranked {
    /// Whether a party of `accounts` (one per member; `None` for a guest)
    /// may queue `queue`, and if so the party's mean rating.
    pub(super) fn entry(
        &mut self,
        ranked_on: bool,
        queue: Queue,
        accounts: &[Option<u64>],
        now: Instant,
    ) -> Result<i64, &'static str> {
        if !queue.ranked {
            return Ok(0);
        }
        if !ranked_on {
            return Err("ranked_unavailable");
        }
        let Some(accounts) = accounts.iter().copied().collect::<Option<Vec<u64>>>() else {
            return Err("ranked_needs_account");
        };
        self.locked.retain(|_, until| *until > now);
        if accounts
            .iter()
            .any(|account| self.locked.contains_key(account))
        {
            return Err("ranked_locked");
        }
        let total: i64 = accounts
            .iter()
            .map(|account| {
                self.means
                    .get(account)
                    .map_or(Skill::default().points(), |means| means[queue.mode.index()])
            })
            .sum();
        Ok(total / accounts.len().max(1) as i64)
    }

    /// The ratings read for `account` when it said hello.
    pub(super) fn loaded(&mut self, account: u64, ratings: &[BracketRating]) {
        let means = self
            .means
            .entry(account)
            .or_insert([Skill::default().points(); 3]);
        for rating in ratings {
            means[rating.mode.index()] = rating.skill.points();
        }
    }

    /// A ranked match changed these ratings.
    pub(super) fn rated(&mut self, change: &RatingChange) {
        if let Some(means) = self.means.get_mut(&change.account) {
            means[change.after.mode.index()] = change.after.skill.points();
        }
    }

    /// `account` has no connection left: its copy goes.
    pub(super) fn gone(&mut self, account: u64) {
        self.means.remove(&account);
    }

    /// Locks out of ranked everyone with an account who left `recorded`
    /// (or never joined it), if it was ranked.
    pub(super) fn leavers(&mut self, recorded: &Recorded, now: Instant) {
        if !recorded.ranked {
            return;
        }
        for player in recorded.players.iter().filter(|player| player.left) {
            if let Some(account) = player.account {
                self.locked.insert(account, now + LEAVER_LOCKOUT);
            }
        }
    }
}

/// A bracket's standing as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown {
    pub mode: String,
    /// `None` until placed.
    pub points: Option<i32>,
    pub tier: Option<Tier>,
    /// 3 (lowest) to 1 below Prime.
    pub division: Option<u8>,
    pub played: u32,
    pub placements_left: u32,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

impl Shown {
    pub(super) fn of(rating: &BracketRating) -> Self {
        let placed = ranked::placed(rating.played);
        let rank = placed.then(|| Rank::of(rating.points));
        Self {
            mode: rating.mode.id().into(),
            points: placed.then_some(rating.points),
            tier: rank.map(|rank| rank.tier),
            division: rank.and_then(|rank| rank.division),
            played: rating.played,
            placements_left: ranked::PLACEMENTS.saturating_sub(rating.played),
            wins: rating.wins,
            losses: rating.losses,
            draws: rating.draws,
        }
    }
}

/// The queue message telling an account what a ranked match did.
pub(super) fn rated_message(change: &RatingChange) -> super::queue::ToClient {
    super::queue::ToClient::Rated {
        queue: Queue::ranked(change.after.mode).id().into(),
        standing: change.standing.id().into(),
        before: Shown::of(&change.before),
        after: Shown::of(&change.after),
    }
}

/// `GET /api/ranked`: the logged-in account's standing in each bracket
/// this season. 401 for a guest, 404 without a results database.
pub(super) async fn standing(State(door): State<Arc<Door>>, headers: HeaderMap) -> Response {
    let Some(store) = door.matches.as_ref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(me) = account(&door, &headers, false).await else {
        return refusal(StatusCode::UNAUTHORIZED, "not_logged_in", None);
    };
    if door.history_reads.take(me.id, Instant::now()).is_err() {
        return refusal(StatusCode::TOO_MANY_REQUESTS, "rate_limited", None);
    }
    let Ok((season, ratings)) = store.ratings(me.id).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let brackets: Vec<Shown> = ratings.iter().map(Shown::of).collect();
    no_store(
        Json(serde_json::json!({
            "season": { "name": season.name, "preseason": season.preseason },
            "brackets": brackets,
        }))
        .into_response(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matchmaker::Mode;
    use crate::results::{Kind, Outcome, Player, Standing};
    use arena_protocol::FighterScore;

    #[test]
    fn ranked_needs_the_store_an_account_for_everyone_and_no_lockout() {
        let mut ranked = Ranked::default();
        let now = Instant::now();
        let duel = Queue::ranked(Mode::Duel);
        assert_eq!(
            ranked.entry(false, Queue::unranked(Mode::Duel), &[None], now),
            Ok(0)
        );
        assert_eq!(
            ranked.entry(false, duel, &[Some(1)], now),
            Err("ranked_unavailable")
        );
        let pair = Queue::ranked(Mode::Team2v2);
        assert_eq!(
            ranked.entry(true, pair, &[Some(1), None], now),
            Err("ranked_needs_account")
        );
        assert_eq!(
            ranked.entry(true, duel, &[Some(1)], now),
            Ok(1500),
            "a new rating"
        );
        let mut strong = BracketRating::new(Mode::Team2v2);
        strong.skill.mu = 1900 * ranked::SCALE;
        ranked.loaded(1, &[strong]);
        assert_eq!(ranked.entry(true, pair, &[Some(1), Some(2)], now), Ok(1700));
        assert_eq!(ranked.entry(true, duel, &[Some(1)], now), Ok(1500));

        let player = |account, left| Player {
            seat: 0,
            team: 0,
            account,
            handle: None,
            standing: Standing::Lost,
            left,
            joined: true,
            score: FighterScore::default(),
        };
        let mut recorded = Recorded {
            match_id: 1,
            kind: Kind::Queue,
            mode: Mode::Duel,
            ranked: false,
            outcome: Outcome::Draw,
            ticks: 0,
            ended: 0,
            players: vec![player(Some(1), true), player(Some(2), false)],
        };
        ranked.leavers(&recorded, now);
        assert_eq!(
            ranked.entry(true, duel, &[Some(1)], now),
            Ok(1500),
            "unranked: no lockout"
        );
        recorded.ranked = true;
        ranked.leavers(&recorded, now);
        assert_eq!(
            ranked.entry(true, duel, &[Some(1)], now),
            Err("ranked_locked")
        );
        assert_eq!(ranked.entry(true, duel, &[Some(2)], now), Ok(1500));
        let later = now + LEAVER_LOCKOUT;
        assert_eq!(
            ranked.entry(true, duel, &[Some(1)], later),
            Ok(1500),
            "it runs out"
        );
    }

    #[test]
    fn placements_hide_points_and_tiers() {
        let mut rating = BracketRating::new(Mode::Team3v3);
        rating.played = 2;
        let shown = Shown::of(&rating);
        assert_eq!(
            (shown.points, shown.tier, shown.placements_left),
            (None, None, 3)
        );
        rating.played = ranked::PLACEMENTS;
        rating.points = 1350;
        let shown = Shown::of(&rating);
        assert_eq!(shown.points, Some(1350));
        assert_eq!(
            (shown.tier, shown.division),
            (Some(Tier::Vanguard), Some(3))
        );
        assert_eq!(shown.placements_left, 0);
    }
}
