use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    error::AppError,
    models::{OutstandingSale, Sale, SaleCancellation, SaleItem, SalePayment},
};

const SALE_SELECT: &str = "
    SELECT s.id, s.sale_number, s.customer_id, c.name AS customer_name, c.phone AS customer_phone,
           s.total_amount,
           CASE WHEN EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id) THEN 0 ELSE
             COALESCE((SELECT SUM(pa.amount - COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0)) FROM payment_allocations pa WHERE pa.sale_id = s.id), 0) END AS paid_amount,
           CASE WHEN EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id) THEN 0 ELSE
             s.total_amount - COALESCE((SELECT SUM(pa.amount - COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0)) FROM payment_allocations pa WHERE pa.sale_id = s.id), 0) END AS remaining_amount,
           CASE
               WHEN EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id) THEN 'cancelled'
               WHEN COALESCE((SELECT SUM(pa.amount - COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0)) FROM payment_allocations pa WHERE pa.sale_id = s.id), 0) = 0 THEN 'unpaid'
               WHEN COALESCE((SELECT SUM(pa.amount - COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0)) FROM payment_allocations pa WHERE pa.sale_id = s.id), 0) < s.total_amount THEN 'partially_paid'
               ELSE 'fully_paid'
           END AS payment_status,
           s.notes, s.created_at, s.voided_at
    FROM sales s
    LEFT JOIN customers c ON c.id = s.customer_id
";

pub struct SaleRepository;

impl SaleRepository {
    pub fn list(
        connection: &Connection,
        search: &str,
        status: &str,
    ) -> Result<Vec<Sale>, AppError> {
        let pattern = format!("%{search}%");
        let mut statement = connection.prepare(&format!(
            "WITH sales_with_balance AS ({SALE_SELECT})
             SELECT * FROM sales_with_balance
             WHERE (sale_number LIKE ?2 ESCAPE '\\' OR COALESCE(customer_name, '') LIKE ?2 ESCAPE '\\')
               AND (?1 = 'all' OR (?1='cancelled' AND payment_status='cancelled')
                 OR (payment_status!='cancelled' AND ((?1 = 'unpaid' AND paid_amount = 0)
                 OR (?1 = 'partially_paid' AND paid_amount > 0 AND paid_amount < total_amount)
                 OR (?1 = 'fully_paid' AND paid_amount >= total_amount))))
             ORDER BY created_at DESC, id DESC",
        ))?;
        let rows = statement.query_map(params![status, pattern], map_sale)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get(connection: &Connection, id: i64) -> Result<Option<Sale>, AppError> {
        connection
            .query_row(
                &format!("WITH sales_with_balance AS ({SALE_SELECT}) SELECT * FROM sales_with_balance WHERE id = ?1"),
                [id],
                map_sale,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn insert(
        connection: &Connection,
        sale_number: &str,
        customer_id: Option<i64>,
        total_amount: i64,
        notes: Option<&str>,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO sales (sale_number, customer_id, total_amount, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![sale_number, customer_id, total_amount, notes],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn insert_item(
        connection: &Connection,
        sale_id: i64,
        product_id: i64,
        product_name: &str,
        quantity: i64,
        unit_price: i64,
        purchase_unit_cost: i64,
        subtotal: i64,
    ) -> Result<i64, AppError> {
        let cost_milli_dzd = purchase_unit_cost
            .checked_mul(quantity)
            .and_then(|value| value.checked_mul(1_000))
            .ok_or_else(|| {
                AppError::validation("Sale item cost is outside the supported range.")
            })?;
        connection.execute(
            "INSERT INTO sale_items (sale_id, product_id, product_name, unit_price, purchase_unit_cost, quantity, subtotal,
             product_type_snapshot, origin_snapshot, sale_unit, sale_unit_quantity, base_quantity,
             conversion_factor, configured_unit_price, cost_milli_dzd)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7,
               COALESCE((SELECT product_type FROM products WHERE id=?2), 'standard'),
               (SELECT origin FROM products WHERE id=?2), 'unit', ?6, ?6, 1, ?4, ?8)",
            params![
                sale_id,
                product_id,
                product_name,
                unit_price,
                purchase_unit_cost,
                quantity,
                subtotal,
                cost_milli_dzd,
            ],
        )?;
        Ok(connection.last_insert_rowid())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_special_item(
        connection: &Connection,
        sale_id: i64,
        product_id: i64,
        product_name: &str,
        display_quantity: i64,
        unit_price: i64,
        purchase_unit_cost: i64,
        subtotal: i64,
        product_type: &str,
        origin: Option<&str>,
        sale_unit: &str,
        base_quantity: i64,
        conversion_factor: i64,
        cost_milli_dzd: i64,
        configured_unit_price: i64,
        override_reason: Option<&str>,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO sale_items (sale_id, product_id, product_name, unit_price, purchase_unit_cost, quantity, subtotal,
             product_type_snapshot, origin_snapshot, sale_unit, sale_unit_quantity, base_quantity,
             conversion_factor, configured_unit_price, override_reason, cost_milli_dzd)
             VALUES (?1, ?2, ?3, ?5, ?6, ?4, ?7, ?8, ?9, ?10, ?4, ?11, ?12, ?13, ?14, ?15)",
            params![sale_id, product_id, product_name, display_quantity, unit_price, purchase_unit_cost,
                subtotal, product_type, origin, sale_unit, base_quantity, conversion_factor,
                configured_unit_price, override_reason, cost_milli_dzd],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn list_items(connection: &Connection, sale_id: i64) -> Result<Vec<SaleItem>, AppError> {
        let mut statement = connection.prepare(
            "SELECT id, sale_id, product_id, product_name, quantity, unit_price, purchase_unit_cost, subtotal,
                    product_type_snapshot, origin_snapshot, sale_unit, sale_unit_quantity, base_quantity,
                    conversion_factor, configured_unit_price, override_reason, cost_milli_dzd
             FROM sale_items
             WHERE sale_id = ?1
             ORDER BY id",
        )?;
        let rows = statement.query_map([sale_id], |row| {
            Ok(SaleItem {
                id: row.get(0)?,
                sale_id: row.get(1)?,
                product_id: row.get(2)?,
                product_name: row.get(3)?,
                quantity: row.get(4)?,
                unit_price: row.get(5)?,
                purchase_unit_cost: row.get(6)?,
                subtotal: row.get(7)?,
                product_type_snapshot: row.get(8)?,
                origin_snapshot: row.get(9)?,
                sale_unit: row.get(10)?,
                sale_unit_quantity: row.get(11)?,
                base_quantity: row.get(12)?,
                conversion_factor: row.get(13)?,
                configured_unit_price: row.get(14)?,
                override_reason: row.get(15)?,
                cost_milli_dzd: row.get(16)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn cancellation(
        connection: &Connection,
        sale_id: i64,
    ) -> Result<Option<SaleCancellation>, AppError> {
        connection.query_row("SELECT id, reason, cancelled_at, refunded_amount, cancelled_debt FROM sale_cancellations WHERE sale_id=?1", [sale_id], |r| Ok(SaleCancellation { id:r.get(0)?, reason:r.get(1)?, cancelled_at:r.get(2)?, refunded_amount:r.get(3)?, cancelled_debt:r.get(4)? })).optional().map_err(Into::into)
    }

    pub fn list_payments(
        connection: &Connection,
        sale_id: i64,
    ) -> Result<Vec<SalePayment>, AppError> {
        let mut statement = connection.prepare(
            "SELECT p.id, p.customer_id, p.amount, p.payment_method, p.payment_date, p.notes, p.created_at,
                    pa.amount AS allocated_amount
             FROM payments p
             JOIN payment_allocations pa ON pa.payment_id = p.id
             WHERE pa.sale_id = ?1
             ORDER BY p.id",
        )?;
        let rows = statement.query_map([sale_id], |row| {
            Ok(SalePayment {
                id: row.get(0)?,
                customer_id: row.get(1)?,
                amount: row.get(2)?,
                payment_method: row.get(3)?,
                payment_date: row.get(4)?,
                notes: row.get(5)?,
                created_at: row.get(6)?,
                allocated_amount: row.get(7)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn next_sale_number(connection: &Connection) -> Result<String, AppError> {
        let local_date: String =
            connection.query_row("SELECT strftime('%Y%m%d', 'now', 'localtime')", [], |row| {
                row.get(0)
            })?;
        let prefix = format!("SD-{local_date}-");
        let max_sequence: i64 = connection.query_row(
            "SELECT COALESCE(MAX(CAST(substr(sale_number, ?2) AS INTEGER)), 0)
             FROM sales
             WHERE sale_number LIKE ?1",
            params![format!("{prefix}%"), (prefix.len() + 1) as i64],
            |row| row.get(0),
        )?;
        let next_sequence = max_sequence
            .checked_add(1)
            .ok_or_else(|| AppError::invalid_state("The daily sale sequence is exhausted."))?;
        Ok(format!("{prefix}{next_sequence:04}"))
    }

    pub fn list_outstanding_for_customer(
        connection: &Connection,
        customer_id: i64,
    ) -> Result<Vec<OutstandingSale>, AppError> {
        let mut statement = connection.prepare(
            "SELECT s.id, s.sale_number, s.total_amount,
                    COALESCE((SELECT SUM(pa.amount - COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0)) FROM payment_allocations pa WHERE pa.sale_id = s.id), 0) AS paid_amount,
                    s.total_amount - COALESCE((SELECT SUM(pa.amount - COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0)) FROM payment_allocations pa WHERE pa.sale_id = s.id), 0) AS remaining_amount,
                    s.created_at
             FROM sales s
             WHERE s.customer_id = ?1 AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id)
               AND s.total_amount > COALESCE((SELECT SUM(pa.amount - COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0)) FROM payment_allocations pa WHERE pa.sale_id = s.id), 0)
             ORDER BY s.created_at ASC, s.id ASC",
        )?;
        let rows = statement.query_map([customer_id], |row| {
            Ok(OutstandingSale {
                id: row.get(0)?,
                sale_number: row.get(1)?,
                total_amount: row.get(2)?,
                paid_amount: row.get(3)?,
                remaining_amount: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }
}

fn map_sale(row: &rusqlite::Row<'_>) -> rusqlite::Result<Sale> {
    Ok(Sale {
        id: row.get("id")?,
        sale_number: row.get("sale_number")?,
        customer_id: row.get("customer_id")?,
        customer_name: row.get("customer_name")?,
        customer_phone: row.get("customer_phone")?,
        total_amount: row.get("total_amount")?,
        paid_amount: row.get("paid_amount")?,
        remaining_amount: row.get("remaining_amount")?,
        payment_status: row.get("payment_status")?,
        notes: row.get("notes")?,
        created_at: row.get("created_at")?,
        voided_at: row.get("voided_at")?,
    })
}
