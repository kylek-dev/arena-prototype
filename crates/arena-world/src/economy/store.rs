//! The economy database (ADR 0090): a PostgreSQL database of its own
//! (`ARENA_ECONOMY_DATABASE_URL`), beside the accounts' and the matches'.
//!
//! Each account has one `progress` row: experience, its wallets and its
//! luck. Every grant goes into an append-only `ledger` under a unique id
//! (`match:<match id>:<account>` for a match's reward), in the same
//! transaction that changes the progress, so a repeated report never pays
//! twice. Items an account owns are in `owned`.

use deadpool_postgres::Pool;
use serde::Serialize;

use super::{Catalogue, Drop, Facts, Progress, Rarity, Reward, reward};
use crate::identity::store::{Database, StoreResult, open};

const MIGRATION_LOCK: i64 = 0x6172_656e_615f_6563; // "arena_ec"

/// Schema changes, applied in order once each. Never edit a released one:
/// add the next.
const MIGRATIONS: &[(i32, &str)] = &[(
    1,
    "
    CREATE TABLE progress (
        account BIGINT PRIMARY KEY,
        experience BIGINT NOT NULL DEFAULT 0,
        marks BIGINT NOT NULL DEFAULT 0,
        glory BIGINT NOT NULL DEFAULT 0,
        materials BIGINT NOT NULL DEFAULT 0,
        -- Rewarded matches since the last drop, and since the last epic or
        -- legendary one.
        dry INTEGER NOT NULL DEFAULT 0,
        since_epic INTEGER NOT NULL DEFAULT 0,
        streak INTEGER NOT NULL DEFAULT 0,
        -- Unix day of the last first-win bonus.
        first_win_day BIGINT,
        glory_week BIGINT NOT NULL DEFAULT 0,
        glory_this_week BIGINT NOT NULL DEFAULT 0
    );
    -- Append-only: every grant and spend, once each.
    CREATE TABLE ledger (
        id TEXT PRIMARY KEY,
        account BIGINT NOT NULL,
        -- Unix seconds.
        at BIGINT NOT NULL,
        -- match (later: vendor, season, shop).
        reason TEXT NOT NULL,
        experience BIGINT NOT NULL,
        marks BIGINT NOT NULL,
        glory BIGINT NOT NULL,
        materials BIGINT NOT NULL,
        item TEXT,
        rarity TEXT,
        duplicate BOOLEAN NOT NULL DEFAULT false,
        -- The randomness the drop was rolled with, so it can be replayed.
        seed BIGINT
    );
    CREATE INDEX ledger_by_account ON ledger (account, at);
    CREATE TABLE owned (
        account BIGINT NOT NULL,
        item TEXT NOT NULL,
        acquired BIGINT NOT NULL,
        -- The ledger entry it came from.
        source TEXT NOT NULL,
        PRIMARY KEY (account, item)
    );
    ",
)];

/// An item an account owns.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Owned {
    pub item: String,
    /// Unix seconds.
    pub acquired: u64,
}

#[derive(Clone)]
pub struct EconomyStore {
    pool: Pool,
}

fn count(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

fn progress_of(row: &tokio_postgres::Row) -> Progress {
    Progress {
        experience: count(row.get(0)),
        marks: count(row.get(1)),
        glory: count(row.get(2)),
        materials: count(row.get(3)),
        dry: u32::try_from(row.get::<_, i32>(4)).unwrap_or(0),
        since_epic: u32::try_from(row.get::<_, i32>(5)).unwrap_or(0),
        streak: u32::try_from(row.get::<_, i32>(6)).unwrap_or(0),
        first_win_day: row.get::<_, Option<i64>>(7).map(count),
        glory_week: count(row.get(8)),
        glory_this_week: count(row.get(9)),
    }
}

const PROGRESS_COLUMNS: &str = "experience, marks, glory, materials, dry, since_epic, streak,
     first_win_day, glory_week, glory_this_week";

impl EconomyStore {
    pub async fn connect(database: &Database) -> StoreResult<Self> {
        let pool = open(database, "arena-door-economy", MIGRATION_LOCK, MIGRATIONS).await?;
        Ok(Self { pool })
    }

    /// Pays `account` for a rewarded match under ledger id `id`: the
    /// reward and the progress after it, or `None` when `id` was already
    /// paid. `seed` rolls the drop.
    pub async fn grant(
        &self,
        id: &str,
        account: u64,
        facts: Facts,
        seed: u64,
        catalogue: &Catalogue,
    ) -> StoreResult<Option<(Reward, Progress, Progress)>> {
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;
        let key = account as i64;
        transaction
            .execute(
                "INSERT INTO progress (account) VALUES ($1) ON CONFLICT (account) DO NOTHING",
                &[&key],
            )
            .await?;
        // Locks the account's row: two matches ending together pay in turn.
        let row = transaction
            .query_one(
                &format!("SELECT {PROGRESS_COLUMNS} FROM progress WHERE account = $1 FOR UPDATE"),
                &[&key],
            )
            .await?;
        let paid = transaction
            .query_opt("SELECT 1 FROM ledger WHERE id = $1", &[&id])
            .await?;
        if paid.is_some() {
            return Ok(None);
        }
        let before = progress_of(&row);
        let owned: Vec<String> = transaction
            .query("SELECT item FROM owned WHERE account = $1", &[&key])
            .await?
            .iter()
            .map(|row| row.get(0))
            .collect();
        let (paid, after) = reward(
            facts,
            &before,
            &|item| owned.iter().any(|owned| owned == item),
            seed,
            catalogue,
        );
        transaction
            .execute(
                "INSERT INTO ledger (id, account, at, reason, experience, marks, glory,
                     materials, item, rarity, duplicate, seed)
                 VALUES ($1, $2, $3, 'match', $4, $5, $6, $7, $8, $9, $10, $11)",
                &[
                    &id,
                    &key,
                    &(facts.at as i64),
                    &(paid.experience as i64),
                    &(paid.marks as i64),
                    &(paid.glory as i64),
                    &(paid.materials as i64),
                    &paid.drop.as_ref().map(|drop| drop.item.as_str()),
                    &paid.drop.as_ref().map(|drop| drop.rarity.id()),
                    &paid.drop.as_ref().is_some_and(|drop| drop.duplicate),
                    &(seed as i64),
                ],
            )
            .await?;
        transaction
            .execute(
                "UPDATE progress SET experience = $2, marks = $3, glory = $4, materials = $5,
                     dry = $6, since_epic = $7, streak = $8, first_win_day = $9,
                     glory_week = $10, glory_this_week = $11
                 WHERE account = $1",
                &[
                    &key,
                    &(after.experience as i64),
                    &(after.marks as i64),
                    &(after.glory as i64),
                    &(after.materials as i64),
                    &i32::try_from(after.dry).unwrap_or(i32::MAX),
                    &i32::try_from(after.since_epic).unwrap_or(i32::MAX),
                    &i32::try_from(after.streak).unwrap_or(i32::MAX),
                    &after.first_win_day.map(|day| day as i64),
                    &(after.glory_week as i64),
                    &(after.glory_this_week as i64),
                ],
            )
            .await?;
        if let Some(Drop {
            item,
            duplicate: false,
            ..
        }) = &paid.drop
        {
            transaction
                .execute(
                    "INSERT INTO owned (account, item, acquired, source) VALUES ($1, $2, $3, $4)
                     ON CONFLICT (account, item) DO NOTHING",
                    &[&key, item, &(facts.at as i64), &id],
                )
                .await?;
        }
        transaction.commit().await?;
        Ok(Some((paid, before, after)))
    }

    /// `account`'s progress (all zeros before its first rewarded match)
    /// and the items it owns, oldest first.
    pub async fn inventory(&self, account: u64) -> StoreResult<(Progress, Vec<Owned>)> {
        let client = self.pool.get().await?;
        let key = account as i64;
        let progress = client
            .query_opt(
                &format!("SELECT {PROGRESS_COLUMNS} FROM progress WHERE account = $1"),
                &[&key],
            )
            .await?
            .map_or_else(Progress::default, |row| progress_of(&row));
        let owned = client
            .query(
                "SELECT item, acquired FROM owned WHERE account = $1 ORDER BY acquired, item",
                &[&key],
            )
            .await?
            .iter()
            .map(|row| Owned {
                item: row.get(0),
                acquired: count(row.get(1)),
            })
            .collect();
        Ok((progress, owned))
    }

    /// Deletes everything `account` earned and owned (account deletion).
    pub async fn forget(&self, account: u64) -> StoreResult<()> {
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;
        let key = account as i64;
        for table in ["owned", "ledger", "progress"] {
            transaction
                .execute(&format!("DELETE FROM {table} WHERE account = $1"), &[&key])
                .await?;
        }
        transaction.commit().await?;
        Ok(())
    }
}

/// The rarity of a catalogue item, for the page.
pub fn rarity_of(catalogue: &Catalogue, item: &str) -> Option<Rarity> {
    catalogue.item(item).map(|item| item.rarity)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::{MARKS_FIRST_WIN, XP_FIRST_WIN};
    use crate::identity::store::test_database;
    use crate::results::Standing;

    const NOON: u64 = 20_000 * 86_400 + 12 * 3600;

    fn won(at: u64, ranked: bool) -> Facts {
        Facts {
            ranked,
            standing: Standing::Won,
            at,
        }
    }

    #[tokio::test]
    async fn the_ledger_never_pays_twice() {
        let Some(database) = test_database().await else {
            return;
        };
        let store = EconomyStore::connect(&database).await.unwrap();
        // Migrations run once, however many doors connect.
        EconomyStore::connect(&database).await.unwrap();
        let catalogue = Catalogue::shipped();
        let (first, before, after) = store
            .grant("match:1:7", 7, won(NOON, true), 11, catalogue)
            .await
            .unwrap()
            .expect("paid");
        assert_eq!(before, Progress::default());
        assert!(first.first_win);
        assert!(first.experience >= XP_FIRST_WIN && first.marks >= MARKS_FIRST_WIN);
        assert!(first.glory > 0);
        // The same report again, even with other dice: nothing.
        assert!(
            store
                .grant("match:1:7", 7, won(NOON, true), 99, catalogue)
                .await
                .unwrap()
                .is_none()
        );
        let (progress, _) = store.inventory(7).await.unwrap();
        assert_eq!(progress, after);
        // Concurrent repeats pay once.
        let grants = (0..8).map(|seed| {
            let store = store.clone();
            async move {
                store
                    .grant("match:2:7", 7, won(NOON + 60, false), seed, catalogue)
                    .await
                    .unwrap()
            }
        });
        let paid = futures_util::future::join_all(grants)
            .await
            .into_iter()
            .flatten()
            .count();
        assert_eq!(paid, 1);
        let (progress, _) = store.inventory(7).await.unwrap();
        assert_eq!(progress.streak, 2);
        store.forget(7).await.unwrap();
        assert_eq!(
            store.inventory(7).await.unwrap(),
            (Progress::default(), Vec::new())
        );
    }

    #[tokio::test]
    async fn drops_are_owned_once_and_duplicates_become_materials() {
        let Some(database) = test_database().await else {
            return;
        };
        let store = EconomyStore::connect(&database).await.unwrap();
        let catalogue = Catalogue {
            items: vec![super::super::Item {
                id: "dye-only".into(),
                kind: super::super::ItemKind::Dye,
                rarity: Rarity::Common,
                name: "Only Dye".into(),
                spell: None,
            }],
        };
        // Lose until the dry run guarantees a drop; with one item in the
        // catalogue, the next drop is a duplicate (or no item, for a
        // rarity the catalogue lacks).
        let mut drops = Vec::new();
        for n in 0..40u64 {
            let facts = Facts {
                ranked: false,
                standing: Standing::Lost,
                at: NOON + n,
            };
            let (paid, _, _) = store
                .grant(&format!("match:{n}:9"), 9, facts, n * 7919, &catalogue)
                .await
                .unwrap()
                .unwrap();
            if let Some(drop) = paid.drop {
                drops.push((drop.duplicate, paid.materials));
            }
        }
        assert!(drops.len() >= 2, "{drops:?}");
        assert_eq!(drops[0], (false, 0));
        assert!(
            drops[1..]
                .iter()
                .all(|&(duplicate, materials)| duplicate && materials == 5)
        );
        let (progress, owned) = store.inventory(9).await.unwrap();
        assert_eq!(owned.len(), 1);
        assert_eq!(owned[0].item, "dye-only");
        assert_eq!(progress.materials, 5 * (drops.len() as u64 - 1));
    }
}
