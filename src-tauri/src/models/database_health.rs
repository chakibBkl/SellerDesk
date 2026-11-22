use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseHealth {
    pub database_path: String,
    pub sqlite_version: String,
    pub schema_version: u32,
    pub foreign_keys_enabled: bool,
    pub journal_mode: String,
    pub integrity_check: String,
}
