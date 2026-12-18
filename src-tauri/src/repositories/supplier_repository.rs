use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    error::AppError,
    models::{Supplier, SupplierFinancialSummary, SupplierListItem},
};

const SUPPLIER_COLUMNS: &str =
    "id, name, phone, address, notes, created_at, updated_at, archived_at";

const SUMMARY_SELECT: &str = "
    SELECT s.id, s.name, s.phone, s.archived_at,
           COALESCE((SELECT SUM(p.total_amount) FROM purchases p
                     WHERE p.supplier_id = s.id
                       AND NOT EXISTS (SELECT 1 FROM purchase_cancellations pc WHERE pc.purchase_id = p.id)), 0) AS total_purchases,
           COALESCE((SELECT SUM(sp.amount) FROM supplier_payments sp WHERE sp.supplier_id = s.id), 0) AS total_payments,
           COALESCE((SELECT SUM(a.amount - COALESCE((SELECT SUM(r.amount)
                         FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id), 0))
                     FROM purchase_payment_allocations a
                     JOIN supplier_payments sp ON sp.id = a.supplier_payment_id
                     JOIN purchases p ON p.id = a.purchase_id
                     WHERE sp.supplier_id = s.id AND p.supplier_id = s.id
                       AND NOT EXISTS (SELECT 1 FROM purchase_cancellations pc WHERE pc.purchase_id = p.id)), 0) AS total_allocated,
           COALESCE((SELECT SUM(CASE WHEN p.total_amount - COALESCE((SELECT SUM(a.amount - COALESCE((
                         SELECT SUM(r.amount) FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id
                     ), 0)) FROM purchase_payment_allocations a WHERE a.purchase_id = p.id), 0) > 0
                     THEN p.total_amount - COALESCE((SELECT SUM(a.amount - COALESCE((
                         SELECT SUM(r.amount) FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id
                     ), 0)) FROM purchase_payment_allocations a WHERE a.purchase_id = p.id), 0) ELSE 0 END)
                     FROM purchases p WHERE p.supplier_id = s.id
                       AND NOT EXISTS (SELECT 1 FROM purchase_cancellations pc WHERE pc.purchase_id = p.id)), 0) AS remaining_purchase_balance,
           (SELECT COUNT(*) FROM purchases p WHERE p.supplier_id = s.id
               AND NOT EXISTS (SELECT 1 FROM purchase_cancellations pc WHERE pc.purchase_id = p.id)) AS purchase_count,
           (SELECT COUNT(*) FROM supplier_payments sp WHERE sp.supplier_id = s.id) AS payment_count
    FROM suppliers s";

pub struct SupplierRepository;

impl SupplierRepository {
    pub fn list(
        connection: &Connection,
        search: &str,
        status: &str,
    ) -> Result<Vec<Supplier>, AppError> {
        let pattern = format!("%{search}%");
        let mut statement = connection.prepare(&format!(
            "SELECT {SUPPLIER_COLUMNS} FROM suppliers
             WHERE (?1 = 'all' OR (?1 = 'active' AND archived_at IS NULL) OR (?1 = 'archived' AND archived_at IS NOT NULL))
               AND (name LIKE ?2 ESCAPE '\\' OR COALESCE(phone, '') LIKE ?2 ESCAPE '\\')
             ORDER BY name COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map(params![status, pattern], map_supplier)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn list_with_summary(
        connection: &Connection,
        search: &str,
        status: &str,
    ) -> Result<Vec<SupplierListItem>, AppError> {
        let pattern = format!("%{search}%");
        let mut statement = connection.prepare(&format!(
            "WITH summary AS ({SUMMARY_SELECT})
             SELECT * FROM summary
             WHERE (?1 = 'all' OR (?1 = 'active' AND archived_at IS NULL) OR (?1 = 'archived' AND archived_at IS NOT NULL))
               AND (name LIKE ?2 ESCAPE '\\' OR COALESCE(phone, '') LIKE ?2 ESCAPE '\\')
             ORDER BY name COLLATE NOCASE, id"
        ))?;
        let rows = statement.query_map(params![status, pattern], map_supplier_list_item)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get(connection: &Connection, id: i64) -> Result<Option<Supplier>, AppError> {
        connection
            .query_row(
                &format!("SELECT {SUPPLIER_COLUMNS} FROM suppliers WHERE id = ?1"),
                [id],
                map_supplier,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn financial_summary(
        connection: &Connection,
        id: i64,
    ) -> Result<Option<SupplierFinancialSummary>, AppError> {
        connection
            .query_row(
                &format!("WITH summary AS ({SUMMARY_SELECT}) SELECT * FROM summary WHERE id = ?1"),
                [id],
                |row| {
                    let total_purchases: i64 = row.get(4)?;
                    let total_payments: i64 = row.get(5)?;
                    let total_allocated: i64 = row.get(6)?;
                    let remaining_purchase_balance: i64 = row.get(7)?;
                    let purchase_count: i64 = row.get(8)?;
                    let payment_count: i64 = row.get(9)?;
                    let net_balance = total_purchases.saturating_sub(total_payments);
                    let amount_due = net_balance.max(0);
                    let available_credit = net_balance.saturating_neg().max(0);
                    let unallocated_amount = total_payments.saturating_sub(total_allocated).max(0);
                    let payment_status =
                        payment_status(purchase_count, amount_due, total_allocated);
                    Ok(SupplierFinancialSummary {
                        total_purchases,
                        total_payments,
                        total_allocated,
                        unallocated_amount,
                        net_balance,
                        amount_due,
                        available_credit,
                        remaining_purchase_balance,
                        payment_status,
                        purchase_count,
                        payment_count,
                    })
                },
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
            "INSERT INTO suppliers (name, phone, address, notes, created_at, updated_at)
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
            "UPDATE suppliers SET name = ?1, phone = ?2, address = ?3, notes = ?4,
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
            "UPDATE suppliers SET archived_at = CASE WHEN ?1 THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') ELSE NULL END,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
            params![archived, id],
        )?;
        Ok(changed == 1)
    }
}

fn payment_status(purchase_count: i64, amount_due: i64, total_allocated: i64) -> String {
    if purchase_count == 0 {
        "no_purchases".into()
    } else if amount_due == 0 {
        "fully_paid".into()
    } else if total_allocated == 0 {
        "unpaid".into()
    } else {
        "partially_paid".into()
    }
}

fn map_supplier(row: &rusqlite::Row<'_>) -> rusqlite::Result<Supplier> {
    Ok(Supplier {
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

fn map_supplier_list_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<SupplierListItem> {
    let total_purchases: i64 = row.get(4)?;
    let total_payments: i64 = row.get(5)?;
    let amount_due = total_purchases.saturating_sub(total_payments).max(0);
    let available_credit = total_payments.saturating_sub(total_purchases).max(0);
    let remaining_purchase_balance = row.get(7)?;
    let purchase_count = row.get(8)?;
    Ok(SupplierListItem {
        id: row.get(0)?,
        name: row.get(1)?,
        phone: row.get(2)?,
        archived_at: row.get(3)?,
        total_purchases,
        total_payments,
        amount_due,
        available_credit,
        remaining_purchase_balance,
        purchase_count,
        payment_count: row.get(9)?,
        payment_status: payment_status(purchase_count, amount_due, row.get(6)?),
    })
}
