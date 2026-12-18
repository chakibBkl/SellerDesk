use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    error::AppError,
    models::{Customer, CustomerFinancialSummary, CustomerListItem},
};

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

    pub fn list_with_summary(
        connection: &Connection,
        search: &str,
        status: &str,
    ) -> Result<Vec<CustomerListItem>, AppError> {
        let pattern = format!("%{search}%");
        let mut statement = connection.prepare(
            "SELECT c.id, c.name, c.phone, c.address, c.archived_at,
                    COALESCE((SELECT SUM(s.total_amount) FROM sales s WHERE s.customer_id = c.id AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id)), 0) AS total_purchases,
                    COALESCE((SELECT SUM(p.amount) FROM payments p WHERE p.customer_id = c.id), 0) - COALESCE((SELECT SUM(r.amount) FROM cash_refunds r WHERE r.customer_id=c.id), 0) AS total_payments,
                    COALESCE((SELECT SUM(pa.amount - COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0)) FROM payment_allocations pa JOIN payments p2 ON pa.payment_id = p2.id WHERE p2.customer_id = c.id AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=pa.sale_id)), 0) AS total_allocated,
                    COALESCE((SELECT COUNT(*) FROM sales s WHERE s.customer_id = c.id AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id)), 0) AS purchase_count,
                    COALESCE((SELECT COUNT(*) FROM payments p WHERE p.customer_id = c.id), 0) AS payment_count
             FROM customers c
             WHERE (?1 = 'all' OR (?1 = 'active' AND c.archived_at IS NULL) OR (?1 = 'archived' AND c.archived_at IS NOT NULL))
               AND (c.name LIKE ?2 ESCAPE '\\' OR COALESCE(c.phone, '') LIKE ?2 ESCAPE '\\')
             ORDER BY c.name COLLATE NOCASE, c.id",
        )?;
        let rows = statement.query_map(params![status, pattern], map_customer_list_item)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn financial_summary(
        connection: &Connection,
        customer_id: i64,
    ) -> Result<CustomerFinancialSummary, AppError> {
        let row = connection.query_row(
            "SELECT
                    COALESCE((SELECT SUM(s.total_amount) FROM sales s WHERE s.customer_id = ?1 AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id)), 0) AS total_purchases,
                    COALESCE((SELECT SUM(p.amount) FROM payments p WHERE p.customer_id = ?1), 0) - COALESCE((SELECT SUM(r.amount) FROM cash_refunds r WHERE r.customer_id=?1), 0) AS total_payments,
                    COALESCE((SELECT SUM(pa.amount - COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0)) FROM payment_allocations pa JOIN payments p2 ON pa.payment_id = p2.id WHERE p2.customer_id = ?1 AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=pa.sale_id)), 0) AS total_allocated,
                    COALESCE((SELECT COUNT(*) FROM sales s WHERE s.customer_id = ?1 AND NOT EXISTS(SELECT 1 FROM sale_cancellations sc WHERE sc.sale_id=s.id)), 0) AS purchase_count,
                    COALESCE((SELECT COUNT(*) FROM payments p WHERE p.customer_id = ?1), 0) AS payment_count",
            [customer_id],
            |row| {
                let total_purchases: i64 = row.get(0)?;
                let total_payments: i64 = row.get(1)?;
                let total_allocated: i64 = row.get(2)?;
                let net_balance = total_purchases - total_payments;
                let amount_due = net_balance.max(0);
                let unallocated_amount = (total_payments - total_allocated).max(0);
                let available_credit = if net_balance < 0 {
                    unallocated_amount
                } else {
                    0
                };
                let remaining_debt = (total_purchases - total_allocated).max(0);
                let payment_status = if total_purchases == 0 {
                    "no_purchases".to_owned()
                } else if total_payments == 0 {
                    "unpaid".to_owned()
                } else if total_payments < total_purchases {
                    "partially_paid".to_owned()
                } else {
                    "fully_paid".to_owned()
                };
                Ok(CustomerFinancialSummary {
                    total_purchases,
                    total_payments,
                    total_allocated,
                    unallocated_amount,
                    net_balance,
                    amount_due,
                    available_credit,
                    remaining_debt,
                    payment_status,
                    purchase_count: row.get(3)?,
                    payment_count: row.get(4)?,
                })
            },
        )
        .map_err(|e| AppError::from(e))?;
        Ok(row)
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

fn map_customer_list_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<CustomerListItem> {
    let total_purchases: i64 = row.get(5)?;
    let total_payments: i64 = row.get(6)?;
    let total_allocated: i64 = row.get(7)?;
    let net_balance = total_purchases - total_payments;
    let amount_due = net_balance.max(0);
    let unallocated_amount = (total_payments - total_allocated).max(0);
    let available_credit = if net_balance < 0 {
        unallocated_amount
    } else {
        0
    };
    let payment_status = if total_purchases == 0 {
        "no_purchases".to_owned()
    } else if total_payments == 0 {
        "unpaid".to_owned()
    } else if total_payments < total_purchases {
        "partially_paid".to_owned()
    } else {
        "fully_paid".to_owned()
    };
    Ok(CustomerListItem {
        id: row.get(0)?,
        name: row.get(1)?,
        phone: row.get(2)?,
        address: row.get(3)?,
        archived_at: row.get(4)?,
        total_purchases,
        total_payments,
        total_allocated,
        unallocated_amount,
        amount_due,
        available_credit,
        payment_status,
    })
}
