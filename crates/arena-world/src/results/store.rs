//! The match results database (ADR 0087): a PostgreSQL database of its own
//! (`ARENA_MATCHES_DATABASE_URL`, never the accounts database), created and
//! upgraded by numbered migrations on start.
//!
//! Every seat of a recorded match is kept, guests too (without an account),
//! so an account's history shows everyone it played with and against.

use arena_protocol::{FighterScore, Handle};
use deadpool_postgres::Pool;

use super::{Kind, Outcome, Recorded, Standing};
use crate::identity::store::{Database, StoreResult, open};
use crate::matchmaker::Mode;
use crate::ranked::{self, Skill};

const MIGRATION_LOCK: i64 = 0x6172_656e_615f_6d61; // "arena_ma"

/// Schema changes, applied in order once each. Never edit a released one:
/// add the next.
const MIGRATIONS: &[(i32, &str)] = &[
    (
        1,
        "
    CREATE TABLE matches (
        id BIGINT PRIMARY KEY,
        -- queue, challenge or custom.
        kind TEXT NOT NULL,
        -- 1v1, 2v2 or 3v3.
        mode TEXT NOT NULL,
        -- team_a, team_b, draw or time_limit.
        outcome TEXT NOT NULL,
        ticks BIGINT NOT NULL,
        -- Unix seconds.
        ended BIGINT NOT NULL
    );
    CREATE TABLE match_players (
        match_id BIGINT NOT NULL REFERENCES matches (id) ON DELETE CASCADE,
        seat SMALLINT NOT NULL,
        team SMALLINT NOT NULL,
        -- NULL for guests.
        account BIGINT,
        handle_name TEXT,
        handle_number INTEGER,
        -- won, lost or draw.
        standing TEXT NOT NULL,
        -- Never joined, or gone before the end.
        left_early BOOLEAN NOT NULL,
        damage_done BIGINT NOT NULL,
        damage_taken BIGINT NOT NULL,
        healing_done BIGINT NOT NULL,
        healing_received BIGINT NOT NULL,
        killing_blows INTEGER NOT NULL,
        PRIMARY KEY (match_id, seat)
    );
    CREATE INDEX match_players_by_account ON match_players (account, match_id)
        WHERE account IS NOT NULL;
    CREATE INDEX matches_by_end ON matches (ended);
    ",
    ),
    (
        2,
        // Ranked (ADR 0089): seasons, starting with the preseason, each
        // account's rating per bracket per season, and what each ranked
        // match did to it.
        "
    ALTER TABLE matches ADD COLUMN ranked BOOLEAN NOT NULL DEFAULT false;
    CREATE TABLE seasons (
        id INTEGER PRIMARY KEY,
        name TEXT NOT NULL,
        preseason BOOLEAN NOT NULL,
        started BIGINT NOT NULL,
        ended BIGINT
    );
    INSERT INTO seasons (id, name, preseason, started)
        VALUES (0, 'Preseason', true, EXTRACT(EPOCH FROM now())::BIGINT);
    CREATE TABLE ratings (
        season INTEGER NOT NULL REFERENCES seasons (id),
        account BIGINT NOT NULL,
        mode TEXT NOT NULL,
        mu BIGINT NOT NULL,
        sigma BIGINT NOT NULL,
        points INTEGER NOT NULL,
        played INTEGER NOT NULL,
        wins INTEGER NOT NULL,
        losses INTEGER NOT NULL,
        draws INTEGER NOT NULL,
        last_played BIGINT NOT NULL,
        PRIMARY KEY (season, account, mode)
    );
    CREATE INDEX ratings_by_account ON ratings (account);
    CREATE TABLE rating_changes (
        match_id BIGINT NOT NULL REFERENCES matches (id) ON DELETE CASCADE,
        account BIGINT NOT NULL,
        season INTEGER NOT NULL REFERENCES seasons (id),
        standing TEXT NOT NULL,
        points_before INTEGER NOT NULL,
        points_after INTEGER NOT NULL,
        played INTEGER NOT NULL,
        mu_before BIGINT NOT NULL,
        sigma_before BIGINT NOT NULL,
        mu_after BIGINT NOT NULL,
        sigma_after BIGINT NOT NULL,
        PRIMARY KEY (match_id, account)
    );
    CREATE INDEX rating_changes_by_account ON rating_changes (account);
    ",
    ),
];

/// The most matches one history read returns.
pub const HISTORY_LIMIT: i64 = 50;

pub struct MatchStore {
    pool: Pool,
}

/// One player of a match in a history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryPlayer {
    pub seat: u8,
    pub team: u8,
    /// Whether this is the account the history is for.
    pub me: bool,
    pub handle: Option<Handle>,
    pub standing: Standing,
    pub left: bool,
    pub score: FighterScore,
}

/// What one ranked match did to an account's shown rating.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointsChange {
    pub before: i32,
    pub after: i32,
    /// Ranked matches played in the bracket this season, this one included.
    pub played: u32,
}

/// One match of an account's history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryMatch {
    pub match_id: u64,
    pub kind: Kind,
    pub mode: Mode,
    pub ranked: bool,
    /// The account's own rating change, for a ranked match that rated it.
    pub rating: Option<PointsChange>,
    pub outcome: Outcome,
    pub ticks: u64,
    pub ended: u64,
    pub players: Vec<HistoryPlayer>,
}

/// A ranked season (ADR 0089).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Season {
    pub id: i32,
    pub name: String,
    pub preseason: bool,
    /// Unix seconds.
    pub started: u64,
}

/// An account's rating in one bracket in one season.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BracketRating {
    pub mode: Mode,
    pub skill: Skill,
    /// Shown points; 0 until placed.
    pub points: i32,
    pub played: u32,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    /// Unix seconds; 0 before the first match.
    pub last_played: u64,
}

impl BracketRating {
    /// Before any ranked match in the bracket.
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            skill: Skill::default(),
            points: 0,
            played: 0,
            wins: 0,
            losses: 0,
            draws: 0,
            last_played: 0,
        }
    }
}

/// What a ranked match did to one account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RatingChange {
    pub account: u64,
    /// What the match counted as (a leaver's loss, whatever the team did).
    pub standing: Standing,
    pub before: BracketRating,
    pub after: BracketRating,
}

/// A kept result.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// `false` when the match was already kept.
    pub new: bool,
    /// The ratings a new ranked match changed.
    pub changes: Vec<RatingChange>,
}

fn count(value: i32) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

fn rating_of(mode: Mode, row: &tokio_postgres::Row, at: usize) -> BracketRating {
    BracketRating {
        mode,
        skill: Skill {
            mu: row.get(at),
            sigma: row.get(at + 1),
        },
        points: row.get(at + 2),
        played: count(row.get(at + 3)),
        wins: count(row.get(at + 4)),
        losses: count(row.get(at + 5)),
        draws: count(row.get(at + 6)),
        last_played: u64::try_from(row.get::<_, i64>(at + 7)).unwrap_or(0),
    }
}

const RATING_COLUMNS: &str = "mu, sigma, points, played, wins, losses, draws, last_played";

impl MatchStore {
    pub async fn connect(database: &Database) -> StoreResult<Self> {
        let pool = open(database, "arena-door-matches", MIGRATION_LOCK, MIGRATIONS).await?;
        Ok(Self { pool })
    }

    /// Keeps `recorded`, and for a ranked match rates its accounts in the
    /// same transaction. Nothing new when it was already kept (a result is
    /// reported for as long as the world server remembers the match, so
    /// the door may hear it more than once).
    pub async fn record(&self, recorded: &Recorded) -> StoreResult<Kept> {
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;
        let inserted = transaction
            .execute(
                "INSERT INTO matches (id, kind, mode, outcome, ticks, ended, ranked)
                 VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (id) DO NOTHING",
                &[
                    &(recorded.match_id as i64),
                    &recorded.kind.id(),
                    &recorded.mode.id(),
                    &recorded.outcome.id(),
                    &(recorded.ticks as i64),
                    &(recorded.ended as i64),
                    &recorded.ranked,
                ],
            )
            .await?;
        if inserted == 0 {
            return Ok(Kept::default());
        }
        let insert = transaction
            .prepare(
                "INSERT INTO match_players (match_id, seat, team, account, handle_name,
                     handle_number, standing, left_early, damage_done, damage_taken,
                     healing_done, healing_received, killing_blows)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
            )
            .await?;
        for player in &recorded.players {
            transaction
                .execute(
                    &insert,
                    &[
                        &(recorded.match_id as i64),
                        &i16::from(player.seat),
                        &i16::from(player.team),
                        &player.account.map(|account| account as i64),
                        &player.handle.as_ref().map(Handle::name),
                        &player.handle.map(|handle| i32::from(handle.number)),
                        &player.standing.id(),
                        &player.left,
                        &i64::from(player.score.damage_done),
                        &i64::from(player.score.damage_taken),
                        &i64::from(player.score.healing_done),
                        &i64::from(player.score.healing_received),
                        &i32::from(player.score.killing_blows),
                    ],
                )
                .await?;
        }
        let changes = if recorded.ranked {
            rate(&transaction, recorded).await?
        } else {
            Vec::new()
        };
        transaction.commit().await?;
        Ok(Kept { new: true, changes })
    }

    /// The current season (the newest not ended).
    pub async fn season(&self) -> StoreResult<Season> {
        let client = self.pool.get().await?;
        let row = client
            .query_one(
                "SELECT id, name, preseason, started FROM seasons
                 WHERE ended IS NULL ORDER BY id DESC LIMIT 1",
                &[],
            )
            .await?;
        Ok(Season {
            id: row.get(0),
            name: row.get(1),
            preseason: row.get(2),
            started: u64::try_from(row.get::<_, i64>(3)).unwrap_or(0),
        })
    }

    /// `account`'s rating in each bracket this season (a new rating for a
    /// bracket it has not played).
    pub async fn ratings(&self, account: u64) -> StoreResult<(Season, Vec<BracketRating>)> {
        let season = self.season().await?;
        let client = self.pool.get().await?;
        let rows = client
            .query(
                &format!(
                    "SELECT mode, {RATING_COLUMNS} FROM ratings
                     WHERE season = $1 AND account = $2"
                ),
                &[&season.id, &(account as i64)],
            )
            .await?;
        let ratings = Mode::ALL
            .into_iter()
            .map(|mode| {
                rows.iter()
                    .find(|row| row.get::<_, &str>(0) == mode.id())
                    .map_or_else(|| BracketRating::new(mode), |row| rating_of(mode, row, 1))
            })
            .collect();
        Ok((season, ratings))
    }

    /// Forgets a deleted account: its seats keep their scores, for the other
    /// players' histories, but no longer name the account or its handle,
    /// and its ratings go.
    pub async fn forget(&self, account: u64) -> StoreResult<u64> {
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;
        let account = account as i64;
        let seats = transaction
            .execute(
                "UPDATE match_players
                 SET account = NULL, handle_name = NULL, handle_number = NULL
                 WHERE account = $1",
                &[&account],
            )
            .await?;
        transaction
            .execute("DELETE FROM rating_changes WHERE account = $1", &[&account])
            .await?;
        transaction
            .execute("DELETE FROM ratings WHERE account = $1", &[&account])
            .await?;
        transaction.commit().await?;
        Ok(seats)
    }

    /// `account`'s newest matches, newest first, at most `limit`
    /// (capped at [`HISTORY_LIMIT`]).
    pub async fn history(&self, account: u64, limit: i64) -> StoreResult<Vec<HistoryMatch>> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT m.id, m.kind, m.mode, m.outcome, m.ticks, m.ended,
                        p.seat, p.team, p.account, p.handle_name, p.handle_number,
                        p.standing, p.left_early, p.damage_done, p.damage_taken,
                        p.healing_done, p.healing_received, p.killing_blows,
                        m.ranked, c.points_before, c.points_after, c.played
                 FROM (SELECT m.* FROM matches m
                       JOIN match_players mine ON mine.match_id = m.id AND mine.account = $1
                       ORDER BY m.ended DESC, m.id DESC LIMIT $2) m
                 JOIN match_players p ON p.match_id = m.id
                 LEFT JOIN rating_changes c ON c.match_id = m.id AND c.account = $1
                 ORDER BY m.ended DESC, m.id DESC, p.seat",
                &[&(account as i64), &limit.clamp(1, HISTORY_LIMIT)],
            )
            .await?;
        let mut history: Vec<HistoryMatch> = Vec::new();
        for row in rows {
            let match_id = row.get::<_, i64>(0) as u64;
            if history.last().is_none_or(|last| last.match_id != match_id) {
                let (Some(kind), Some(mode), Some(outcome)) = (
                    Kind::from_id(row.get(1)),
                    Mode::from_id(row.get(2)),
                    Outcome::from_id(row.get(3)),
                ) else {
                    continue;
                };
                let points: Option<i32> = row.get(19);
                history.push(HistoryMatch {
                    match_id,
                    kind,
                    mode,
                    ranked: row.get(18),
                    rating: points.map(|before| PointsChange {
                        before,
                        after: row.get(20),
                        played: count(row.get(21)),
                    }),
                    outcome,
                    ticks: row.get::<_, i64>(4) as u64,
                    ended: row.get::<_, i64>(5) as u64,
                    players: Vec::new(),
                });
            }
            let Some(entry) = history.last_mut().filter(|last| last.match_id == match_id) else {
                continue;
            };
            let name: Option<String> = row.get(9);
            let number: Option<i32> = row.get(10);
            let handle = name
                .zip(number)
                .and_then(|(name, number)| Handle::new(&name, u16::try_from(number).ok()?));
            let Some(standing) = Standing::from_id(row.get(11)) else {
                continue;
            };
            let small = |index: usize| u32::try_from(row.get::<_, i64>(index)).unwrap_or(u32::MAX);
            entry.players.push(HistoryPlayer {
                seat: row.get::<_, i16>(6) as u8,
                team: row.get::<_, i16>(7) as u8,
                me: row.get::<_, Option<i64>>(8) == Some(account as i64),
                handle,
                standing,
                left: row.get(12),
                score: FighterScore {
                    damage_done: small(13),
                    damage_taken: small(14),
                    healing_done: small(15),
                    healing_received: small(16),
                    killing_blows: u16::try_from(row.get::<_, i32>(17)).unwrap_or(u16::MAX),
                },
            });
        }
        Ok(history)
    }
}

/// Rates a new ranked match's accounts (ADR 0089), in its transaction:
/// their rows are locked, so two matches ending at once rate in turn.
async fn rate(
    transaction: &deadpool_postgres::Transaction<'_>,
    recorded: &Recorded,
) -> StoreResult<Vec<RatingChange>> {
    let season: i32 = transaction
        .query_one(
            "SELECT id FROM seasons WHERE ended IS NULL ORDER BY id DESC LIMIT 1",
            &[],
        )
        .await?
        .get(0);
    let mode = recorded.mode;
    let accounts: Vec<i64> = recorded
        .players
        .iter()
        .filter_map(|player| player.account.map(|account| account as i64))
        .collect();
    let rows = transaction
        .query(
            &format!(
                "SELECT account, {RATING_COLUMNS} FROM ratings
                 WHERE season = $1 AND mode = $2 AND account = ANY($3)
                 ORDER BY account FOR UPDATE"
            ),
            &[&season, &mode.id(), &accounts],
        )
        .await?;
    let before = |account: Option<u64>| -> Option<BracketRating> {
        let account = account? as i64;
        Some(
            rows.iter()
                .find(|row| row.get::<_, i64>(0) == account)
                .map_or_else(|| BracketRating::new(mode), |row| rating_of(mode, row, 1)),
        )
    };
    let seats: Vec<ranked::Seat> = recorded
        .players
        .iter()
        .map(|player| ranked::Seat {
            team: player.team,
            skill: before(player.account).map_or_else(Skill::default, |rating| {
                let away = recorded.ended.saturating_sub(rating.last_played);
                let days = if rating.played == 0 { 0 } else { away / 86_400 };
                rating.skill.aged(days)
            }),
            standing: player.standing,
            joined: player.joined,
            left: player.left,
        })
        .collect();
    let mut changes = Vec::new();
    for (player, rated) in recorded.players.iter().zip(ranked::rate_match(&seats)) {
        let (Some(account), Some((skill, standing))) = (player.account, rated) else {
            continue;
        };
        let old = before(Some(account)).expect("an account has a rating");
        let new = BracketRating {
            mode,
            skill,
            points: ranked::points_after(old.points, old.played, skill, standing),
            played: old.played + 1,
            wins: old.wins + u32::from(standing == Standing::Won),
            losses: old.losses + u32::from(standing == Standing::Lost),
            draws: old.draws + u32::from(standing == Standing::Draw),
            last_played: recorded.ended,
        };
        let signed = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
        transaction
            .execute(
                &format!(
                    "INSERT INTO ratings (season, account, mode, {RATING_COLUMNS})
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                     ON CONFLICT (season, account, mode) DO UPDATE SET
                         mu = $4, sigma = $5, points = $6, played = $7, wins = $8,
                         losses = $9, draws = $10, last_played = $11"
                ),
                &[
                    &season,
                    &(account as i64),
                    &mode.id(),
                    &new.skill.mu,
                    &new.skill.sigma,
                    &new.points,
                    &signed(new.played),
                    &signed(new.wins),
                    &signed(new.losses),
                    &signed(new.draws),
                    &(new.last_played as i64),
                ],
            )
            .await?;
        transaction
            .execute(
                "INSERT INTO rating_changes (match_id, account, season, standing,
                     points_before, points_after, played, mu_before, sigma_before,
                     mu_after, sigma_after)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
                &[
                    &(recorded.match_id as i64),
                    &(account as i64),
                    &season,
                    &standing.id(),
                    &old.points,
                    &new.points,
                    &signed(new.played),
                    &old.skill.mu,
                    &old.skill.sigma,
                    &new.skill.mu,
                    &new.skill.sigma,
                ],
            )
            .await?;
        changes.push(RatingChange {
            account,
            standing,
            before: old,
            after: new,
        });
    }
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::store::test_database;
    use crate::results::Player;

    fn player(seat: u8, account: Option<u64>, name: &str, standing: Standing) -> Player {
        Player {
            seat,
            team: seat % 2,
            account,
            handle: Handle::new(name, u16::from(seat) + 1),
            standing,
            left: false,
            joined: true,
            score: FighterScore {
                damage_done: 100 * u32::from(seat),
                killing_blows: u16::from(seat),
                ..FighterScore::default()
            },
        }
    }

    fn duel(match_id: u64, ended: u64, me: u64, other: Option<u64>) -> Recorded {
        Recorded {
            match_id,
            kind: Kind::Queue,
            mode: Mode::Duel,
            ranked: false,
            outcome: Outcome::Won { team: 0 },
            ticks: 1_800,
            ended,
            players: vec![
                player(0, Some(me), "Ashen", Standing::Won),
                player(1, other, "Birch", Standing::Lost),
            ],
        }
    }

    #[tokio::test]
    async fn a_match_is_kept_once_and_read_back_in_each_players_history() {
        let Some(database) = test_database().await else {
            return;
        };
        let store = MatchStore::connect(&database).await.unwrap();
        // Migrations run once, however many doors connect.
        MatchStore::connect(&database).await.unwrap();
        let first = duel(11, 1_000, 7, Some(8));
        assert!(store.record(&first).await.unwrap().new);
        assert!(
            !store.record(&first).await.unwrap().new,
            "a repeated report"
        );
        store.record(&duel(12, 2_000, 7, None)).await.unwrap();
        store.record(&duel(13, 3_000, 9, None)).await.unwrap();

        let mine = store.history(7, 50).await.unwrap();
        assert_eq!(
            mine.iter().map(|m| m.match_id).collect::<Vec<_>>(),
            [12, 11],
            "newest first, only my matches"
        );
        let first_back = &mine[1];
        assert_eq!(first_back.outcome, Outcome::Won { team: 0 });
        assert_eq!(
            (first_back.kind, first_back.mode),
            (Kind::Queue, Mode::Duel)
        );
        assert_eq!((first_back.ticks, first_back.ended), (1_800, 1_000));
        let [me, them] = &first_back.players[..] else {
            panic!("both seats");
        };
        assert!(me.me && !them.me);
        assert_eq!(me.standing, Standing::Won);
        assert_eq!(them.handle, Handle::new("Birch", 2));
        assert_eq!((them.score.damage_done, them.score.killing_blows), (100, 1));

        let theirs = store.history(8, 50).await.unwrap();
        assert_eq!(theirs.len(), 1);
        assert!(theirs[0].players[1].me);
        assert_eq!(store.history(7, 1).await.unwrap().len(), 1, "the limit");
        assert!(store.history(42, 50).await.unwrap().is_empty());

        // A deleted account vanishes from its seats, not from the matches.
        assert_eq!(store.forget(8).await.unwrap(), 1);
        assert!(store.history(8, 50).await.unwrap().is_empty());
        let first_again = &store.history(7, 50).await.unwrap()[1];
        assert_eq!(first_again.players[1].handle, None);
        assert_eq!(first_again.players[1].score.damage_done, 100);
    }

    #[tokio::test]
    async fn a_ranked_match_rates_its_accounts_once() {
        let Some(database) = test_database().await else {
            return;
        };
        let store = MatchStore::connect(&database).await.unwrap();
        let season = store.season().await.unwrap();
        assert!(season.preseason);
        assert_eq!(season.name, "Preseason");
        let (_, fresh) = store.ratings(7).await.unwrap();
        assert_eq!(fresh, Mode::ALL.map(BracketRating::new));

        let mut first = duel(21, 1_000, 7, Some(8));
        first.ranked = true;
        let kept = store.record(&first).await.unwrap();
        assert!(kept.new);
        let [winner, loser] = &kept.changes[..] else {
            panic!("both rated: {:?}", kept.changes);
        };
        assert_eq!((winner.account, winner.standing), (7, Standing::Won));
        assert_eq!((loser.account, loser.standing), (8, Standing::Lost));
        assert!(winner.after.skill.mu > winner.before.skill.mu);
        assert_eq!((winner.after.played, winner.after.wins), (1, 1));
        assert_eq!((loser.after.played, loser.after.losses), (1, 1));
        assert_eq!(winner.after.points, 0, "still placing");
        // A repeated report rates nobody again.
        assert_eq!(store.record(&first).await.unwrap(), Kept::default());

        // Placements finish after five; the leaver of a won match loses.
        for n in 0..4 {
            let mut next = duel(22 + n, 2_000 + n, 7, Some(8));
            next.ranked = true;
            if n == 3 {
                next.players[0].left = true;
            }
            store.record(&next).await.unwrap();
        }
        let (_, ratings) = store.ratings(7).await.unwrap();
        let duel_rating = ratings[Mode::Duel.index()];
        assert_eq!(
            (duel_rating.played, duel_rating.wins, duel_rating.losses),
            (5, 4, 1)
        );
        assert!(duel_rating.points > 0, "placed");
        assert_eq!(duel_rating.last_played, 2_003);
        assert_eq!(
            ratings[Mode::Team2v2.index()],
            BracketRating::new(Mode::Team2v2)
        );

        let history = store.history(7, 50).await.unwrap();
        assert!(history.iter().all(|game| game.ranked));
        let newest = history[0].rating.unwrap();
        assert_eq!((newest.before, newest.played), (0, 5));
        assert_eq!(newest.after, duel_rating.points);
        assert_eq!(
            store.history(7, 50).await.unwrap()[4].rating.unwrap().after,
            0
        );

        // Deleting the account deletes its ratings.
        store.forget(7).await.unwrap();
        assert_eq!(
            store.ratings(7).await.unwrap().1[0],
            BracketRating::new(Mode::Duel)
        );
        assert_eq!(store.ratings(8).await.unwrap().1[0].played, 5);
    }
}
