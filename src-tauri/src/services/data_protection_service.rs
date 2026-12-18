use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, backup::Backup};
use serde::{Deserialize, Serialize};

use crate::{
    database::{Database, LATEST_SCHEMA_VERSION},
    error::AppError,
};

const FORMAT_VERSION: u32 = 1;
const DB_FILE: &str = "sellerdesk.sqlite3";
const PHOTO_DIR: &str = "product_photos";

#[derive(Serialize, Deserialize)]
struct Manifest {
    format_version: u32,
    created_at: String,
    app_version: String,
    schema_version: u32,
}

pub struct DataProtectionService;

impl DataProtectionService {
    pub fn backup(
        database: &Database,
        data_dir: &Path,
        destination: &Path,
    ) -> Result<PathBuf, AppError> {
        let destination = destination.to_path_buf();
        if destination.exists() {
            return Err(AppError::validation(
                "The backup destination already exists. Choose a new folder.",
            ));
        }
        let parent = destination
            .parent()
            .ok_or_else(|| AppError::validation("Choose a valid backup folder."))?;
        fs::create_dir_all(parent).map_err(io_error)?;
        let stage = unique_sibling(&destination, "tmp");
        fs::create_dir(&stage).map_err(io_error)?;
        let result = (|| {
            let mut target = Connection::open(stage.join(DB_FILE))?;
            let backup = Backup::new(&database.connection, &mut target)?;
            backup.run_to_completion(128, std::time::Duration::from_millis(5), None)?;
            drop(backup);
            drop(target);
            verify_database(&stage.join(DB_FILE))?;
            let source_photos = data_dir.join(PHOTO_DIR);
            if source_photos.exists() {
                copy_tree(&source_photos, &stage.join(PHOTO_DIR))?;
            } else {
                fs::create_dir(stage.join(PHOTO_DIR)).map_err(io_error)?;
            }
            validate_images(&Connection::open(stage.join(DB_FILE))?, &stage)?;
            let manifest = Manifest {
                format_version: FORMAT_VERSION,
                created_at: database.connection.query_row(
                    "SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')",
                    [],
                    |row| row.get(0),
                )?,
                app_version: env!("CARGO_PKG_VERSION").into(),
                schema_version: database.schema_version()?,
            };
            fs::write(
                stage.join("manifest.json"),
                serde_json::to_vec_pretty(&manifest)
                    .map_err(|e| AppError::database(e.to_string()))?,
            )
            .map_err(io_error)?;
            fs::rename(&stage, &destination).map_err(io_error)?;
            Ok(destination.clone())
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&stage);
        }
        result
    }

    pub fn restore(
        database: &mut Database,
        data_dir: &Path,
        source: &Path,
    ) -> Result<PathBuf, AppError> {
        validate_package(source)?;
        let emergency_parent = data_dir.join("backups");
        fs::create_dir_all(&emergency_parent).map_err(io_error)?;
        let emergency = emergency_parent.join(format!("emergency-{}", timestamp()));
        Self::backup(database, data_dir, &emergency)?;

        let photo_path = data_dir.join(PHOTO_DIR);
        let staged_photos = unique_sibling(&photo_path, "restore");
        let old_photos = unique_sibling(&photo_path, "previous");
        let source_photos = source.join(PHOTO_DIR);
        copy_tree(&source_photos, &staged_photos)?;
        if photo_path.exists() {
            fs::rename(&photo_path, &old_photos).map_err(io_error)?;
        }
        if let Err(error) = fs::rename(&staged_photos, &photo_path) {
            if old_photos.exists() {
                let _ = fs::rename(&old_photos, &photo_path);
            }
            let _ = fs::remove_dir_all(&staged_photos);
            return Err(io_error(error));
        }

        let incoming = Connection::open(source.join(DB_FILE))?;
        let restore_result = replace_connection(&incoming, &mut database.connection)
            .and_then(|()| database.migrate_restored_database());
        if let Err(error) = restore_result {
            if old_photos.exists() {
                let _ = fs::remove_dir_all(&photo_path);
                let _ = fs::rename(&old_photos, &photo_path);
            } else {
                let _ = fs::remove_dir_all(&photo_path);
            }
            let emergency_db = Connection::open(emergency.join(DB_FILE))?;
            if let Err(recovery) = replace_connection(&emergency_db, &mut database.connection) {
                return Err(AppError::database(format!(
                    "Restore failed ({error}); emergency recovery also failed ({recovery}). Emergency backup: {}",
                    emergency.display()
                )));
            }
            return Err(AppError::database(format!(
                "Restore failed and the previous database was recovered. Emergency backup: {}. {error}",
                emergency.display()
            )));
        }
        if old_photos.exists() {
            fs::remove_dir_all(old_photos).map_err(io_error)?;
        }
        Ok(emergency)
    }

    pub fn reset(
        database: &mut Database,
        data_dir: &Path,
        backup_destination: &Path,
    ) -> Result<PathBuf, AppError> {
        let backup = Self::backup(database, data_dir, backup_destination)?;
        let photos = data_dir.join(PHOTO_DIR);
        let staged = unique_sibling(&photos, "reset");
        if photos.exists() {
            fs::rename(&photos, &staged).map_err(io_error)?;
        }
        let result = database.transaction(|tx| {
            tx.execute_batch("DROP TRIGGER IF EXISTS sales_no_delete; DROP TRIGGER IF EXISTS sale_items_no_delete; DROP TRIGGER IF EXISTS payments_no_delete; DROP TRIGGER IF EXISTS payment_allocations_no_delete; DROP TRIGGER IF EXISTS stock_movements_no_delete; DROP TRIGGER IF EXISTS sale_cancellations_no_delete; DROP TRIGGER IF EXISTS allocation_reversals_no_delete; DROP TRIGGER IF EXISTS cash_refunds_no_delete;")?;
            tx.execute_batch("DELETE FROM payment_allocation_reversals; DELETE FROM cash_refunds; DELETE FROM sale_cancellations; DELETE FROM payment_allocations; DELETE FROM payments; DELETE FROM sale_items; DELETE FROM sales; DELETE FROM stock_movements; DELETE FROM products; DELETE FROM customers;")?;
            tx.execute_batch("CREATE TRIGGER sales_no_delete BEFORE DELETE ON sales BEGIN SELECT RAISE(ABORT, 'posted sales are immutable'); END; CREATE TRIGGER sale_items_no_delete BEFORE DELETE ON sale_items BEGIN SELECT RAISE(ABORT, 'posted sale items are immutable'); END; CREATE TRIGGER payments_no_delete BEFORE DELETE ON payments BEGIN SELECT RAISE(ABORT, 'posted payments are immutable'); END; CREATE TRIGGER payment_allocations_no_delete BEFORE DELETE ON payment_allocations BEGIN SELECT RAISE(ABORT, 'posted payment allocations are immutable'); END; CREATE TRIGGER stock_movements_no_delete BEFORE DELETE ON stock_movements BEGIN SELECT RAISE(ABORT, 'stock movements are append-only'); END; CREATE TRIGGER sale_cancellations_no_delete BEFORE DELETE ON sale_cancellations BEGIN SELECT RAISE(ABORT, 'sale cancellations are immutable'); END; CREATE TRIGGER allocation_reversals_no_delete BEFORE DELETE ON payment_allocation_reversals BEGIN SELECT RAISE(ABORT, 'allocation reversals are immutable'); END; CREATE TRIGGER cash_refunds_no_delete BEFORE DELETE ON cash_refunds BEGIN SELECT RAISE(ABORT, 'cash refunds are immutable'); END;")?;
            tx.execute("DELETE FROM sqlite_sequence WHERE name IN ('products','customers','sales','sale_items','payments','payment_allocations','stock_movements','sale_cancellations','payment_allocation_reversals','cash_refunds')", [])?;
            let remaining: i64 = tx.query_row("SELECT (SELECT COUNT(*) FROM products)+(SELECT COUNT(*) FROM customers)+(SELECT COUNT(*) FROM sales)+(SELECT COUNT(*) FROM payments)+(SELECT COUNT(*) FROM stock_movements)", [], |r| r.get(0))?;
            if remaining != 0 { return Err(AppError::invalid_state("Reset verification failed.")); }
            Ok(())
        });
        if let Err(error) = result {
            if staged.exists() {
                let _ = fs::rename(&staged, &photos);
            }
            return Err(error);
        }
        if staged.exists() {
            fs::remove_dir_all(staged).map_err(io_error)?;
        }
        Ok(backup)
    }
}

fn replace_connection(source: &Connection, destination: &mut Connection) -> Result<(), AppError> {
    destination.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?;
    let backup = Backup::new(source, destination)?;
    backup.run_to_completion(128, std::time::Duration::from_millis(5), None)?;
    drop(backup);
    verify_connection(destination)?;
    Ok(())
}

fn validate_package(path: &Path) -> Result<Manifest, AppError> {
    if !path.is_dir() {
        return Err(AppError::validation("Choose a SellerDesk backup folder."));
    }
    let manifest: Manifest =
        serde_json::from_slice(&fs::read(path.join("manifest.json")).map_err(io_error)?)
            .map_err(|_| AppError::validation("The backup manifest is invalid."))?;
    if manifest.format_version != FORMAT_VERSION || manifest.schema_version > LATEST_SCHEMA_VERSION
    {
        return Err(AppError::validation(
            "This SellerDesk backup format or schema version is not supported.",
        ));
    }
    let connection = Connection::open(path.join(DB_FILE))
        .map_err(|_| AppError::validation("The backup database is missing or invalid."))?;
    verify_connection(&connection)?;
    let schema_version: i64 = connection
        .query_row(
            "SELECT COALESCE(MAX(version),0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|_| {
            AppError::validation("The backup database has no valid SellerDesk migration history.")
        })?;
    if schema_version != i64::from(manifest.schema_version) {
        return Err(AppError::validation(
            "The backup manifest does not match its database schema.",
        ));
    }
    let required_tables: i64 = connection.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('schema_migrations','products','customers','sales','sale_items','payments','payment_allocations','stock_movements')",
        [],
        |row| row.get(0),
    )?;
    if required_tables != 8 {
        return Err(AppError::validation(
            "The selected database is not a complete SellerDesk database.",
        ));
    }
    validate_images(&connection, path)?;
    Ok(manifest)
}

fn verify_database(path: &Path) -> Result<(), AppError> {
    verify_connection(&Connection::open(path)?)
}
fn verify_connection(connection: &Connection) -> Result<(), AppError> {
    let integrity: String = connection.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if integrity != "ok" {
        return Err(AppError::invalid_state(format!(
            "SQLite integrity check failed: {integrity}"
        )));
    }
    let foreign: i64 =
        connection.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })?;
    if foreign != 0 {
        return Err(AppError::invalid_state(
            "The database contains broken foreign key references.",
        ));
    }
    Ok(())
}

fn validate_images(connection: &Connection, root: &Path) -> Result<(), AppError> {
    let mut statement =
        connection.prepare("SELECT image_path FROM products WHERE image_path IS NOT NULL")?;
    let paths = statement.query_map([], |row| row.get::<_, String>(0))?;
    for path in paths {
        let path = path?;
        let relative = Path::new(&path);
        let mut parts = relative.components();
        if !matches!(parts.next(), Some(Component::Normal(dir)) if dir == PHOTO_DIR)
            || !matches!(parts.next(), Some(Component::Normal(_)))
            || parts.next().is_some()
            || !root.join(relative).is_file()
        {
            return Err(AppError::invalid_state(format!(
                "A required product image is missing or has an invalid path: {path}"
            )));
        }
    }
    Ok(())
}

fn copy_tree(source: &Path, target: &Path) -> Result<(), AppError> {
    fs::create_dir_all(target).map_err(io_error)?;
    for entry in fs::read_dir(source).map_err(io_error)? {
        let entry = entry.map_err(io_error)?;
        let kind = entry.file_type().map_err(io_error)?;
        let target_path = target.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target_path)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target_path).map_err(io_error)?;
        } else {
            return Err(AppError::validation(
                "Backup contains an unsupported file type.",
            ));
        }
    }
    Ok(())
}

fn timestamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .to_string()
}
fn unique_sibling(path: &Path, suffix: &str) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("sellerdesk");
    path.with_file_name(format!(".{name}-{suffix}-{}", timestamp()))
}
fn io_error(error: std::io::Error) -> AppError {
    AppError::database(format!("Application data operation failed: {error}"))
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    use rusqlite::params;

    use crate::database::Database;

    use super::DataProtectionService;

    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("sellerdesk-protection-{}-{id}", std::process::id()));
            std::fs::create_dir_all(&path).expect("temp directory");
            Self(path)
        }
        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn add_customer(database: &Database, name: &str) {
        database.connection.execute("INSERT INTO customers(name,created_at,updated_at) VALUES(?1,'2026-01-01','2026-01-01')", [name]).expect("customer insert");
    }

    #[test]
    fn backup_is_wal_safe_verified_and_includes_required_product_images() {
        let temp = Temp::new();
        let data = temp.path().join("data");
        std::fs::create_dir_all(data.join("product_photos")).expect("photos");
        let photo = data.join("product_photos/p.png");
        std::fs::write(&photo, b"sample image bytes").expect("photo");
        let database = Database::open(&temp.path().join("active.sqlite3")).expect("database");
        database.connection.execute("INSERT INTO products(name,price,purchase_price,stock_quantity,min_stock_threshold,image_path,is_active,created_at,updated_at) VALUES('Photo',100,50,1,0,'product_photos/p.png',1,'2026-01-01','2026-01-01')", []).expect("product");
        add_customer(&database, "WAL customer");
        let package = temp.path().join("backup");
        DataProtectionService::backup(&database, &data, &package).expect("backup");
        assert!(package.join("manifest.json").is_file());
        assert_eq!(
            std::fs::read(package.join("product_photos/p.png")).expect("copied photo"),
            b"sample image bytes"
        );
        let backup =
            rusqlite::Connection::open(package.join("sellerdesk.sqlite3")).expect("backup db");
        let count: i64 = backup
            .query_row(
                "SELECT COUNT(*) FROM customers WHERE name='WAL customer'",
                [],
                |r| r.get(0),
            )
            .expect("customer in snapshot");
        assert_eq!(count, 1);
        assert_eq!(
            backup
                .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                .expect("integrity"),
            "ok"
        );
    }

    #[test]
    fn restore_recovers_database_and_images_and_rejects_invalid_package_without_mutation() {
        let temp = Temp::new();
        let data = temp.path().join("data");
        std::fs::create_dir_all(data.join("product_photos")).expect("photos");
        std::fs::write(data.join("product_photos/a.png"), b"image").expect("photo");
        let mut database = Database::open(&temp.path().join("live.sqlite3")).expect("database");
        database.connection.execute("INSERT INTO products(name,price,purchase_price,stock_quantity,min_stock_threshold,image_path,is_active,created_at,updated_at) VALUES('Photo',100,50,1,0,'product_photos/a.png',1,'2026-01-01','2026-01-01')",[]).expect("product");
        add_customer(&database, "Before");
        let package = temp.path().join("valid");
        DataProtectionService::backup(&database, &data, &package).expect("backup");
        add_customer(&database, "After");
        std::fs::write(data.join("product_photos/a.png"), b"current image")
            .expect("replace current image");
        DataProtectionService::restore(&mut database, &data, &package).expect("restore");
        let count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM customers", [], |r| r.get(0))
            .expect("count");
        assert_eq!(count, 1);
        assert!(data.join("product_photos/a.png").is_file());
        assert_eq!(
            std::fs::read(data.join("product_photos/a.png")).expect("restored image"),
            b"image"
        );

        let bad = temp.path().join("invalid");
        std::fs::create_dir_all(&bad).expect("invalid dir");
        std::fs::write(bad.join("manifest.json"), "{}").expect("bad manifest");
        assert!(DataProtectionService::restore(&mut database, &data, &bad).is_err());
        let after: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM customers", [], |r| r.get(0))
            .expect("still count");
        assert_eq!(after, 1);
    }

    #[test]
    fn reset_requires_backup_preserves_migration_history_and_rolls_back_on_failure() {
        let temp = Temp::new();
        let data = temp.path().join("data");
        std::fs::create_dir_all(data.join("product_photos")).expect("photos");
        std::fs::write(data.join("product_photos/unused.png"), b"image").expect("image");
        let mut database = Database::open(&temp.path().join("db.sqlite3")).expect("database");
        add_customer(&database, "Shop customer");
        let version = database.schema_version().expect("version");
        let backup = temp.path().join("reset-backup");
        database.connection.execute_batch("CREATE TRIGGER fail_customer_delete BEFORE DELETE ON customers BEGIN SELECT RAISE(ABORT,'forced reset failure'); END;").expect("failure trigger");
        assert!(DataProtectionService::reset(&mut database, &data, &backup).is_err());
        let count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM customers", [], |r| r.get(0))
            .expect("rollback count");
        assert_eq!(count, 1);
        assert!(data.join("product_photos/unused.png").is_file());
        database
            .connection
            .execute_batch("DROP TRIGGER fail_customer_delete;")
            .expect("remove test trigger");
        DataProtectionService::reset(&mut database, &data, &temp.path().join("successful-backup"))
            .expect("reset");
        let empty:i64=database.connection.query_row("SELECT (SELECT COUNT(*) FROM products)+(SELECT COUNT(*) FROM customers)+(SELECT COUNT(*) FROM sales)+(SELECT COUNT(*) FROM payments)+(SELECT COUNT(*) FROM payment_allocations)+(SELECT COUNT(*) FROM stock_movements)",[],|r|r.get(0)).expect("empty verification");
        assert_eq!(empty, 0);
        assert_eq!(
            database.schema_version().expect("migration history"),
            version
        );
        assert!(
            database
                .connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version=?1)",
                    params![version],
                    |r| r.get::<_, i64>(0)
                )
                .expect("migration exists")
                == 1
        );
        assert!(!data.join("product_photos/unused.png").exists());
    }
}
