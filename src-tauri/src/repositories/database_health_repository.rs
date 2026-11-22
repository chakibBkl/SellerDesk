use rusqlite::Connection;

use crate::{error::AppError, models::DatabaseHealth};

pub struct DatabaseHealthRepository;

impl DatabaseHealthRepository {
    pub fn read(
        connection: &Connection,
        database_path: String,
        schema_version: u32,
    ) -> Result<DatabaseHealth, AppError> {
        let sqlite_version =
            connection.query_row("SELECT sqlite_version()", [], |row| row.get(0))?;
        let foreign_keys_enabled =
            connection.query_row("PRAGMA foreign_keys", [], |row| row.get::<_, i64>(0))? == 1;
        let journal_mode = connection.query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
        let integrity_check =
            connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;

        Ok(DatabaseHealth {
            database_path,
            sqlite_version,
            schema_version,
            foreign_keys_enabled,
            journal_mode,
            integrity_check,
        })
    }
}
