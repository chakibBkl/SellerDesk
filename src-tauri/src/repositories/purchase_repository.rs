use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    error::AppError,
    models::{OutstandingPurchase, Purchase, PurchaseCancellation, PurchaseItem},
};

const PURCHASE_SELECT: &str = "
    SELECT p.id, p.purchase_number, p.supplier_id, s.name AS supplier_name, p.total_amount,
           CASE WHEN EXISTS(SELECT 1 FROM purchase_cancellations pc WHERE pc.purchase_id = p.id) THEN 0 ELSE
             COALESCE((SELECT SUM(a.amount - COALESCE((SELECT SUM(r.amount)
                 FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id), 0))
                 FROM purchase_payment_allocations a WHERE a.purchase_id = p.id), 0) END AS paid_amount,
           CASE WHEN EXISTS(SELECT 1 FROM purchase_cancellations pc WHERE pc.purchase_id = p.id) THEN 0 ELSE
             p.total_amount - COALESCE((SELECT SUM(a.amount - COALESCE((SELECT SUM(r.amount)
                 FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id), 0))
                 FROM purchase_payment_allocations a WHERE a.purchase_id = p.id), 0) END AS remaining_amount,
           CASE WHEN EXISTS(SELECT 1 FROM purchase_cancellations pc WHERE pc.purchase_id = p.id) THEN 'cancelled'
             WHEN p.total_amount = 0 THEN 'fully_paid'
             WHEN COALESCE((SELECT SUM(a.amount - COALESCE((SELECT SUM(r.amount)
                 FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id), 0))
                 FROM purchase_payment_allocations a WHERE a.purchase_id = p.id), 0) = 0 THEN 'unpaid'
             WHEN COALESCE((SELECT SUM(a.amount - COALESCE((SELECT SUM(r.amount)
                 FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id), 0))
                 FROM purchase_payment_allocations a WHERE a.purchase_id = p.id), 0) < p.total_amount THEN 'partially_paid'
             ELSE 'fully_paid' END AS payment_status,
           p.notes, p.created_at
    FROM purchases p JOIN suppliers s ON s.id = p.supplier_id";

pub struct PurchaseRepository;

impl PurchaseRepository {
    pub fn list(
        connection: &Connection,
        search: &str,
        status: &str,
        supplier_id: Option<i64>,
    ) -> Result<Vec<Purchase>, AppError> {
        let pattern = format!("%{search}%");
        let mut statement = connection.prepare(&format!(
            "WITH purchase_summary AS ({PURCHASE_SELECT})
             SELECT * FROM purchase_summary
             WHERE (?3 IS NULL OR supplier_id = ?3)
               AND (purchase_number LIKE ?1 ESCAPE '\\' OR supplier_name LIKE ?1 ESCAPE '\\')
               AND (?2 = 'all' OR payment_status = ?2)
             ORDER BY created_at DESC, id DESC"
        ))?;
        let rows = statement.query_map(params![pattern, status, supplier_id], map_purchase)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get(connection: &Connection, id: i64) -> Result<Option<Purchase>, AppError> {
        connection
            .query_row(
                &format!("WITH purchase_summary AS ({PURCHASE_SELECT}) SELECT * FROM purchase_summary WHERE id = ?1"),
                [id],
                map_purchase,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn insert(
        connection: &Connection,
        purchase_number: &str,
        supplier_id: i64,
        total_amount: i64,
        notes: Option<&str>,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO purchases (purchase_number, supplier_id, total_amount, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![purchase_number, supplier_id, total_amount, notes],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn insert_item(
        connection: &Connection,
        purchase_id: i64,
        product_id: i64,
        product_name: &str,
        unit_purchase_price: i64,
        quantity: i64,
        subtotal: i64,
    ) -> Result<i64, AppError> {
        let cost_milli = subtotal.checked_mul(1_000).ok_or_else(|| {
            AppError::validation("Purchase item cost is outside the supported range.")
        })?;
        connection.execute(
            "INSERT INTO purchase_items (purchase_id, product_id, product_name, unit_purchase_price, quantity, subtotal,
             purchase_unit, base_quantity, conversion_factor, cost_milli_dzd, rounding_adjustment_milli_dzd)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'unit', ?5, 1, ?7, 0)",
            params![purchase_id, product_id, product_name, unit_purchase_price, quantity, subtotal, cost_milli],
        )?;
        Ok(connection.last_insert_rowid())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_special_item(
        connection: &Connection,
        purchase_id: i64,
        product_id: i64,
        product_name: &str,
        unit_purchase_price: i64,
        display_quantity: i64,
        subtotal: i64,
        purchase_unit: &str,
        base_quantity: i64,
        conversion_factor: i64,
        cost_milli_dzd: i64,
        rounding_adjustment_milli_dzd: i64,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO purchase_items (purchase_id, product_id, product_name, unit_purchase_price, quantity, subtotal,
             purchase_unit, base_quantity, conversion_factor, cost_milli_dzd, rounding_adjustment_milli_dzd)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![purchase_id, product_id, product_name, unit_purchase_price, display_quantity, subtotal,
                purchase_unit, base_quantity, conversion_factor, cost_milli_dzd, rounding_adjustment_milli_dzd],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn list_items(
        connection: &Connection,
        purchase_id: i64,
    ) -> Result<Vec<PurchaseItem>, AppError> {
        let mut statement = connection.prepare(
            "SELECT id, purchase_id, product_id, product_name, quantity, unit_purchase_price, subtotal,
                    purchase_unit, base_quantity, conversion_factor, cost_milli_dzd, rounding_adjustment_milli_dzd
             FROM purchase_items WHERE purchase_id = ?1 ORDER BY id",
        )?;
        let rows = statement.query_map([purchase_id], |row| {
            Ok(PurchaseItem {
                id: row.get(0)?,
                purchase_id: row.get(1)?,
                product_id: row.get(2)?,
                product_name: row.get(3)?,
                quantity: row.get(4)?,
                unit_purchase_price: row.get(5)?,
                subtotal: row.get(6)?,
                purchase_unit: row.get(7)?,
                base_quantity: row.get(8)?,
                conversion_factor: row.get(9)?,
                cost_milli_dzd: row.get(10)?,
                rounding_adjustment_milli_dzd: row.get(11)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn cancellation(
        connection: &Connection,
        purchase_id: i64,
    ) -> Result<Option<PurchaseCancellation>, AppError> {
        connection
            .query_row(
                "SELECT id, reason, cancelled_at, paid_amount, cancelled_debt
                 FROM purchase_cancellations WHERE purchase_id = ?1",
                [purchase_id],
                |row| {
                    Ok(PurchaseCancellation {
                        id: row.get(0)?,
                        reason: row.get(1)?,
                        cancelled_at: row.get(2)?,
                        paid_amount: row.get(3)?,
                        cancelled_debt: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn list_outstanding_for_supplier(
        connection: &Connection,
        supplier_id: i64,
    ) -> Result<Vec<OutstandingPurchase>, AppError> {
        let mut statement = connection.prepare(
            "SELECT p.id, p.purchase_number, p.total_amount,
                    COALESCE((SELECT SUM(a.amount - COALESCE((SELECT SUM(r.amount)
                        FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id), 0))
                        FROM purchase_payment_allocations a WHERE a.purchase_id = p.id), 0) AS paid_amount,
                    p.total_amount - COALESCE((SELECT SUM(a.amount - COALESCE((SELECT SUM(r.amount)
                        FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id), 0))
                        FROM purchase_payment_allocations a WHERE a.purchase_id = p.id), 0) AS remaining_amount,
                    p.created_at
             FROM purchases p
             WHERE p.supplier_id = ?1 AND p.total_amount > 0
               AND NOT EXISTS (SELECT 1 FROM purchase_cancellations pc WHERE pc.purchase_id = p.id)
               AND p.total_amount > COALESCE((SELECT SUM(a.amount - COALESCE((SELECT SUM(r.amount)
                    FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id), 0))
                    FROM purchase_payment_allocations a WHERE a.purchase_id = p.id), 0)
             ORDER BY p.created_at, p.id",
        )?;
        let rows = statement.query_map([supplier_id], |row| {
            Ok(OutstandingPurchase {
                id: row.get(0)?,
                purchase_number: row.get(1)?,
                total_amount: row.get(2)?,
                paid_amount: row.get(3)?,
                remaining_amount: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn next_purchase_number(connection: &Connection) -> Result<String, AppError> {
        let local_date: String =
            connection.query_row("SELECT strftime('%Y%m%d', 'now', 'localtime')", [], |row| {
                row.get(0)
            })?;
        let prefix = format!("SP-{local_date}-");
        let max_sequence: i64 = connection.query_row(
            "SELECT COALESCE(MAX(CAST(substr(purchase_number, ?2) AS INTEGER)), 0)
             FROM purchases WHERE purchase_number LIKE ?1",
            params![format!("{prefix}%"), (prefix.len() + 1) as i64],
            |row| row.get(0),
        )?;
        let next = max_sequence
            .checked_add(1)
            .ok_or_else(|| AppError::invalid_state("The daily purchase sequence is exhausted."))?;
        Ok(format!("{prefix}{next:04}"))
    }
}

fn map_purchase(row: &rusqlite::Row<'_>) -> rusqlite::Result<Purchase> {
    Ok(Purchase {
        id: row.get(0)?,
        purchase_number: row.get(1)?,
        supplier_id: row.get(2)?,
        supplier_name: row.get(3)?,
        total_amount: row.get(4)?,
        paid_amount: row.get(5)?,
        remaining_amount: row.get(6)?,
        payment_status: row.get(7)?,
        notes: row.get(8)?,
        created_at: row.get(9)?,
    })
}
