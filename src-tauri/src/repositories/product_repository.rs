use rusqlite::{Connection, OptionalExtension, params};

use crate::{error::AppError, models::Product};

const PRODUCT_COLUMNS: &str = "id, name, description, price, purchase_price, stock_quantity, min_stock_threshold, image_path, is_active, created_at, updated_at";

pub struct ProductRepository;

impl ProductRepository {
    pub fn list(
        connection: &Connection,
        search: &str,
        status: &str,
    ) -> Result<Vec<Product>, AppError> {
        let pattern = format!("%{search}%");
        let mut statement = connection.prepare(&format!(
            "SELECT {PRODUCT_COLUMNS}
             FROM products
             WHERE (?1 = 'all' OR (?1 = 'active' AND is_active = 1) OR (?1 = 'archived' AND is_active = 0))
               AND (name LIKE ?2 ESCAPE '\\' OR COALESCE(description, '') LIKE ?2 ESCAPE '\\')
             ORDER BY name COLLATE NOCASE, id",
        ))?;
        let rows = statement.query_map(params![status, pattern], map_product)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get(connection: &Connection, id: i64) -> Result<Option<Product>, AppError> {
        connection
            .query_row(
                &format!("SELECT {PRODUCT_COLUMNS} FROM products WHERE id = ?1"),
                [id],
                map_product,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn insert(
        connection: &Connection,
        name: &str,
        description: Option<&str>,
        price: i64,
        purchase_price: i64,
        min_stock_threshold: i64,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO products (name, description, price, purchase_price, stock_quantity, min_stock_threshold, image_path, is_active, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5, NULL, 1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![name, description, price, purchase_price, min_stock_threshold],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn update(
        connection: &Connection,
        id: i64,
        name: &str,
        description: Option<&str>,
        price: i64,
        purchase_price: i64,
        min_stock_threshold: i64,
    ) -> Result<bool, AppError> {
        let changed = connection.execute(
            "UPDATE products SET name = ?1, description = ?2, price = ?3,
             purchase_price = ?4, min_stock_threshold = ?5,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?6",
            params![
                name,
                description,
                price,
                purchase_price,
                min_stock_threshold,
                id
            ],
        )?;
        Ok(changed == 1)
    }

    pub fn set_active(connection: &Connection, id: i64, active: bool) -> Result<bool, AppError> {
        let changed = connection.execute(
            "UPDATE products SET is_active = ?1,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
            params![active, id],
        )?;
        Ok(changed == 1)
    }

    pub fn set_stock_quantity(
        connection: &Connection,
        id: i64,
        stock_quantity: i64,
    ) -> Result<bool, AppError> {
        let changed = connection.execute(
            "UPDATE products SET stock_quantity = ?1,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
            params![stock_quantity, id],
        )?;
        Ok(changed == 1)
    }

    pub fn set_image_path(
        connection: &Connection,
        id: i64,
        image_path: Option<&str>,
    ) -> Result<bool, AppError> {
        let changed = connection.execute(
            "UPDATE products SET image_path = ?1,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
            params![image_path, id],
        )?;
        Ok(changed == 1)
    }
}

fn map_product(row: &rusqlite::Row<'_>) -> rusqlite::Result<Product> {
    Ok(Product {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        price: row.get(3)?,
        purchase_price: row.get(4)?,
        stock_quantity: row.get(5)?,
        min_stock_threshold: row.get(6)?,
        image_path: row.get(7)?,
        is_active: row.get::<_, i64>(8)? == 1,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}
