use rusqlite::{Connection, OptionalExtension, params};

use super::date_range::local_day_range;
use crate::{
    error::AppError,
    models::{StockAlert, StockMovement},
};

const MOVEMENT_COLUMNS: &str = "id, product_id, movement_type, quantity_change, unit_cost, reference_id, reference_type, reason, notes, created_at, inventory_cost_change_milli_dzd";

pub struct StockMovementRepository;

impl StockMovementRepository {
    pub fn insert(
        connection: &Connection,
        product_id: i64,
        movement_type: &str,
        quantity: i64,
        unit_cost: Option<i64>,
        reference_id: Option<i64>,
        reference_type: Option<&str>,
        reason: &str,
        notes: Option<&str>,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO stock_movements (product_id, movement_type, quantity_change, unit_cost, reference_id, reference_type, reason, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![
                product_id,
                movement_type,
                quantity,
                unit_cost,
                reference_id,
                reference_type,
                reason,
                notes,
            ],
        )?;
        Ok(connection.last_insert_rowid())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_with_cost(
        connection: &Connection,
        product_id: i64,
        movement_type: &str,
        quantity: i64,
        unit_cost: Option<i64>,
        inventory_cost_change_milli_dzd: i64,
        reference_id: Option<i64>,
        reference_type: Option<&str>,
        reason: &str,
        notes: Option<&str>,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO stock_movements (product_id, movement_type, quantity_change, unit_cost,
             reference_id, reference_type, reason, notes, created_at, inventory_cost_change_milli_dzd)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?9)",
            params![product_id, movement_type, quantity, unit_cost, reference_id, reference_type,
                reason, notes, inventory_cost_change_milli_dzd],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn get(connection: &Connection, id: i64) -> Result<Option<StockMovement>, AppError> {
        connection
            .query_row(
                &format!("SELECT {MOVEMENT_COLUMNS} FROM stock_movements WHERE id = ?1"),
                [id],
                map_stock_movement,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn list_by_product(
        connection: &Connection,
        product_id: i64,
    ) -> Result<Vec<StockMovement>, AppError> {
        let mut statement = connection.prepare(&format!(
            "SELECT {MOVEMENT_COLUMNS}
             FROM stock_movements
             WHERE product_id = ?1
             ORDER BY id DESC",
        ))?;
        let rows = statement.query_map([product_id], map_stock_movement)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn expected_quantity(connection: &Connection, product_id: i64) -> Result<i64, AppError> {
        connection
            .query_row(
                "SELECT COALESCE(SUM(
                    CASE movement_type
                        WHEN 'initial_stock' THEN quantity_change
                        WHEN 'manual_increase' THEN quantity_change
                        WHEN 'manual_decrease' THEN -quantity_change
                        WHEN 'sale' THEN -quantity_change
                        ELSE 0
                    END
                 ), 0)
                 FROM stock_movements
                 WHERE product_id = ?1",
                [product_id],
                |row| row.get(0),
            )
            .map_err(Into::into)
    }

    pub fn list_alerts(connection: &Connection) -> Result<Vec<StockAlert>, AppError> {
        let mut statement = connection.prepare(
            "SELECT id, name, stock_quantity, min_stock_threshold,
                    CASE WHEN stock_quantity = 0 THEN 'out_of_stock' ELSE 'low_stock' END
             FROM products
             WHERE is_active = 1 AND stock_quantity <= min_stock_threshold
             ORDER BY CASE WHEN stock_quantity = 0 THEN 0 ELSE 1 END, name COLLATE NOCASE, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(StockAlert {
                product_id: row.get(0)?,
                name: row.get(1)?,
                stock_quantity: row.get(2)?,
                min_stock_threshold: row.get(3)?,
                status: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn list_all_in_range(
        connection: &Connection,
        start: &str,
        end: &str,
    ) -> Result<Vec<StockMovement>, AppError> {
        let range = local_day_range("created_at");
        let mut statement = connection.prepare(&format!(
            "SELECT {MOVEMENT_COLUMNS} FROM stock_movements WHERE {range} ORDER BY created_at DESC, id DESC"
        ))?;
        let rows = statement.query_map(params![start, end], map_stock_movement)?;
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
        reason: row.get(7)?,
        notes: row.get(8)?,
        created_at: row.get(9)?,
        inventory_cost_change_milli_dzd: row.get(10)?,
    })
}
