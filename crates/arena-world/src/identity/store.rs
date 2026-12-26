//! The account store (ADR 0055): a PostgreSQL database of its own (never
//! shared with other data) holding the minimum about each account. The
//! schema is created and upgraded by numbered migrations on start.

use std::collections::HashSet;
use std::time::Duration;

use arena_protocol::{DisplayName, Handle, MAX_HANDLE_NUMBER};
use deadpool_postgres::{Manager, ManagerConfig, Pool, RecyclingMethod};
use tokio_postgres::{NoTls, Row};

/// An account as sessions see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Account {
    /// Our random id, never 0.
    pub id: u64,
    /// Raised to end every session at once (log out everywhere, bans).
    pub generation: u32,
    /// The chosen `Name#1234`, once picked.
    pub handle: Option<Handle>,
    /// When the handle last changed (Unix seconds).
    pub renamed: Option<u64>,
    /// The display name the player chose (ADR 0151); `None` shows the
    /// handle's name ([`Account::display_name`]).
    pub chosen_name: Option<DisplayName>,
    /// When the display name last changed (Unix seconds).
    pub display_renamed: Option<u64>,
}

impl Account {
    /// The name the game world shows for this account (ADR 0151): the one
    /// it chose, else its handle's name; `None` before it has a handle.
    pub fn display_name(&self) -> Option<DisplayName> {
        self.chosen_name
            .or_else(|| self.handle.map(DisplayName::from))
    }
}

/// The shortest time between display name changes (ADR 0151; the first
/// change is free, and a change of letter case only is not a change).
pub const DISPLAY_RENAME_EVERY: u64 = 24 * 60 * 60;

/// Why a display name could not be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayNameError {
    /// The account does not exist (any more).
    NoAccount,
    /// Changed too recently; allowed again at this Unix second.
    TooSoon(u64),
}

/// The shortest time between handle changes (the first pick is free).
pub const RENAME_EVERY: u64 = 7 * 24 * 60 * 60;

/// Why a handle could not be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleError {
    /// The account does not exist (any more).
    NoAccount,
    /// Renamed too recently; allowed again at this Unix second.
    TooSoon(u64),
    /// Every number of this name is taken.
    Full,
}

/// A database failure. Its text never holds account data, only what went
/// wrong (connection, query or constraint).
#[derive(Debug)]
pub struct StoreError(String);

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StoreError {}

impl From<tokio_postgres::Error> for StoreError {
    fn from(error: tokio_postgres::Error) -> Self {
        Self(format!("database: {error}"))
    }
}

impl From<deadpool_postgres::PoolError> for StoreError {
    fn from(error: deadpool_postgres::PoolError) -> Self {
        Self(format!("database pool: {error}"))
    }
}

pub type StoreResult<T> = Result<T, StoreError>;

/// Where the accounts live: a `postgres://` URL (from
/// `ARENA_DATABASE_URL`) and, for tests, a schema to use inside it.
#[derive(Clone, PartialEq, Eq)]
pub struct Database {
    pub url: String,
    pub schema: Option<String>,
}

impl std::fmt::Debug for Database {
    // The URL holds the password.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Database")
            .field("url", &"..")
            .field("schema", &self.schema)
            .finish()
    }
}

/// Schema changes, applied in order once each. Never edit a released one:
/// add the next.
const MIGRATIONS: &[(i32, &str)] = &[
    (
        1,
        "
    CREATE TABLE accounts (
        id BIGINT PRIMARY KEY,
        -- The WorkOS user id (\"user_...\"); WorkOS holds the email.
        workos_user TEXT NOT NULL UNIQUE,
        generation INTEGER NOT NULL DEFAULT 0,
        created BIGINT NOT NULL,
        last_login BIGINT NOT NULL,
        handle_name TEXT,
        handle_key TEXT,
        handle_number INTEGER,
        renamed BIGINT
    );
    -- Handles are unique case-insensitively, per number.
    CREATE UNIQUE INDEX handles ON accounts (handle_key, handle_number);
    CREATE TABLE friends (
        low BIGINT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        high BIGINT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        requester BIGINT NOT NULL,
        accepted BOOLEAN NOT NULL DEFAULT FALSE,
        created BIGINT NOT NULL,
        PRIMARY KEY (low, high)
    );
    CREATE INDEX friends_high ON friends (high);
    CREATE TABLE blocks (
        blocker BIGINT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        blocked BIGINT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
        PRIMARY KEY (blocker, blocked)
    );
    CREATE INDEX blocks_blocked ON blocks (blocked);
    ",
    ),
    (
        2,
        "
    -- The display name the player chose (ADR 0151): not unique, shown in
    -- the game world in place of the handle. NULL shows the handle's name.
    ALTER TABLE accounts ADD COLUMN display_name TEXT;
    ALTER TABLE accounts ADD COLUMN display_renamed BIGINT;
    ",
    ),
    (
        3,
        "
    -- The page's settings profiles (ADR 0205): JSON text the page wrote
    -- and alone reads. `revision` counts the saves.
    CREATE TABLE preferences (
        account BIGINT PRIMARY KEY REFERENCES accounts (id) ON DELETE CASCADE,
        revision BIGINT NOT NULL,
        data TEXT NOT NULL,
        saved BIGINT NOT NULL
    );
    ",
    ),
];

/// Taken by migrations so two doors starting at once take turns.
const MIGRATION_LOCK: i64 = 0x6172_656e_615f_6964; // "arena_id"

const ACCOUNT_COLUMNS: &str =
    "id, generation, handle_name, handle_number, renamed, display_name, display_renamed";

fn account_of(row: &Row) -> Account {
    let name: Option<String> = row.get(2);
    let number: Option<i32> = row.get(3);
    Account {
        id: row.get::<_, i64>(0) as u64,
        generation: row.get::<_, i32>(1) as u32,
        handle: name
            .zip(number)
            .and_then(|(name, number)| Handle::new(&name, u16::try_from(number).ok()?)),
        renamed: row.get::<_, Option<i64>>(4).map(|at| at as u64),
        chosen_name: row
            .get::<_, Option<String>>(5)
            .and_then(|name| DisplayName::new(&name)),
        display_renamed: row.get::<_, Option<i64>>(6).map(|at| at as u64),
    }
}

/// WorkOS user ids longer than this are refused (theirs are ~31 bytes).
pub const MAX_SUBJECT: usize = 128;

/// Our ids are `u64`; Postgres stores them as `BIGINT`, bit for bit.
pub(super) fn db(id: u64) -> i64 {
    id as i64
}

/// A pool for `database`, with `migrations` applied in order once each
/// (under the advisory lock `lock`, so two doors starting at once never race).
/// Shared by every store of the door: each kind of data has its own
/// database and its own migrations.
pub(crate) async fn open(
    database: &Database,
    application: &str,
    lock: i64,
    migrations: &[(i32, &str)],
) -> StoreResult<Pool> {
    let mut config: tokio_postgres::Config = database
        .url
        .parse()
        .map_err(|_| StoreError("the database URL is not a postgres:// URL".into()))?;
    if let Some(schema) = &database.schema {
        if schema.is_empty()
            || !schema
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(StoreError("schema names are [a-z0-9_]".into()));
        }
        config.options(format!("-c search_path={schema}"));
    }
    config.application_name(application);
    config.connect_timeout(Duration::from_secs(10));
    let manager = Manager::from_config(
        config,
        NoTls,
        ManagerConfig {
            recycling_method: RecyclingMethod::Fast,
        },
    );
    let pool = Pool::builder(manager)
        .max_size(8)
        .wait_timeout(Some(Duration::from_secs(10)))
        .runtime(deadpool_postgres::Runtime::Tokio1)
        .build()
        .map_err(|error| StoreError(format!("database pool: {error}")))?;
    let mut client = pool.get().await?;
    let transaction = client.transaction().await?;
    transaction
        .execute("SELECT pg_advisory_xact_lock($1)", &[&lock])
        .await?;
    transaction
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied BIGINT NOT NULL
            )",
        )
        .await?;
    let applied: HashSet<i32> = transaction
        .query("SELECT version FROM schema_migrations", &[])
        .await?
        .iter()
        .map(|row| row.get(0))
        .collect();
    for (version, sql) in migrations {
        if applied.contains(version) {
            continue;
        }
        transaction.batch_execute(sql).await?;
        transaction
            .execute(
                "INSERT INTO schema_migrations (version, applied) VALUES ($1, $2)",
                &[version, &(crate::door::unix_now() as i64)],
            )
            .await?;
    }
    transaction.commit().await?;
    drop(client);
    Ok(pool)
}

pub struct Store {
    pool: Pool,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Store(..)")
    }
}

/// An account's stored settings profiles (ADR 0205).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    /// Counts the saves, from 1.
    pub revision: u64,
    /// The page's JSON text, byte for byte.
    pub data: String,
    /// When it was saved (Unix seconds).
    pub saved: u64,
}

impl Store {
    /// Connects to the database and brings its schema up to date.
    pub async fn connect(database: &Database) -> StoreResult<Self> {
        let pool = open(database, "arena-door", MIGRATION_LOCK, MIGRATIONS).await?;
        Ok(Self { pool })
    }

    pub(super) async fn client(&self) -> StoreResult<deadpool_postgres::Client> {
        Ok(self.pool.get().await?)
    }

    /// The account for this WorkOS user, created on first login. `random`
    /// supplies new ids (retried on the rare collision).
    pub async fn login(
        &self,
        user: &str,
        now: u64,
        mut random: impl FnMut() -> u64,
    ) -> StoreResult<Account> {
        let client = self.client().await?;
        let now = now as i64;
        let existing = format!(
            "UPDATE accounts SET last_login = $2 WHERE workos_user = $1 RETURNING {ACCOUNT_COLUMNS}"
        );
        if let Some(row) = client.query_opt(&existing, &[&user, &now]).await? {
            return Ok(account_of(&row));
        }
        let insert = format!(
            "INSERT INTO accounts (id, workos_user, created, last_login) VALUES ($1, $2, $3, $3)
             ON CONFLICT DO NOTHING RETURNING {ACCOUNT_COLUMNS}"
        );
        for _ in 0..64 {
            let id = random();
            if id == 0 {
                continue;
            }
            if let Some(row) = client.query_opt(&insert, &[&db(id), &user, &now]).await? {
                return Ok(account_of(&row));
            }
            // Either the id was taken (try another) or another login of
            // this user just created the account (use it).
            if let Some(row) = client.query_opt(&existing, &[&user, &now]).await? {
                return Ok(account_of(&row));
            }
        }
        Err(StoreError("no free account id".into()))
    }

    /// The account with this id, if it still exists.
    pub async fn get(&self, id: u64) -> StoreResult<Option<Account>> {
        let row = self
            .client()
            .await?
            .query_opt(
                &format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE id = $1"),
                &[&db(id)],
            )
            .await?;
        Ok(row.as_ref().map(account_of))
    }

    /// The WorkOS user behind an account (to delete it there too).
    pub async fn workos_user(&self, id: u64) -> StoreResult<Option<String>> {
        let row = self
            .client()
            .await?
            .query_opt("SELECT workos_user FROM accounts WHERE id = $1", &[&db(id)])
            .await?;
        Ok(row.map(|row| row.get(0)))
    }

    /// Sets the account's handle to `name` (already checked against the
    /// naming rules) with a free number: the current one when only the
    /// letter case changes, else a random free one. Renames are limited to
    /// one per [`RENAME_EVERY`]; the first pick is free.
    pub async fn set_handle(
        &self,
        id: u64,
        name: &str,
        now: u64,
        mut random: impl FnMut() -> u64,
    ) -> StoreResult<Result<Handle, HandleError>> {
        let key = name.to_ascii_lowercase();
        let mut client = self.client().await?;
        let transaction = client.transaction().await?;
        // One writer per name at a time, so two players cannot take the
        // same number; the unique index is the backstop.
        transaction
            .execute("SELECT pg_advisory_xact_lock(hashtext($1))", &[&key])
            .await?;
        let Some(row) = transaction
            .query_opt(
                &format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE id = $1 FOR UPDATE"),
                &[&db(id)],
            )
            .await?
        else {
            return Ok(Err(HandleError::NoAccount));
        };
        let account = account_of(&row);
        let same_name = account
            .handle
            .is_some_and(|handle| handle.name().eq_ignore_ascii_case(name));
        if let (Some(_), Some(renamed), false) = (account.handle, account.renamed, same_name) {
            let allowed = renamed.saturating_add(RENAME_EVERY);
            if now < allowed {
                return Ok(Err(HandleError::TooSoon(allowed)));
            }
        }
        let taken: HashSet<u16> = transaction
            .query(
                "SELECT handle_number FROM accounts WHERE handle_key = $1 AND id <> $2",
                &[&key, &db(id)],
            )
            .await?
            .iter()
            .filter_map(|row| u16::try_from(row.get::<_, i32>(0)).ok())
            .collect();
        let mut number = account
            .handle
            .filter(|_| same_name)
            .map(|handle| handle.number);
        for _ in 0..32 {
            if number.is_some() {
                break;
            }
            let candidate = (random() % u64::from(MAX_HANDLE_NUMBER)) as u16 + 1;
            if !taken.contains(&candidate) {
                number = Some(candidate);
            }
        }
        // A crowded name: take the lowest free number, if any.
        let number = number.or_else(|| (1..=MAX_HANDLE_NUMBER).find(|n| !taken.contains(n)));
        let Some(number) = number else {
            return Ok(Err(HandleError::Full));
        };
        let handle = Handle::new(name, number).expect("names are checked before the store");
        // A case-only change keeps the rename clock where it was.
        let renamed = if same_name {
            account.renamed.unwrap_or(now)
        } else {
            now
        };
        transaction
            .execute(
                "UPDATE accounts SET handle_name = $1, handle_key = $2, handle_number = $3,
                 renamed = $4 WHERE id = $5",
                &[&name, &key, &i32::from(number), &(renamed as i64), &db(id)],
            )
            .await?;
        transaction.commit().await?;
        Ok(Ok(handle))
    }

    /// Sets the account's display name to `name` (already checked against
    /// the naming rules; ADR 0151). Display names need not be unique.
    /// Changes are limited to one per [`DISPLAY_RENAME_EVERY`]; the first
    /// is free, and a change of letter case only keeps the clock. Choosing
    /// the handle's own name clears the choice (the default again).
    pub async fn set_display_name(
        &self,
        id: u64,
        name: &str,
        now: u64,
    ) -> StoreResult<Result<DisplayName, DisplayNameError>> {
        let Some(chosen) = DisplayName::new(name) else {
            return Err(StoreError(
                "display names are checked before the store".into(),
            ));
        };
        let mut client = self.client().await?;
        let transaction = client.transaction().await?;
        let Some(row) = transaction
            .query_opt(
                &format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE id = $1 FOR UPDATE"),
                &[&db(id)],
            )
            .await?
        else {
            return Ok(Err(DisplayNameError::NoAccount));
        };
        let account = account_of(&row);
        let same_name = account
            .display_name()
            .is_some_and(|shown| shown.as_str().eq_ignore_ascii_case(name));
        if let (Some(changed), false) = (account.display_renamed, same_name) {
            let allowed = changed.saturating_add(DISPLAY_RENAME_EVERY);
            if now < allowed {
                return Ok(Err(DisplayNameError::TooSoon(allowed)));
            }
        }
        let changed = if same_name {
            account.display_renamed
        } else {
            Some(now)
        };
        // The handle's name exactly is the default: stored as none, so the
        // display name follows the handle when it changes.
        let stored = (account.handle.map(|handle| handle.name().to_owned())
            != Some(name.to_owned()))
        .then_some(name);
        transaction
            .execute(
                "UPDATE accounts SET display_name = $1, display_renamed = $2 WHERE id = $3",
                &[&stored, &changed.map(|at| at as i64), &db(id)],
            )
            .await?;
        transaction.commit().await?;
        Ok(Ok(chosen))
    }

    /// Removes the account's handle (an admin action for names that break
    /// the rules), and its chosen display name with it; the player picks
    /// again, with no rename wait.
    pub async fn clear_handle(&self, id: u64) -> StoreResult<bool> {
        let changed = self
            .client()
            .await?
            .execute(
                "UPDATE accounts SET handle_name = NULL, handle_key = NULL, handle_number = NULL,
                 renamed = NULL, display_name = NULL, display_renamed = NULL
                 WHERE id = $1 AND handle_name IS NOT NULL",
                &[&db(id)],
            )
            .await?;
        Ok(changed == 1)
    }

    /// Ends every session of the account; `false` when it does not exist.
    pub async fn end_sessions(&self, id: u64) -> StoreResult<bool> {
        let changed = self
            .client()
            .await?
            .execute(
                "UPDATE accounts SET generation = generation + 1 WHERE id = $1",
                &[&db(id)],
            )
            .await?;
        Ok(changed == 1)
    }

    /// The account's settings profiles, once saved.
    pub async fn preferences(&self, id: u64) -> StoreResult<Option<Preferences>> {
        let row = self
            .client()
            .await?
            .query_opt(
                "SELECT revision, data, saved FROM preferences WHERE account = $1",
                &[&db(id)],
            )
            .await?;
        Ok(row.map(|row| Preferences {
            revision: row.get::<_, i64>(0) as u64,
            data: row.get(1),
            saved: row.get::<_, i64>(2) as u64,
        }))
    }

    /// Saves `data` over revision `base` (0: nothing saved yet) and answers
    /// the new revision; `None` when another device saved since, and then
    /// nothing changes.
    pub async fn save_preferences(
        &self,
        id: u64,
        base: u64,
        data: &str,
        now: u64,
    ) -> StoreResult<Option<u64>> {
        let client = self.client().await?;
        let now = now as i64;
        let row = if base == 0 {
            client
                .query_opt(
                    "INSERT INTO preferences (account, revision, data, saved)
                     VALUES ($1, 1, $2, $3) ON CONFLICT DO NOTHING RETURNING revision",
                    &[&db(id), &data, &now],
                )
                .await?
        } else {
            client
                .query_opt(
                    "UPDATE preferences SET revision = revision + 1, data = $3, saved = $4
                     WHERE account = $1 AND revision = $2 RETURNING revision",
                    &[&db(id), &(base as i64), &data, &now],
                )
                .await?
        };
        Ok(row.map(|row| row.get::<_, i64>(0) as u64))
    }

    /// Deletes the account and everything stored about it: its handle,
    /// and (by cascade) its settings profiles, friendships, requests and
    /// blocks, both ways.
    pub async fn delete(&self, id: u64) -> StoreResult<bool> {
        let changed = self
            .client()
            .await?
            .execute("DELETE FROM accounts WHERE id = $1", &[&db(id)])
            .await?;
        Ok(changed == 1)
    }

    /// The account holding `handle` (`Name#1234`, name compared without
    /// case), if any.
    pub async fn find_handle(&self, handle: &str) -> StoreResult<Option<u64>> {
        let Some((name, number)) = handle.split_once('#') else {
            return Ok(None);
        };
        // Exactly four digits, as handles are written.
        if number.len() != 4 || !number.bytes().all(|b| b.is_ascii_digit()) {
            return Ok(None);
        }
        let Ok(number) = number.parse::<u16>() else {
            return Ok(None);
        };
        if Handle::new(name, number).is_none() {
            return Ok(None);
        }
        let row = self
            .client()
            .await?
            .query_opt(
                "SELECT id FROM accounts WHERE handle_key = $1 AND handle_number = $2",
                &[&name.to_ascii_lowercase(), &i32::from(number)],
            )
            .await?;
        Ok(row.map(|row| row.get::<_, i64>(0) as u64))
    }

    /// Accounts stored (tests and metrics).
    pub async fn count(&self) -> StoreResult<u64> {
        let row = self
            .client()
            .await?
            .query_one("SELECT COUNT(*) FROM accounts", &[])
            .await?;
        Ok(row.get::<_, i64>(0) as u64)
    }
}

/// A fresh, empty schema in the test database named by
/// `ARENA_TEST_DATABASE_URL`, or `None` (after saying so) when it is not
/// set. `./scripts/check.sh` and CI always set it.
#[doc(hidden)]
pub async fn test_database() -> Option<Database> {
    let Ok(url) = std::env::var("ARENA_TEST_DATABASE_URL") else {
        eprintln!("skipped: set ARENA_TEST_DATABASE_URL to run account tests");
        return None;
    };
    let schema = format!("t{:016x}", crate::ticket::random_u64());
    let (client, connection) = tokio_postgres::connect(&url, NoTls)
        .await
        .expect("ARENA_TEST_DATABASE_URL reachable");
    tokio::spawn(connection);
    client
        .batch_execute(&format!("CREATE SCHEMA {schema}"))
        .await
        .expect("test schema created");
    Some(Database {
        url,
        schema: Some(schema),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(values: &'static [u64]) -> impl FnMut() -> u64 {
        let mut values = values.iter();
        move || *values.next().expect("enough ids")
    }

    async fn store() -> Option<Store> {
        Some(Store::connect(&test_database().await?).await.unwrap())
    }

    #[tokio::test]
    async fn one_account_per_workos_user() {
        let Some(store) = store().await else { return };
        let first = store.login("user_01A", 10, ids(&[7])).await.unwrap();
        assert_eq!((first.id, first.generation, first.handle), (7, 0, None));
        assert_eq!(store.login("user_01A", 20, ids(&[])).await.unwrap(), first);
        let other = store.login("user_01B", 30, ids(&[9])).await.unwrap();
        assert_eq!(other.id, 9);
        assert_eq!(store.count().await.unwrap(), 2);
        assert_eq!(
            store.workos_user(9).await.unwrap().as_deref(),
            Some("user_01B")
        );
    }

    #[tokio::test]
    async fn new_ids_skip_zero_and_collisions() {
        let Some(store) = store().await else { return };
        store.login("a", 0, ids(&[5])).await.unwrap();
        let second = store.login("b", 0, ids(&[0, 5, 6])).await.unwrap();
        assert_eq!(second.id, 6);
    }

    #[tokio::test]
    async fn ids_above_i64_max_round_trip() {
        let Some(store) = store().await else { return };
        let big = u64::MAX - 1;
        store.login("big", 0, move || big).await.unwrap();
        assert_eq!(store.get(big).await.unwrap().map(|a| a.id), Some(big));
    }

    #[tokio::test]
    async fn ending_sessions_and_deleting() {
        let Some(store) = store().await else { return };
        let account = store.login("sub", 0, ids(&[3])).await.unwrap();
        assert!(store.end_sessions(3).await.unwrap());
        assert_eq!(
            store.get(3).await.unwrap().map(|a| (a.id, a.generation)),
            Some((3, 1))
        );
        assert!(store.delete(account.id).await.unwrap());
        assert_eq!(store.get(3).await.unwrap(), None);
        assert!(!store.delete(3).await.unwrap());
        assert!(!store.end_sessions(3).await.unwrap());
        // Logging in again after deletion makes a new account.
        let again = store.login("sub", 0, ids(&[4])).await.unwrap();
        assert_eq!(again.id, 4);
    }

    #[tokio::test]
    async fn preferences_save_over_the_revision_they_were_read_at() {
        let Some(store) = store().await else { return };
        store.login("a", 0, ids(&[1])).await.unwrap();
        store.login("b", 0, ids(&[2])).await.unwrap();
        assert_eq!(store.preferences(1).await.unwrap(), None);
        // Nothing to save over yet.
        assert_eq!(store.save_preferences(1, 4, "x", 5).await.unwrap(), None);
        assert_eq!(
            store.save_preferences(1, 0, "one", 5).await.unwrap(),
            Some(1)
        );
        // Another device that also saw nothing saved is refused.
        assert_eq!(store.save_preferences(1, 0, "two", 6).await.unwrap(), None);
        // Of two saves over one revision, one wins.
        let (a, b) = tokio::join!(
            store.save_preferences(1, 1, "a", 7),
            store.save_preferences(1, 1, "b", 7)
        );
        let won = [a.unwrap(), b.unwrap()];
        assert_eq!(won.iter().flatten().collect::<Vec<_>>(), [&2]);
        let data = if won[0].is_some() { "a" } else { "b" };
        assert_eq!(
            store.preferences(1).await.unwrap(),
            Some(Preferences {
                revision: 2,
                data: data.into(),
                saved: 7
            })
        );
        assert_eq!(store.preferences(2).await.unwrap(), None);
        store.delete(1).await.unwrap();
        assert_eq!(store.preferences(1).await.unwrap(), None);
    }

    #[tokio::test]
    async fn the_schema_survives_reconnecting_and_migrates_once() {
        let Some(database) = test_database().await else {
            return;
        };
        let id = Store::connect(&database)
            .await
            .unwrap()
            .login("x", 0, ids(&[11]))
            .await
            .unwrap()
            .id;
        let again = Store::connect(&database).await.unwrap();
        assert_eq!(again.get(id).await.unwrap().map(|a| a.id), Some(11));
        let versions = again
            .client()
            .await
            .unwrap()
            .query_one("SELECT COUNT(*) FROM schema_migrations", &[])
            .await
            .unwrap()
            .get::<_, i64>(0);
        assert_eq!(versions, MIGRATIONS.len() as i64);
    }

    #[tokio::test]
    async fn handles_are_unique_per_name_and_number_and_renamed_weekly() {
        let Some(store) = store().await else { return };
        for id in [1u64, 2, 3] {
            store.login(&id.to_string(), 0, move || id).await.unwrap();
        }
        // Numbers come from the random source, skipping taken ones; names
        // compare without case.
        let first = store
            .set_handle(1, "Rook", 100, ids(&[41]))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(first.to_string(), "Rook#0042");
        let second = store
            .set_handle(2, "rook", 100, ids(&[41, 41, 6]))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(second.to_string(), "rook#0007");
        assert_eq!(store.get(1).await.unwrap().unwrap().handle, Some(first));
        // A rename within a week is refused; a case change is not a rename.
        assert_eq!(
            store
                .set_handle(1, "Bishop", 100 + RENAME_EVERY - 1, ids(&[0]))
                .await
                .unwrap(),
            Err(HandleError::TooSoon(100 + RENAME_EVERY))
        );
        let recased = store
            .set_handle(1, "ROOK", 200, ids(&[]))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(recased.to_string(), "ROOK#0042");
        let renamed = store
            .set_handle(1, "Bishop", 100 + RENAME_EVERY, ids(&[9]))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(renamed.to_string(), "Bishop#0010");
        assert_eq!(
            store.set_handle(99, "Rook", 0, ids(&[])).await.unwrap(),
            Err(HandleError::NoAccount)
        );
    }

    #[tokio::test]
    async fn display_names_default_to_the_handle_and_change_once_a_day() {
        let Some(store) = store().await else { return };
        store.login("a", 0, ids(&[1])).await.unwrap();
        store.login("b", 0, ids(&[2])).await.unwrap();
        // No handle, no display name.
        assert_eq!(store.get(1).await.unwrap().unwrap().display_name(), None);
        store
            .set_handle(1, "Rook", 0, ids(&[41]))
            .await
            .unwrap()
            .unwrap();
        let shown = |account: Account| account.display_name().map(|n| n.to_string());
        // By default, the handle's name.
        let rook = store.get(1).await.unwrap().unwrap();
        assert_eq!(shown(rook), Some("Rook".to_owned()));
        assert_eq!(rook.chosen_name, None);
        // The first change is free; names need not be unique.
        store
            .set_handle(2, "Wren", 0, ids(&[6]))
            .await
            .unwrap()
            .unwrap();
        let chosen = store.set_display_name(1, "Wren", 100).await.unwrap();
        assert_eq!(chosen.map(|n| n.to_string()), Ok("Wren".to_owned()));
        assert_eq!(
            shown(store.get(1).await.unwrap().unwrap()),
            Some("Wren".into())
        );
        assert_eq!(
            shown(store.get(2).await.unwrap().unwrap()),
            Some("Wren".into())
        );
        // Another within a day is refused; a change of case is not one.
        assert_eq!(
            store
                .set_display_name(1, "Bishop", 100 + DISPLAY_RENAME_EVERY - 1)
                .await
                .unwrap(),
            Err(DisplayNameError::TooSoon(100 + DISPLAY_RENAME_EVERY))
        );
        store
            .set_display_name(1, "WREN", 200)
            .await
            .unwrap()
            .unwrap();
        let recased = store.get(1).await.unwrap().unwrap();
        assert_eq!(shown(recased), Some("WREN".into()));
        assert_eq!(recased.display_renamed, Some(100));
        store
            .set_display_name(1, "Bishop", 100 + DISPLAY_RENAME_EVERY)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            shown(store.get(1).await.unwrap().unwrap()),
            Some("Bishop".into())
        );
        // Choosing the handle's own name is the default again: it follows
        // the handle from then on.
        store
            .set_display_name(1, "Rook", 100 + 2 * DISPLAY_RENAME_EVERY)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(store.get(1).await.unwrap().unwrap().chosen_name, None);
        // Clearing a handle (an admin's) clears the chosen name too.
        store.set_display_name(2, "Fenn", 0).await.unwrap().unwrap();
        assert!(store.clear_handle(2).await.unwrap());
        let cleared = store.get(2).await.unwrap().unwrap();
        assert_eq!((cleared.chosen_name, cleared.display_name()), (None, None));
        // An invalid name never reaches the database; no account, no name.
        assert!(store.set_display_name(1, "Rook Seven", 0).await.is_err());
        assert_eq!(
            store.set_display_name(99, "Rook", 0).await.unwrap(),
            Err(DisplayNameError::NoAccount)
        );
    }

    #[tokio::test]
    async fn a_crowded_name_falls_back_to_the_lowest_free_number() {
        let Some(store) = store().await else { return };
        store.login("a", 0, ids(&[1])).await.unwrap();
        store.login("b", 0, ids(&[2])).await.unwrap();
        store
            .set_handle(1, "Rook", 0, ids(&[0]))
            .await
            .unwrap()
            .unwrap();
        // The random source keeps naming the taken number 1.
        let second = store.set_handle(2, "Rook", 0, || 0).await.unwrap().unwrap();
        assert_eq!(second.number, 2);
    }

    #[tokio::test]
    async fn racing_players_never_share_a_handle() {
        let Some(store) = store().await else { return };
        let store = std::sync::Arc::new(store);
        for id in 1..=8u64 {
            store.login(&format!("r{id}"), 0, move || id).await.unwrap();
        }
        // Every random pick names number 5: one wins it, the rest fall back.
        let picks = (1..=8u64).map(|id| {
            let store = store.clone();
            tokio::spawn(async move { store.set_handle(id, "Rook", 0, || 4).await })
        });
        let mut numbers = HashSet::new();
        for pick in picks {
            let handle = pick.await.unwrap().unwrap().unwrap();
            assert!(numbers.insert(handle.number), "{handle} given twice");
        }
        assert!(numbers.contains(&5));
    }
}
