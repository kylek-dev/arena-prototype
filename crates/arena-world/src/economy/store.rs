//! The economy database (ADR 0090): a PostgreSQL database of its own
//! (`ARENA_ECONOMY_DATABASE_URL`), beside the accounts' and the matches'.
//!
//! Each account has one `progress` row: experience, its wallets and its
//! luck. Every grant goes into an append-only `ledger` under a unique id
//! (`match:<match id>:<account>` for a match's reward), in the same
//! transaction that changes the progress, so a repeated report never pays
//! twice. Items an account owns are in `owned`, the weapon glow worn
//! on each of its weapons in `worn_glows` (ADR 0150), and the title it has
//! equipped in `worn_title` (ADR 0151).

use deadpool_postgres::Pool;
use serde::Serialize;

use super::{
    Catalogue, Drop, Facts, ItemKind, Price, Progress, Rarity, Reward, Source, Unavailable, reward,
    weapon_slot,
};
use crate::identity::store::{Database, StoreResult, open};

const MIGRATION_LOCK: i64 = 0x6172_656e_615f_6563; // "arena_ec"

/// Schema changes, applied in order once each. Never edit a released one:
/// add the next.
const MIGRATIONS: &[(i32, &str)] = &[
    (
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
    ),
    (
        2,
        "
    -- The weapon glow an account wears on each of its weapons (ADR 0150):
    -- `<class id>.main` or `<class id>.off`. Only an owned glow.
    CREATE TABLE worn_glows (
        account BIGINT NOT NULL,
        weapon TEXT NOT NULL,
        glow TEXT NOT NULL,
        PRIMARY KEY (account, weapon)
    );
    ",
    ),
    (
        3,
        "
    -- The title an account has equipped (ADR 0151): one it owns, or none
    -- (no row).
    CREATE TABLE worn_title (
        account BIGINT PRIMARY KEY,
        title TEXT NOT NULL
    );
    ",
    ),
];

/// What came of asking for an item other than as a drop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acquired {
    /// Owned now; the wallets after paying for it.
    Got(Progress),
    /// This ledger id was already used: nothing done again.
    AlreadyDone,
    /// The account owns it already: nothing paid.
    AlreadyOwned,
    /// The wallets cannot pay for it.
    TooPoor,
    /// Not to be had from that source.
    Unavailable(Unavailable),
}

/// What came of wearing a glow on a weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Worn {
    Done,
    /// Not a weapon (`<class id>.main` or `.off`).
    NoSuchWeapon,
    /// Not a weapon glow of the catalogue.
    NotAGlow,
    /// A glow the account does not own.
    NotOwned,
}

/// What came of equipping a title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleWorn {
    Done,
    /// Not a title of the catalogue.
    NotATitle,
    /// A title the account does not own.
    NotOwned,
}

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

    /// Gives `account` `item` from `source` under ledger id `id`, paying
    /// its price from the wallets in the same transaction (ADR 0150). The
    /// ledger records the spend as negative amounts. A repeated id does
    /// nothing again, and an item already owned is not paid for twice.
    pub async fn acquire(
        &self,
        id: &str,
        account: u64,
        item: &str,
        source: Source,
        at: u64,
        catalogue: &Catalogue,
    ) -> StoreResult<Acquired> {
        let price: Price = match super::price(catalogue, item, source) {
            Ok(price) => price,
            Err(why) => return Ok(Acquired::Unavailable(why)),
        };
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;
        let key = account as i64;
        transaction
            .execute(
                "INSERT INTO progress (account) VALUES ($1) ON CONFLICT (account) DO NOTHING",
                &[&key],
            )
            .await?;
        let row = transaction
            .query_one(
                &format!("SELECT {PROGRESS_COLUMNS} FROM progress WHERE account = $1 FOR UPDATE"),
                &[&key],
            )
            .await?;
        if transaction
            .query_opt("SELECT 1 FROM ledger WHERE id = $1", &[&id])
            .await?
            .is_some()
        {
            return Ok(Acquired::AlreadyDone);
        }
        if transaction
            .query_opt(
                "SELECT 1 FROM owned WHERE account = $1 AND item = $2",
                &[&key, &item],
            )
            .await?
            .is_some()
        {
            return Ok(Acquired::AlreadyOwned);
        }
        let mut progress = progress_of(&row);
        if !price.affordable(&progress) {
            return Ok(Acquired::TooPoor);
        }
        progress.marks -= price.marks;
        progress.glory -= price.glory;
        progress.materials -= price.materials;
        let rarity = catalogue.item(item).map(|item| item.rarity.id());
        let spent = |amount: u64| -(amount as i64);
        transaction
            .execute(
                "INSERT INTO ledger (id, account, at, reason, experience, marks, glory,
                     materials, item, rarity)
                 VALUES ($1, $2, $3, $4, 0, $5, $6, $7, $8, $9)",
                &[
                    &id,
                    &key,
                    &(at as i64),
                    &source.reason(),
                    &spent(price.marks),
                    &spent(price.glory),
                    &spent(price.materials),
                    &item,
                    &rarity,
                ],
            )
            .await?;
        transaction
            .execute(
                "UPDATE progress SET marks = $2, glory = $3, materials = $4 WHERE account = $1",
                &[
                    &key,
                    &(progress.marks as i64),
                    &(progress.glory as i64),
                    &(progress.materials as i64),
                ],
            )
            .await?;
        transaction
            .execute(
                "INSERT INTO owned (account, item, acquired, source) VALUES ($1, $2, $3, $4)",
                &[&key, &item, &(at as i64), &id],
            )
            .await?;
        transaction.commit().await?;
        Ok(Acquired::Got(progress))
    }

    /// Wears `glow` on `account`'s `weapon` (`<class id>.main` or `.off`),
    /// or takes it off (`None`). Only a weapon glow the account owns.
    pub async fn wear_glow(
        &self,
        account: u64,
        weapon: &str,
        glow: Option<&str>,
        catalogue: &Catalogue,
    ) -> StoreResult<Worn> {
        if weapon_slot(weapon).is_none() {
            return Ok(Worn::NoSuchWeapon);
        }
        let client = self.pool.get().await?;
        let key = account as i64;
        let Some(glow) = glow else {
            client
                .execute(
                    "DELETE FROM worn_glows WHERE account = $1 AND weapon = $2",
                    &[&key, &weapon],
                )
                .await?;
            return Ok(Worn::Done);
        };
        if catalogue
            .item(glow)
            .is_none_or(|item| item.kind != ItemKind::WeaponGlow)
        {
            return Ok(Worn::NotAGlow);
        }
        // Only while it is owned: the insert finds no row otherwise.
        let worn = client
            .execute(
                "INSERT INTO worn_glows (account, weapon, glow)
                 SELECT $1, $2, $3 WHERE EXISTS
                     (SELECT 1 FROM owned WHERE account = $1 AND item = $3)
                 ON CONFLICT (account, weapon) DO UPDATE SET glow = EXCLUDED.glow",
                &[&key, &weapon, &glow],
            )
            .await?;
        Ok(if worn == 1 {
            Worn::Done
        } else {
            Worn::NotOwned
        })
    }

    /// The glows `account` wears, by weapon, in weapon order.
    pub async fn worn_glows(&self, account: u64) -> StoreResult<Vec<(String, String)>> {
        let client = self.pool.get().await?;
        Ok(client
            .query(
                "SELECT weapon, glow FROM worn_glows WHERE account = $1 ORDER BY weapon",
                &[&(account as i64)],
            )
            .await?
            .iter()
            .map(|row| (row.get(0), row.get(1)))
            .collect())
    }

    /// Equips `title` on `account`, or none (`None`; ADR 0151). Only a
    /// title of the catalogue the account owns.
    pub async fn wear_title(
        &self,
        account: u64,
        title: Option<&str>,
        catalogue: &Catalogue,
    ) -> StoreResult<TitleWorn> {
        let client = self.pool.get().await?;
        let key = account as i64;
        let Some(title) = title else {
            client
                .execute("DELETE FROM worn_title WHERE account = $1", &[&key])
                .await?;
            return Ok(TitleWorn::Done);
        };
        if catalogue
            .item(title)
            .is_none_or(|item| item.kind != ItemKind::Title)
        {
            return Ok(TitleWorn::NotATitle);
        }
        // Only while it is owned: the insert finds no row otherwise.
        let worn = client
            .execute(
                "INSERT INTO worn_title (account, title)
                 SELECT $1, $2 WHERE EXISTS
                     (SELECT 1 FROM owned WHERE account = $1 AND item = $2)
                 ON CONFLICT (account) DO UPDATE SET title = EXCLUDED.title",
                &[&key, &title],
            )
            .await?;
        Ok(if worn == 1 {
            TitleWorn::Done
        } else {
            TitleWorn::NotOwned
        })
    }

    /// The title `account` has equipped, if any.
    pub async fn worn_title(&self, account: u64) -> StoreResult<Option<String>> {
        let client = self.pool.get().await?;
        Ok(client
            .query_opt(
                "SELECT title FROM worn_title WHERE account = $1",
                &[&(account as i64)],
            )
            .await?
            .map(|row| row.get(0)))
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
        for table in ["worn_title", "worn_glows", "owned", "ledger", "progress"] {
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

    /// Sets `account`'s Materials, as salvaged drops would have.
    async fn rich(store: &EconomyStore, account: u64, materials: u64) {
        let mut client = store.pool.get().await.unwrap();
        let transaction = client.transaction().await.unwrap();
        transaction
            .execute(
                "INSERT INTO progress (account, materials) VALUES ($1, $2)
                 ON CONFLICT (account) DO UPDATE SET materials = $2",
                &[&(account as i64), &(materials as i64)],
            )
            .await
            .unwrap();
        transaction.commit().await.unwrap();
    }

    #[tokio::test]
    async fn the_forge_makes_a_glow_once_for_its_materials_and_it_is_worn_only_if_owned() {
        let Some(database) = test_database().await else {
            return;
        };
        let store = EconomyStore::connect(&database).await.unwrap();
        let catalogue = Catalogue::shipped();
        let glow = catalogue
            .items
            .iter()
            .find(|item| item.kind == ItemKind::WeaponGlow && item.forge.is_some())
            .expect("a glow the forge makes");
        let cost = glow.forge.unwrap();
        // Not owned: not worn.
        assert_eq!(
            store
                .wear_glow(21, "nightblade.main", Some(&glow.id), catalogue)
                .await
                .unwrap(),
            Worn::NotOwned
        );
        // Too poor: nothing changes.
        rich(&store, 21, cost - 1).await;
        let forge = |id: &'static str| {
            let store = store.clone();
            let item = glow.id.clone();
            async move {
                store
                    .acquire(id, 21, &item, Source::Forge, NOON, catalogue)
                    .await
                    .unwrap()
            }
        };
        assert_eq!(forge("forge:1").await, Acquired::TooPoor);
        assert!(store.inventory(21).await.unwrap().1.is_empty());
        // Rich enough: made once, paid once, however often asked.
        rich(&store, 21, cost + 7).await;
        let Acquired::Got(after) = forge("forge:2").await else {
            panic!("not made");
        };
        assert_eq!(after.materials, 7);
        assert_eq!(forge("forge:2").await, Acquired::AlreadyDone);
        assert_eq!(forge("forge:3").await, Acquired::AlreadyOwned);
        let (progress, owned) = store.inventory(21).await.unwrap();
        assert_eq!(progress.materials, 7);
        assert_eq!(owned.len(), 1);
        assert_eq!(owned[0].item, glow.id);
        // The shop never sells a legendary, the forge only what it makes.
        let legendary = catalogue
            .items
            .iter()
            .find(|item| item.kind == ItemKind::WeaponGlow && item.rarity == Rarity::Legendary)
            .unwrap();
        assert_eq!(
            store
                .acquire("shop:1", 21, &legendary.id, Source::Shop, NOON, catalogue)
                .await
                .unwrap(),
            Acquired::Unavailable(Unavailable::NotSold)
        );
        assert_eq!(
            store
                .acquire("forge:4", 21, "dye-moss", Source::Forge, NOON, catalogue)
                .await
                .unwrap(),
            Acquired::Unavailable(Unavailable::NotMade)
        );
        // Owned: worn on one weapon, changed, taken off; a dye is no glow
        // and a weapon must be a class's hand.
        assert_eq!(
            store
                .wear_glow(21, "nightblade.main", Some(&glow.id), catalogue)
                .await
                .unwrap(),
            Worn::Done
        );
        assert_eq!(
            store
                .wear_glow(21, "nightblade.off", Some(&glow.id), catalogue)
                .await
                .unwrap(),
            Worn::Done
        );
        assert_eq!(
            store.worn_glows(21).await.unwrap(),
            vec![
                ("nightblade.main".to_owned(), glow.id.clone()),
                ("nightblade.off".to_owned(), glow.id.clone())
            ]
        );
        assert_eq!(
            store
                .wear_glow(21, "nightblade.off", None, catalogue)
                .await
                .unwrap(),
            Worn::Done
        );
        assert_eq!(
            store
                .wear_glow(21, "nightblade.main", Some("dye-moss"), catalogue)
                .await
                .unwrap(),
            Worn::NotAGlow
        );
        for weapon in ["nightblade", "nightblade.both", "nobody.main", ""] {
            assert_eq!(
                store
                    .wear_glow(21, weapon, Some(&glow.id), catalogue)
                    .await
                    .unwrap(),
                Worn::NoSuchWeapon,
                "{weapon}"
            );
        }
        assert_eq!(store.worn_glows(21).await.unwrap().len(), 1);
        // Deleting the account forgets what it wore.
        store.forget(21).await.unwrap();
        assert!(store.worn_glows(21).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_title_is_equipped_only_while_owned_and_one_at_a_time() {
        let Some(database) = test_database().await else {
            return;
        };
        let store = EconomyStore::connect(&database).await.unwrap();
        let catalogue = Catalogue::shipped();
        let titles: Vec<&str> = catalogue
            .items
            .iter()
            .filter(|item| item.kind == ItemKind::Title)
            .map(|item| item.id.as_str())
            .collect();
        let (first, second) = (titles[0], titles[1]);
        // None equipped at first; one not owned cannot be.
        assert_eq!(store.worn_title(31).await.unwrap(), None);
        assert_eq!(
            store.wear_title(31, Some(first), catalogue).await.unwrap(),
            TitleWorn::NotOwned
        );
        for (n, title) in [first, second].into_iter().enumerate() {
            store
                .acquire(
                    &format!("grant:{n}"),
                    31,
                    title,
                    Source::Grant,
                    NOON,
                    catalogue,
                )
                .await
                .unwrap();
        }
        // Owned: equipped, swapped for another, taken off.
        assert_eq!(
            store.wear_title(31, Some(first), catalogue).await.unwrap(),
            TitleWorn::Done
        );
        assert_eq!(store.worn_title(31).await.unwrap().as_deref(), Some(first));
        assert_eq!(
            store.wear_title(31, Some(second), catalogue).await.unwrap(),
            TitleWorn::Done
        );
        assert_eq!(store.worn_title(31).await.unwrap().as_deref(), Some(second));
        // Not a title (a glow, a dye, nothing at all): refused, unchanged.
        for other in ["dye-moss", "glow-not-a-title", ""] {
            assert_eq!(
                store.wear_title(31, Some(other), catalogue).await.unwrap(),
                TitleWorn::NotATitle,
                "{other}"
            );
        }
        assert_eq!(store.worn_title(31).await.unwrap().as_deref(), Some(second));
        // Another account's title is not this one's.
        assert_eq!(
            store.wear_title(32, Some(second), catalogue).await.unwrap(),
            TitleWorn::NotOwned
        );
        assert_eq!(store.worn_title(32).await.unwrap(), None);
        assert_eq!(
            store.wear_title(31, None, catalogue).await.unwrap(),
            TitleWorn::Done
        );
        assert_eq!(store.worn_title(31).await.unwrap(), None);
        // Deleting the account forgets it.
        store.wear_title(31, Some(first), catalogue).await.unwrap();
        store.forget(31).await.unwrap();
        assert_eq!(store.worn_title(31).await.unwrap(), None);
    }

    #[tokio::test]
    async fn drops_are_owned_once_and_duplicates_become_materials() {
        let Some(database) = test_database().await else {
            return;
        };
        let store = EconomyStore::connect(&database).await.unwrap();
        let catalogue = Catalogue {
            items: vec![super::super::Item {
                id: "glow-only".into(),
                kind: super::super::ItemKind::WeaponGlow,
                rarity: Rarity::Common,
                name: "Only Glow".into(),
                spell: None,
                forge: None,
                shop: false,
                icon: None,
                position: None,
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
        assert_eq!(owned[0].item, "glow-only");
        assert_eq!(progress.materials, 5 * (drops.len() as u64 - 1));
    }
}
