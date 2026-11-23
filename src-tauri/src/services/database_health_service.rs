use crate::{
    database::Database, error::AppError, models::DatabaseHealth,
    repositories::DatabaseHealthRepository,
};

pub struct DatabaseHealthService;

impl DatabaseHealthService {
    pub fn read(database: &Database) -> Result<DatabaseHealth, AppError> {
        DatabaseHealthRepository::read(
            &database.connection,
            database.path().display().to_string(),
            database.schema_version()?,
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::{database::Database, services::DatabaseHealthService};

    #[test]
    fn health_service_reports_database_readiness() {
        let database = Database::in_memory().expect("database should initialize");
        let health = DatabaseHealthService::read(&database).expect("health should be readable");

        assert_eq!(health.schema_version, database.latest_schema_version());
        assert!(health.foreign_keys_enabled);
        assert_eq!(health.integrity_check, "ok");
        assert_eq!(health.journal_mode, "memory");
        assert!(!health.sqlite_version.is_empty());
    }
}
