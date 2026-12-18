use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rusqlite::backup::Backup;
use rusqlite::{Connection, OptionalExtension};
use rusqlite::{Transaction, TransactionBehavior};

use crate::error::AppError;

use super::migrations;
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

        if migration_pending(&connection)? && has_application_data(&connection)? {
            create_verified_migration_backup(&connection, &path)?;
        }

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

    pub(crate) fn migrate_restored_database(&mut self) -> Result<(), AppError> {
        migrations::run(&mut self.connection)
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

fn migration_pending(connection: &Connection) -> Result<bool, AppError> {
    let has_tracking: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations')",
        [],
        |row| row.get(0),
    )?;
    let version: i64 = if has_tracking {
        connection.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?
    } else {
        0
    };
    Ok(version < i64::from(LATEST_SCHEMA_VERSION))
}

fn has_application_data(connection: &Connection) -> Result<bool, AppError> {
    for table in [
        "customers",
        "products",
        "sales",
        "payments",
        "stock_movements",
        "suppliers",
        "purchases",
    ] {
        let exists: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [table],
            |row| row.get(0),
        )?;
        if exists {
            let has_rows: bool = connection.query_row(
                &format!("SELECT EXISTS(SELECT 1 FROM {table} LIMIT 1)"),
                [],
                |row| row.get(0),
            )?;
            if has_rows {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn create_verified_migration_backup(
    connection: &Connection,
    path: &Path,
) -> Result<PathBuf, AppError> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or_else(|| {
            AppError::invalid_state("A data directory is required for a pre-migration backup.")
        })?;
    let backup_dir = parent.join("backups");
    fs::create_dir_all(&backup_dir).map_err(|error| {
        AppError::database(format!(
            "Could not create the pre-migration backup directory: {error}"
        ))
    })?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| AppError::database(format!("System clock is invalid: {error}")))?
        .as_nanos();
    let version = schema_version_if_present(connection)?;
    let destination = backup_dir.join(format!(
        "pre-migration-v{version}-to-v{}-{}-{timestamp}.sqlite3",
        LATEST_SCHEMA_VERSION,
        std::process::id()
    ));

    let result = (|| {
        let mut target = Connection::open(&destination)?;
        let backup = Backup::new(connection, &mut target)?;
        backup.run_to_completion(128, Duration::from_millis(5), None)?;
        drop(backup);
        target.pragma_update(None, "foreign_keys", "ON")?;
        let integrity: String = target.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if integrity != "ok" {
            return Err(AppError::invalid_state(format!(
                "Pre-migration backup failed integrity_check: {integrity}"
            )));
        }
        let mut check = target.prepare("PRAGMA foreign_key_check")?;
        if check.query([])?.next()?.is_some() {
            return Err(AppError::invalid_state(
                "Pre-migration backup contains a foreign-key violation.",
            ));
        }
        if schema_version_if_present(&target)? != version {
            return Err(AppError::invalid_state(
                "Pre-migration backup schema version does not match the source database.",
            ));
        }
        drop(check);
        drop(target);
        Ok(())
    })();

    if let Err(error) = result {
        let _ = fs::remove_file(&destination);
        return Err(error);
    }
    Ok(destination)
}

fn schema_version_if_present(connection: &Connection) -> Result<i64, AppError> {
    let has_tracking: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations')",
        [],
        |row| row.get(0),
    )?;
    if !has_tracking {
        return Ok(0);
    }
    connection
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .optional()
        .map(|version| version.unwrap_or(0))
        .map_err(Into::into)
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
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    use rusqlite::{Connection, params};

    use super::Database;
    use crate::database::{LATEST_SCHEMA_VERSION, migrations::run_through};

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

    #[test]
    fn populated_v7_upgrade_creates_verified_wal_safe_backup_and_preserves_legacy_rows() {
        let id = NEXT_DB_ID.fetch_add(1, Ordering::Relaxed);
        let directory =
            std::env::temp_dir().join(format!("sellerdesk-v7-upgrade-{}-{id}", std::process::id()));
        fs::create_dir_all(&directory).expect("temporary upgrade directory");
        let path = directory.join("sellerdesk.sqlite3");

        {
            let mut connection = Connection::open(&path).expect("v7 database opens");
            connection
                .pragma_update(None, "foreign_keys", "ON")
                .expect("foreign keys enabled");
            connection
                .query_row("PRAGMA journal_mode = WAL", [], |row| {
                    row.get::<_, String>(0)
                })
                .expect("WAL enabled");
            run_through(&mut connection, 7).expect("v7 migrations apply");
            connection
                .execute(
                    "INSERT INTO customers (name, created_at, updated_at) VALUES ('Legacy customer', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    [],
                )
                .expect("legacy customer");
            connection
                .execute(
                    "INSERT INTO products (name, price, purchase_price, stock_quantity, min_stock_threshold, is_active, created_at, updated_at) VALUES ('Legacy product', 300, 120, 5, 1, 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    [],
                )
                .expect("legacy product");
            connection
                .execute(
                    "INSERT INTO stock_movements (product_id, movement_type, quantity_change, unit_cost, reason, created_at) VALUES (1, 'initial_stock', 5, 120, 'Initial stock', '2026-01-01T00:00:00Z')",
                    [],
                )
                .expect("legacy stock movement");
            connection
                .execute(
                    "INSERT INTO sales (sale_number, customer_id, total_amount, created_at) VALUES ('SD-LEGACY-0001', 1, 300, '2026-01-02T00:00:00Z')",
                    [],
                )
                .expect("legacy sale");
            connection
                .execute(
                    "INSERT INTO sale_items (sale_id, product_id, product_name, unit_price, purchase_unit_cost, quantity, subtotal) VALUES (1, 1, 'Legacy product', 300, 120, 1, 300)",
                    [],
                )
                .expect("legacy sale item");
            connection
                .execute(
                    "INSERT INTO payments (customer_id, amount, payment_method, payment_date, created_at) VALUES (1, 100, 'cash', '2026-01-02T00:00:00Z', '2026-01-02T00:00:00Z')",
                    [],
                )
                .expect("legacy payment");
            connection
                .execute(
                    "INSERT INTO payment_allocations (payment_id, sale_id, amount) VALUES (1, 1, 100)",
                    [],
                )
                .expect("legacy allocation");
        }

        let upgraded = Database::open(&path).expect("v7 database upgrades");
        assert_eq!(
            upgraded.schema_version().expect("schema version"),
            LATEST_SCHEMA_VERSION
        );
        let preserved: (i64, i64, i64, i64, i64, i64) = upgraded
            .connection
            .query_row(
                "SELECT (SELECT COUNT(*) FROM customers), (SELECT COUNT(*) FROM products), (SELECT COUNT(*) FROM sales), (SELECT COUNT(*) FROM sale_items), (SELECT COUNT(*) FROM payments), (SELECT COUNT(*) FROM stock_movements)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)),
            )
            .expect("legacy rows remain queryable");
        assert_eq!(preserved, (1, 1, 1, 1, 1, 1));
        drop(upgraded);

        let backup_dir = directory.join("backups");
        let backup_path = fs::read_dir(&backup_dir)
            .expect("backup directory exists")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|candidate| {
                candidate
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("pre-migration-v7-to-v11-"))
            })
            .expect("verified pre-migration backup exists");
        let backup = Connection::open(&backup_path).expect("backup opens");
        let backup_version: i64 = backup
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("backup schema version");
        let backup_customers: i64 = backup
            .query_row("SELECT COUNT(*) FROM customers", [], |row| row.get(0))
            .expect("backup customer count");
        assert_eq!(backup_version, 7);
        assert_eq!(backup_customers, 1);
        assert_eq!(
            backup
                .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                .expect("backup integrity"),
            "ok"
        );
        drop(backup);

        for file in [
            &path,
            &path.with_extension("sqlite3-wal"),
            &path.with_extension("sqlite3-shm"),
            &backup_path,
        ] {
            let _ = fs::remove_file(file);
        }
        let _ = fs::remove_dir(&backup_dir);
        let _ = fs::remove_dir(&directory);
    }

    #[test]
    fn populated_v10_upgrade_creates_wal_safe_backup_before_manual_flexy_migration() {
        let id = NEXT_DB_ID.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "sellerdesk-v10-upgrade-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("temporary upgrade directory");
        let path = directory.join("sellerdesk.sqlite3");
        {
            let mut connection = Connection::open(&path).expect("v10 database opens");
            connection
                .pragma_update(None, "foreign_keys", "ON")
                .expect("foreign keys");
            connection
                .query_row("PRAGMA journal_mode = WAL", [], |row| {
                    row.get::<_, String>(0)
                })
                .expect("WAL");
            run_through(&mut connection, 10).expect("v10 migrations apply");
            connection.execute(
                "INSERT INTO customers (name,created_at,updated_at) VALUES ('Preexisting v10 customer','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')",
                [],
            ).expect("fixture customer");
            connection.execute("INSERT INTO flexy_wallet(id,opening_balance_dzd,opening_balance_set_at,created_at) VALUES (1,1000,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')", []).expect("legacy wallet fixture");
        }

        let upgraded = Database::open(&path).expect("v10 database migrates");
        assert_eq!(upgraded.schema_version().expect("version"), 11);
        let customer_count: i64 = upgraded
            .connection
            .query_row(
                "SELECT COUNT(*) FROM customers WHERE name='Preexisting v10 customer'",
                [],
                |row| row.get(0),
            )
            .expect("preexisting customer remains");
        let wallet_balance: i64 = upgraded
            .connection
            .query_row(
                "SELECT opening_balance_dzd FROM flexy_wallet WHERE id=1",
                [],
                |row| row.get(0),
            )
            .expect("legacy wallet remains");
        assert_eq!(customer_count, 1);
        assert_eq!(wallet_balance, 1000);
        drop(upgraded);

        let backup_dir = directory.join("backups");
        let backup_path = fs::read_dir(&backup_dir)
            .expect("backup directory")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|candidate| {
                candidate
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("pre-migration-v10-to-v11-"))
            })
            .expect("verified v10 backup");
        let backup = Connection::open(&backup_path).expect("backup opens");
        assert_eq!(
            backup
                .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| row
                    .get::<_, i64>(
                    0
                ))
                .expect("backup version"),
            10
        );
        assert_eq!(
            backup
                .query_row(
                    "SELECT COUNT(*) FROM customers WHERE name='Preexisting v10 customer'",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .expect("backup customer"),
            1
        );
        assert_eq!(
            backup
                .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                .expect("backup integrity"),
            "ok"
        );
        drop(backup);

        for file in [
            &path,
            &path.with_extension("sqlite3-wal"),
            &path.with_extension("sqlite3-shm"),
            &backup_path,
        ] {
            let _ = fs::remove_file(file);
        }
        let _ = fs::remove_dir(&backup_dir);
        let _ = fs::remove_dir(&directory);
    }

    #[test]
    fn failed_populated_v7_migration_preserves_database_and_leaves_verified_backup() {
        let id = NEXT_DB_ID.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "sellerdesk-v7-failed-upgrade-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("temporary failed-upgrade directory");
        let path = directory.join("sellerdesk.sqlite3");
        {
            let mut connection = Connection::open(&path).expect("v7 database opens");
            connection
                .pragma_update(None, "foreign_keys", "ON")
                .expect("foreign keys enabled");
            connection
                .query_row("PRAGMA journal_mode = WAL", [], |row| {
                    row.get::<_, String>(0)
                })
                .expect("WAL enabled");
            run_through(&mut connection, 7).expect("v7 migrations apply");
            connection
                .execute(
                    "INSERT INTO customers (name, created_at, updated_at) VALUES ('Preserved customer', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
                    [],
                )
                .expect("legacy customer inserted");
            connection
                .execute_batch(
                    "CREATE TRIGGER purchase_stock_movement_reference_validate BEFORE INSERT ON stock_movements
                     BEGIN SELECT RAISE(ABORT, 'intentional migration conflict'); END;",
                )
                .expect("conflicting trigger installed");
        }

        assert!(
            Database::open(&path).is_err(),
            "the intentionally conflicting migration must fail closed"
        );

        let unchanged = Connection::open(&path).expect("v7 database remains openable");
        let (version, customers, suppliers, purchases): (i64, i64, i64, i64) = unchanged
            .query_row(
                "SELECT (SELECT MAX(version) FROM schema_migrations),
                 (SELECT COUNT(*) FROM customers),
                 (SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='suppliers'),
                 (SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='purchases')",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .expect("failed migration leaves source queryable");
        assert_eq!((version, customers, suppliers, purchases), (7, 1, 0, 0));
        assert_eq!(
            unchanged
                .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                .expect("source integrity"),
            "ok"
        );
        drop(unchanged);

        let backup_dir = directory.join("backups");
        let backup_path = fs::read_dir(&backup_dir)
            .expect("pre-migration backup directory exists")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|candidate| {
                candidate
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("pre-migration-v7-to-v11-"))
            })
            .expect("backup is retained after migration failure");
        let backup = Connection::open(&backup_path).expect("pre-migration backup opens");
        let (backup_version, backup_customers): (i64, i64) = backup
            .query_row(
                "SELECT (SELECT MAX(version) FROM schema_migrations), (SELECT COUNT(*) FROM customers)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("backup state is queryable");
        assert_eq!((backup_version, backup_customers), (7, 1));
        assert_eq!(
            backup
                .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                .expect("backup integrity"),
            "ok"
        );
        drop(backup);

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite3-shm"));
        let _ = fs::remove_file(&backup_path);
        let _ = fs::remove_dir(&backup_dir);
        let _ = fs::remove_dir(&directory);
    }

    #[test]
    fn populated_v8_upgrade_preserves_legacy_stock_and_unknown_classification() {
        let id = NEXT_DB_ID.fetch_add(1, Ordering::Relaxed);
        let directory =
            std::env::temp_dir().join(format!("sellerdesk-v8-upgrade-{}-{id}", std::process::id()));
        fs::create_dir_all(&directory).expect("temporary directory");
        let path = directory.join("sellerdesk.sqlite3");
        {
            let mut conn = Connection::open(&path).expect("v8 db");
            conn.pragma_update(None, "foreign_keys", "ON").expect("FK");
            conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get::<_, String>(0))
                .expect("WAL");
            run_through(&mut conn, 8).expect("v8 migrations");
            conn.execute("INSERT INTO customers(name,created_at,updated_at) VALUES('v8 customer','2026-02-01','2026-02-01')",[]).expect("customer");
            conn.execute("INSERT INTO products(name,price,purchase_price,stock_quantity,min_stock_threshold,is_active,created_at,updated_at) VALUES('Legacy tobacco name',100,50,17,1,1,'2026-02-01','2026-02-01')",[]).expect("product");
            conn.execute("INSERT INTO stock_movements(product_id,movement_type,quantity_change,unit_cost,reason,created_at) VALUES(1,'initial_stock',17,50,'legacy','2026-02-01')",[]).expect("stock movement");
            conn.execute("INSERT INTO sales(sale_number,customer_id,total_amount,created_at) VALUES('v8-sale',1,100,'2026-02-01')",[]).expect("sale");
            conn.execute("INSERT INTO sale_items(sale_id,product_id,product_name,unit_price,purchase_unit_cost,quantity,subtotal) VALUES(1,1,'Legacy tobacco name',100,50,1,100)",[]).expect("item");
        }
        let db = Database::open(&path).expect("v8 upgrade succeeds");
        assert_eq!(db.schema_version().expect("version"), LATEST_SCHEMA_VERSION);
        let (stock,kind,origin,snapshot_origin,base_qty):(i64,String,Option<String>,Option<String>,i64)=db.connection.query_row("SELECT p.stock_quantity,p.product_type,p.origin,si.origin_snapshot,si.base_quantity FROM products p JOIN sale_items si ON si.product_id=p.id WHERE p.id=1",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).expect("upgraded row");
        assert_eq!(
            (stock, kind, origin, snapshot_origin, base_qty),
            (17, "standard".into(), None, None, 1)
        );
        let backup_dir = directory.join("backups");
        let backup_path = fs::read_dir(&backup_dir)
            .expect("backup dir")
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("pre-migration-v8-to-v11-"))
            })
            .expect("v8 backup exists");
        let backup = Connection::open(&backup_path).expect("backup readable");
        assert_eq!(
            backup
                .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                .expect("backup integrity"),
            "ok"
        );
        assert_eq!(
            backup
                .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| r
                    .get::<_, i64>(0))
                .expect("backup version"),
            8
        );
        drop(backup);
        drop(db);
        for file in [
            &path,
            &path.with_extension("sqlite3-wal"),
            &path.with_extension("sqlite3-shm"),
            &backup_path,
        ] {
            let _ = fs::remove_file(file);
        }
        let _ = fs::remove_dir(&backup_dir);
        let _ = fs::remove_dir(&directory);
    }
}
