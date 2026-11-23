use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use rusqlite::Connection;
use rusqlite::{Transaction, TransactionBehavior};

use crate::error::AppError;

use super::migrations;
#[cfg(test)]
use super::migrations::LATEST_SCHEMA_VERSION;

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

pub struct Database {
    pub(crate) connection: Connection,
    path: PathBuf,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                AppError::database(format!("Could not create database directory: {error}"))
            })?;
        }

        let connection = Connection::open(path)?;
        Self::from_connection(connection, path.to_path_buf())
    }

    fn from_connection(connection: Connection, path: PathBuf) -> Result<Self, AppError> {
        connection.busy_timeout(BUSY_TIMEOUT)?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        connection.query_row("PRAGMA journal_mode = WAL", [], |row| {
            row.get::<_, String>(0)
        })?;

        let mut database = Self { connection, path };
        migrations::run(&mut database.connection)?;
        Ok(database)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn schema_version(&self) -> Result<u32, AppError> {
        let version: i64 = self.connection.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?;
        u32::try_from(version).map_err(|_| {
            AppError::invalid_state("The schema version is outside the supported range.")
        })
    }

    #[cfg(test)]
    pub fn latest_schema_version(&self) -> u32 {
        LATEST_SCHEMA_VERSION
    }

    #[allow(dead_code)]
    pub(crate) fn transaction<T>(
        &mut self,
        operation: impl FnOnce(&Transaction<'_>) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = operation(&transaction)?;
        transaction.commit()?;
        Ok(value)
    }
}

#[cfg(test)]
impl Database {
    pub(crate) fn in_memory() -> Result<Self, AppError> {
        Self::from_connection(Connection::open_in_memory()?, PathBuf::from(":memory:"))
    }
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    use rusqlite::params;

    use super::Database;

    static NEXT_DB_ID: AtomicU64 = AtomicU64::new(0);

    struct TemporaryDatabase(PathBuf);

    impl TemporaryDatabase {
        fn new() -> Self {
            let id = NEXT_DB_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "sellerdesk-phase1-{}-{id}.sqlite3",
                std::process::id()
            ));
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TemporaryDatabase {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            let _ = std::fs::remove_file(self.0.with_extension("sqlite3-wal"));
            let _ = std::fs::remove_file(self.0.with_extension("sqlite3-shm"));
        }
    }

    #[test]
    fn creates_database_and_applies_versioned_migration() {
        let database = Database::in_memory().expect("database should initialize");
        let migration_count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("migration tracking table should be queryable");
        let migration_version: i64 = database
            .connection
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("migration version should be tracked");

        assert_eq!(
            migration_count as u32,
            database.latest_schema_version(),
            "every migration should be recorded"
        );
        assert_eq!(migration_version as u32, database.latest_schema_version());
        assert!(database.schema_version().expect("schema version") > 0);
    }

    #[test]
    fn enables_foreign_keys_on_each_opened_connection() {
        for _ in 0..2 {
            let database = Database::in_memory().expect("database should initialize");
            let enabled: i64 = database
                .connection
                .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
                .expect("foreign_keys pragma should be readable");
            assert_eq!(enabled, 1);

            let invalid_reference = database.connection.execute(
                "INSERT INTO sale_items (sale_id, product_name, unit_price, quantity, subtotal) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![999_i64, "Example", 100_i64, 1_i64, 100_i64],
            );
            assert!(invalid_reference.is_err());
        }
    }

    #[test]
    fn failed_transaction_rolls_back_prior_writes() {
        let mut database = Database::in_memory().expect("database should initialize");
        let result = database.transaction(|transaction| {
            transaction.execute(
                "INSERT INTO customers (name, created_at, updated_at) VALUES (?1, ?2, ?3)",
                params!["Temporary", "2026-01-01T00:00:00Z", "2026-01-01T00:00:00Z"],
            )?;
            transaction.execute("INSERT INTO table_that_does_not_exist VALUES (1)", [])?;
            Ok(())
        });

        assert!(result.is_err());
        let customer_count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM customers", [], |row| row.get(0))
            .expect("customer count should be queryable");
        assert_eq!(customer_count, 0);
    }

    #[test]
    fn monetary_values_are_stored_as_exact_sqlite_integers() {
        let database = Database::in_memory().expect("database should initialize");
        database
            .connection
            .execute(
                "INSERT INTO products (name, price, is_active, created_at, updated_at) VALUES (?1, ?2, 1, ?3, ?3)",
                params!["Integer amount", i64::MAX, "2026-01-01T00:00:00Z"],
            )
            .expect("integer amount should insert");
        let (stored, value_type): (i64, String) = database
            .connection
            .query_row(
                "SELECT price, typeof(price) FROM products WHERE name = ?1",
                ["Integer amount"],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("price should be readable as an integer");

        assert_eq!(stored, i64::MAX);
        assert_eq!(value_type, "integer");
    }

    #[test]
    fn reopening_database_preserves_data_and_migration_state() {
        let temporary = TemporaryDatabase::new();
        {
            let database = Database::open(temporary.path()).expect("first open should initialize");
            let journal_mode: String = database
                .connection
                .query_row("PRAGMA journal_mode", [], |row| row.get(0))
                .expect("journal mode should be readable");
            let busy_timeout: i64 = database
                .connection
                .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
                .expect("busy timeout should be readable");
            assert_eq!(journal_mode.to_lowercase(), "wal");
            assert_eq!(busy_timeout, 5_000);
            database
                .connection
                .execute(
                    "INSERT INTO customers (name, created_at, updated_at) VALUES (?1, ?2, ?3)",
                    params!["Persisted", "2026-01-01T00:00:00Z", "2026-01-01T00:00:00Z"],
                )
                .expect("customer should insert");
        }

        let reopened = Database::open(temporary.path()).expect("second open should succeed");
        let (customer_count, migration_count): (i64, i64) = reopened
            .connection
            .query_row(
                "SELECT (SELECT COUNT(*) FROM customers WHERE name = ?1), (SELECT COUNT(*) FROM schema_migrations)",
                ["Persisted"],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("persisted data and migration state should be queryable");

        assert_eq!(customer_count, 1);
        assert_eq!(
            migration_count as u32,
            reopened.latest_schema_version(),
            "reopening should not duplicate migrations"
        );
    }

    #[test]
    fn migration_tracking_records_timestamp_and_does_not_duplicate_on_reopen() {
        let temporary = TemporaryDatabase::new();
        let first = Database::open(temporary.path()).expect("first open should initialize");
        let recorded_at: String = first
            .connection
            .query_row(
                "SELECT applied_at FROM schema_migrations WHERE version = 1",
                [],
                |row| row.get(0),
            )
            .expect("migration timestamp should be recorded");
        drop(first);
        let second = Database::open(temporary.path()).expect("second open should succeed");
        let migration_count: i64 = second
            .connection
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("migration count should be queryable");

        assert!(!recorded_at.is_empty());
        assert_eq!(
            migration_count as u32,
            second.latest_schema_version(),
            "reopening should not duplicate migrations"
        );
    }
}
