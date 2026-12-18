use rusqlite::{Connection, TransactionBehavior};

use crate::error::AppError;

const INITIAL_SCHEMA: &str = include_str!("migrations/0001_initial.sql");
const INVENTORY_FOUNDATION: &str = include_str!("migrations/0002_inventory_foundation.sql");
const PRODUCT_INVENTORY_COMPLETION: &str =
    include_str!("migrations/0003_product_inventory_completion.sql");
const SALES_CHECKOUT: &str = include_str!("migrations/0004_sales_checkout.sql");
const REPORTING_INDEXES: &str = include_str!("migrations/0005_reporting_indexes.sql");
const DATA_PROTECTION: &str = include_str!("migrations/0006_data_protection.sql");
const FINANCIAL_LEDGER: &str = include_str!("migrations/0007_financial_ledger.sql");
const SUPPLIER_PURCHASING: &str = include_str!("migrations/0008_supplier_purchasing.sql");
const PHASE3_DOMAINS: &str = include_str!("migrations/0009_phase3_domains.sql");
const MANAGEMENT_AND_FLEXY: &str = include_str!("migrations/0010_management_and_flexy.sql");
const FLEXY_MANUAL_TRANSACTIONS: &str =
    include_str!("migrations/0011_flexy_manual_transactions.sql");
pub const LATEST_SCHEMA_VERSION: u32 = 11;

struct Migration {
    version: u32,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_schema",
        sql: INITIAL_SCHEMA,
    },
    Migration {
        version: 2,
        name: "inventory_foundation",
        sql: INVENTORY_FOUNDATION,
    },
    Migration {
        version: 3,
        name: "product_inventory_completion",
        sql: PRODUCT_INVENTORY_COMPLETION,
    },
    Migration {
        version: 4,
        name: "sales_checkout",
        sql: SALES_CHECKOUT,
    },
    Migration {
        version: 5,
        name: "reporting_indexes",
        sql: REPORTING_INDEXES,
    },
    Migration {
        version: 6,
        name: "data_protection",
        sql: DATA_PROTECTION,
    },
    Migration {
        version: 7,
        name: "financial_ledger",
        sql: FINANCIAL_LEDGER,
    },
    Migration {
        version: 8,
        name: "supplier_purchasing",
        sql: SUPPLIER_PURCHASING,
    },
    Migration {
        version: 9,
        name: "phase3_domains",
        sql: PHASE3_DOMAINS,
    },
    Migration {
        version: 10,
        name: "management_and_flexy",
        sql: MANAGEMENT_AND_FLEXY,
    },
    Migration {
        version: 11,
        name: "flexy_manual_transactions",
        sql: FLEXY_MANUAL_TRANSACTIONS,
    },
];

pub fn run(connection: &mut Connection) -> Result<(), AppError> {
    run_through(connection, LATEST_SCHEMA_VERSION)
}

pub(super) fn run_through(
    connection: &mut Connection,
    target_version: u32,
) -> Result<(), AppError> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        );",
    )?;

    for migration in MIGRATIONS {
        if migration.version > target_version {
            break;
        }
        apply_migration(connection, migration)?;
    }

    Ok(())
}

fn apply_migration(connection: &mut Connection, migration: &Migration) -> Result<(), AppError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;

    let current_version: i64 = transaction.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if current_version > i64::from(LATEST_SCHEMA_VERSION) {
        return Err(AppError::invalid_state(format!(
            "Database schema version {current_version} is newer than this application supports."
        )));
    }

    let exists: bool = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
        [i64::from(migration.version)],
        |row| row.get(0),
    )?;
    if exists {
        transaction.commit()?;
        return Ok(());
    }

    transaction.execute_batch(migration.sql)?;
    transaction.execute(
        "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
        (i64::from(migration.version), migration.name),
    )?;
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::{
            atomic::{AtomicU64, Ordering},
            mpsc,
        },
        thread,
        time::Duration,
    };

    use rusqlite::{Connection, TransactionBehavior};

    use super::{INITIAL_SCHEMA, Migration, apply_migration};

    static NEXT_DB_ID: AtomicU64 = AtomicU64::new(0);

    struct TemporaryDatabase(PathBuf);

    impl TemporaryDatabase {
        fn new() -> Self {
            let id = NEXT_DB_ID.fetch_add(1, Ordering::Relaxed);
            Self(std::env::temp_dir().join(format!(
                "sellerdesk-migration-race-{}-{id}.sqlite3",
                std::process::id()
            )))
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
    fn rechecks_migration_state_after_waiting_for_immediate_transaction() {
        let temporary = TemporaryDatabase::new();
        let mut first_connection = Connection::open(temporary.path()).expect("first connection");
        first_connection
            .query_row("PRAGMA journal_mode = WAL", [], |row| {
                row.get::<_, String>(0)
            })
            .expect("WAL should be enabled");
        first_connection
            .execute_batch(
                "CREATE TABLE schema_migrations (
                    version INTEGER PRIMARY KEY NOT NULL,
                    name TEXT NOT NULL,
                    applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
                );",
            )
            .expect("migration tracking table should be created");
        first_connection
            .execute_batch(INITIAL_SCHEMA)
            .expect("initial schema should be prepared");

        let writer = first_connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .expect("writer should acquire the migration lock");
        writer
            .execute(
                "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
                (1_i64, "initial_schema"),
            )
            .expect("first migrator should record its uncommitted version");

        let (waiting_sender, waiting_receiver) = mpsc::channel();
        let (release_sender, release_receiver) = mpsc::channel();
        let migration_path = temporary.path().to_path_buf();
        let competing_migration = thread::spawn(move || {
            let mut second_connection =
                Connection::open(migration_path).expect("second connection should open");
            let mut reported_wait = false;
            second_connection
                .busy_handler(Some(move |_| {
                    if !reported_wait {
                        reported_wait = true;
                        waiting_sender
                            .send(())
                            .expect("test should still be waiting for the lock");
                        if release_receiver.recv().is_err() {
                            return false;
                        }
                    }
                    true
                }))
                .expect("busy handler should be installed");

            apply_migration(
                &mut second_connection,
                &Migration {
                    version: 1,
                    name: "initial_schema",
                    sql: INITIAL_SCHEMA,
                },
            )
        });

        waiting_receiver
            .recv_timeout(Duration::from_secs(5))
            .expect("second migrator should wait for the IMMEDIATE transaction");
        writer
            .commit()
            .expect("first migrator should commit its version");
        release_sender
            .send(())
            .expect("second migrator should resume after commit");
        competing_migration
            .join()
            .expect("second migration thread should complete")
            .expect("second migrator should observe the committed version and skip DDL");

        let migration_count: i64 = first_connection
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .expect("migration tracking rows should be queryable");
        assert_eq!(migration_count, 1);

        drop(first_connection);
    }
}
