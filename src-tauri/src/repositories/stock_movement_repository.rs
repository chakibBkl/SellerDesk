use rusqlite::{Connection, params};

use crate::{error::AppError, models::StockMovement};

pub struct StockMovementRepository;

impl StockMovementRepository {
    pub fn insert(
        connection: &Connection,
        product_id: i64,
        movement_type: &str,
        quantity_change: i64,
        unit_cost: Option<i64>,
        reference_id: Option<i64>,
        reference_type: Option<&str>,
        notes: Option<&str>,
    ) -> Result<i64, AppError> {
        let created_at = chrono::Utc::now().to_rfc3339(); // or strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
        connection.execute(
            "INSERT INTO stock_movements (product_id, movement_type, quantity_change, unit_cost, reference_id, reference_type, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![
                product_id,
                movement_type,
                quantity_change,
                unit_cost,
                reference_id,
                reference_type,
                notes,
            ],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn list_by_product(
        connection: &Connection,
        product_id: i64,
    ) -> Result<Vec<StockMovement>, AppError> {
        let mut statement = connection.prepare(
            "SELECT id, product_id, movement_type, quantity_change, unit_cost, reference_id, reference_type, notes, created_at
             FROM stock_movements
             WHERE product_id = ?1
             ORDER BY id DESC",
        )?;
        let rows = statement.query_map([product_id], map_stock_movement)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }
}

fn map_stock_movement(row: &rusqlite::Row<'_>) -> rusqlite::Result<StockMovement> {
    Ok(StockMovement {
        id: row.get(0)?,
        product_id: row.get(1)?,
        movement_type: row.get(2)?,
        quantity_change: row.get(3)?,
        unit_cost: row.get(4)?,
        reference_id: row.get(5)?,
        reference_type: row.get(6)?,
        notes: row.get(7)?,
        created_at: row.get(8)?,
    })
}
