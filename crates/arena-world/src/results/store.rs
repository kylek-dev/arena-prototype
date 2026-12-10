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

const MIGRATION_LOCK: i64 = 0x6172_656e_615f_6d61; // "arena_ma"

/// Schema changes, applied in order once each. Never edit a released one:
/// add the next.
const MIGRATIONS: &[(i32, &str)] = &[(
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
)];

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

/// One match of an account's history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryMatch {
    pub match_id: u64,
    pub kind: Kind,
    pub mode: Mode,
    pub outcome: Outcome,
    pub ticks: u64,
    pub ended: u64,
    pub players: Vec<HistoryPlayer>,
}

impl MatchStore {
    pub async fn connect(database: &Database) -> StoreResult<Self> {
        let pool = open(database, "arena-door-matches", MIGRATION_LOCK, MIGRATIONS).await?;
        Ok(Self { pool })
    }

    /// Keeps `recorded`; `false` when it was already kept (a result is
    /// reported for as long as the world server remembers the match, so
    /// the door may hear it more than once).
    pub async fn record(&self, recorded: &Recorded) -> StoreResult<bool> {
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;
        let inserted = transaction
            .execute(
                "INSERT INTO matches (id, kind, mode, outcome, ticks, ended)
                 VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (id) DO NOTHING",
                &[
                    &(recorded.match_id as i64),
                    &recorded.kind.id(),
                    &recorded.mode.id(),
                    &recorded.outcome.id(),
                    &(recorded.ticks as i64),
                    &(recorded.ended as i64),
                ],
            )
            .await?;
        if inserted == 0 {
            return Ok(false);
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
        transaction.commit().await?;
        Ok(true)
    }

    /// Forgets a deleted account: its seats keep their scores, for the other
    /// players' histories, but no longer name the account or its handle.
    pub async fn forget(&self, account: u64) -> StoreResult<u64> {
        let client = self.pool.get().await?;
        Ok(client
            .execute(
                "UPDATE match_players
                 SET account = NULL, handle_name = NULL, handle_number = NULL
                 WHERE account = $1",
                &[&(account as i64)],
            )
            .await?)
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
                        p.healing_done, p.healing_received, p.killing_blows
                 FROM (SELECT m.* FROM matches m
                       JOIN match_players mine ON mine.match_id = m.id AND mine.account = $1
                       ORDER BY m.ended DESC, m.id DESC LIMIT $2) m
                 JOIN match_players p ON p.match_id = m.id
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
                history.push(HistoryMatch {
                    match_id,
                    kind,
                    mode,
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
        assert!(store.record(&first).await.unwrap());
        assert!(!store.record(&first).await.unwrap(), "a repeated report");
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
}
