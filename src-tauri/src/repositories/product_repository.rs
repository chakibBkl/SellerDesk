use rusqlite::{Connection, OptionalExtension, params};

use crate::{error::AppError, models::Product};

const PRODUCT_COLUMNS: &str = "id, name, description, price, purchase_price, stock_quantity, min_stock_threshold, image_path, is_active, created_at, updated_at, product_type, origin, stock_unit, packs_per_carton, cigarettes_per_pack, tobacco_pack_price, tobacco_cigarette_price, nuts_purchase_price_per_kg, nuts_selling_price_per_kg, inventory_cost_milli_dzd";

pub struct ProductRepository;

impl ProductRepository {
    pub fn list_tobacco_bundles(
        connection: &Connection,
        product_id: i64,
    ) -> Result<Vec<crate::models::TobaccoBundle>, AppError> {
        let mut statement = connection.prepare("SELECT id, product_id, cigarette_quantity, selling_price, is_active FROM tobacco_bundles WHERE product_id=?1 ORDER BY cigarette_quantity, id")?;
        let rows = statement.query_map([product_id], |row| {
            Ok(crate::models::TobaccoBundle {
                id: row.get(0)?,
                product_id: row.get(1)?,
                cigarette_quantity: row.get(2)?,
                selling_price: row.get(3)?,
                is_active: row.get::<_, i64>(4)? == 1,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn save_tobacco_bundle(
        connection: &Connection,
        product_id: i64,
        input: &crate::models::TobaccoBundleInput,
    ) -> Result<i64, AppError> {
        connection.execute("INSERT INTO tobacco_bundles(product_id,cigarette_quantity,selling_price,is_active,created_at,updated_at) VALUES(?1,?2,?3,1,strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now')) ON CONFLICT(product_id,cigarette_quantity) DO UPDATE SET selling_price=excluded.selling_price,is_active=1,updated_at=excluded.updated_at", params![product_id,input.cigarette_quantity,input.selling_price])?;
        connection
            .query_row(
                "SELECT id FROM tobacco_bundles WHERE product_id=?1 AND cigarette_quantity=?2",
                params![product_id, input.cigarette_quantity],
                |row| row.get(0),
            )
            .map_err(Into::into)
    }

    pub fn set_tobacco_bundle_active(
        connection: &Connection,
        bundle_id: i64,
        active: bool,
    ) -> Result<bool, AppError> {
        Ok(connection.execute("UPDATE tobacco_bundles SET is_active=?1,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?2", params![active,bundle_id])? == 1)
    }

    pub fn list_pos(connection: &Connection) -> Result<Vec<crate::models::PosProduct>, AppError> {
        let mut statement = connection.prepare(
            "SELECT id, name, price, stock_quantity, image_path, product_type, origin,
                    tobacco_pack_price, tobacco_cigarette_price, cigarettes_per_pack, nuts_selling_price_per_kg
             FROM products WHERE is_active = 1 ORDER BY name COLLATE NOCASE, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                crate::models::PosProduct {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    price: row.get(2)?,
                    stock_quantity: row.get(3)?,
                    image_path: row.get(4)?,
                    product_type: row.get(5)?,
                    origin: row.get(6)?,
                    tobacco_pack_price: row.get(7)?,
                    tobacco_cigarette_price: row.get(8)?,
                    cigarettes_per_pack: row.get(9)?,
                    nuts_selling_price_per_kg: row.get(10)?,
                    tobacco_bundles: Vec::new(),
                },
                row.get::<_, String>(5)?,
            ))
        })?;
        let rows = rows.collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(mut product, kind)| {
                if kind == "tobacco" {
                    product.tobacco_bundles = Self::list_tobacco_bundles(connection, product.id)?
                        .into_iter()
                        .filter(|b| b.is_active)
                        .collect();
                }
                Ok(product)
            })
            .collect()
    }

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

    pub fn set_inventory_balance(
        connection: &Connection,
        id: i64,
        stock_quantity: i64,
        purchase_price: i64,
    ) -> Result<bool, AppError> {
        let changed = connection.execute(
            "UPDATE products SET stock_quantity = ?1, purchase_price = ?2,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?3",
            params![stock_quantity, purchase_price, id],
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

    pub fn set_phase3_classification(
        connection: &Connection,
        id: i64,
        product_type: &str,
        origin: Option<&str>,
        stock_unit: &str,
        packs_per_carton: Option<i64>,
        cigarettes_per_pack: Option<i64>,
        pack_price: Option<i64>,
        cigarette_price: Option<i64>,
        nuts_purchase_price_per_kg: Option<i64>,
        nuts_selling_price_per_kg: Option<i64>,
    ) -> Result<bool, AppError> {
        let changed = connection.execute(
            "UPDATE products SET product_type = ?1, origin = ?2, stock_unit = ?3,
             packs_per_carton = ?4, cigarettes_per_pack = ?5, tobacco_pack_price = ?6,
             tobacco_cigarette_price = ?7, nuts_purchase_price_per_kg = ?8,
             nuts_selling_price_per_kg = ?9, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?10",
            params![
                product_type,
                origin,
                stock_unit,
                packs_per_carton,
                cigarettes_per_pack,
                pack_price,
                cigarette_price,
                nuts_purchase_price_per_kg,
                nuts_selling_price_per_kg,
                id
            ],
        )?;
        Ok(changed == 1)
    }

    pub fn set_special_inventory(
        connection: &Connection,
        id: i64,
        stock_quantity: i64,
        inventory_cost_milli_dzd: i64,
    ) -> Result<bool, AppError> {
        if stock_quantity < 0 || inventory_cost_milli_dzd < 0 {
            return Err(AppError::validation(
                "Inventory balances cannot be negative.",
            ));
        }
        let changed = connection.execute(
            "UPDATE products SET stock_quantity = ?1, inventory_cost_milli_dzd = ?2,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?3",
            params![stock_quantity, inventory_cost_milli_dzd, id],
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
        product_type: row.get(11)?,
        origin: row.get(12)?,
        stock_unit: row.get(13)?,
        packs_per_carton: row.get(14)?,
        cigarettes_per_pack: row.get(15)?,
        tobacco_pack_price: row.get(16)?,
        tobacco_cigarette_price: row.get(17)?,
        nuts_purchase_price_per_kg: row.get(18)?,
        nuts_selling_price_per_kg: row.get(19)?,
        inventory_cost_milli_dzd: row.get(20)?,
    })
}
