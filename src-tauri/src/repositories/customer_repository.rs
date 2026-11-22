use rusqlite::{Connection, OptionalExtension, params};

use crate::{error::AppError, models::Customer};

pub struct CustomerRepository;

impl CustomerRepository {
    pub fn list(
        connection: &Connection,
        search: &str,
        status: &str,
    ) -> Result<Vec<Customer>, AppError> {
        let pattern = format!("%{search}%");
        let mut statement = connection.prepare(
            "SELECT id, name, phone, address, notes, created_at, updated_at, archived_at
             FROM customers
             WHERE (?1 = 'all' OR (?1 = 'active' AND archived_at IS NULL) OR (?1 = 'archived' AND archived_at IS NOT NULL))
               AND (name LIKE ?2 ESCAPE '\\' OR COALESCE(phone, '') LIKE ?2 ESCAPE '\\'
                 OR COALESCE(address, '') LIKE ?2 ESCAPE '\\' OR COALESCE(notes, '') LIKE ?2 ESCAPE '\\')
             ORDER BY name COLLATE NOCASE, id",
        )?;
        let rows = statement.query_map(params![status, pattern], map_customer)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get(connection: &Connection, id: i64) -> Result<Option<Customer>, AppError> {
        connection
            .query_row(
                "SELECT id, name, phone, address, notes, created_at, updated_at, archived_at
                 FROM customers WHERE id = ?1",
                [id],
                map_customer,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn insert(
        connection: &Connection,
        name: &str,
        phone: Option<&str>,
        address: Option<&str>,
        notes: Option<&str>,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO customers (name, phone, address, notes, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![name, phone, address, notes],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn update(
        connection: &Connection,
        id: i64,
        name: &str,
        phone: Option<&str>,
        address: Option<&str>,
        notes: Option<&str>,
    ) -> Result<bool, AppError> {
        let changed = connection.execute(
            "UPDATE customers SET name = ?1, phone = ?2, address = ?3, notes = ?4,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?5",
            params![name, phone, address, notes, id],
        )?;
        Ok(changed == 1)
    }

    pub fn set_archived(
        connection: &Connection,
        id: i64,
        archived: bool,
    ) -> Result<bool, AppError> {
        let changed = connection.execute(
            "UPDATE customers SET archived_at = CASE WHEN ?1 = 1
                 THEN COALESCE(archived_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) ELSE NULL END,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
            params![archived, id],
        )?;
        Ok(changed == 1)
    }
}

fn map_customer(row: &rusqlite::Row<'_>) -> rusqlite::Result<Customer> {
    Ok(Customer {
        id: row.get(0)?,
        name: row.get(1)?,
        phone: row.get(2)?,
        address: row.get(3)?,
        notes: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        archived_at: row.get(7)?,
    })
}
