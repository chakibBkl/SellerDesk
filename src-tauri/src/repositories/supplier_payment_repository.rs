use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    error::AppError,
    models::{SupplierPayment, SupplierPaymentAllocationDetail},
};

pub struct SupplierPaymentRepository;

impl SupplierPaymentRepository {
    pub fn insert(
        connection: &Connection,
        supplier_id: i64,
        amount: i64,
        payment_method: &str,
        notes: Option<&str>,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO supplier_payments (supplier_id, amount, payment_method, payment_date, notes, created_at)
             VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![supplier_id, amount, payment_method, notes],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn insert_allocation(
        connection: &Connection,
        supplier_payment_id: i64,
        purchase_id: i64,
        amount: i64,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO purchase_payment_allocations (supplier_payment_id, purchase_id, amount)
             VALUES (?1, ?2, ?3)",
            params![supplier_payment_id, purchase_id, amount],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn get(
        connection: &Connection,
        payment_id: i64,
    ) -> Result<Option<SupplierPayment>, AppError> {
        let header = connection
            .query_row(
                "SELECT id, amount, payment_method, payment_date, notes, created_at
                 FROM supplier_payments WHERE id = ?1",
                [payment_id],
                map_payment_header,
            )
            .optional()?;
        header
            .map(|header| load_allocations(connection, header))
            .transpose()
    }

    pub fn list_by_supplier(
        connection: &Connection,
        supplier_id: i64,
    ) -> Result<Vec<SupplierPayment>, AppError> {
        let mut statement = connection.prepare(
            "SELECT id, amount, payment_method, payment_date, notes, created_at
             FROM supplier_payments WHERE supplier_id = ?1 ORDER BY payment_date DESC, id DESC",
        )?;
        let rows = statement.query_map([supplier_id], map_payment_header)?;
        let headers = rows.collect::<Result<Vec<_>, _>>()?;
        headers
            .into_iter()
            .map(|header| load_allocations(connection, header))
            .collect()
    }

    pub fn list_for_purchase(
        connection: &Connection,
        purchase_id: i64,
    ) -> Result<Vec<SupplierPayment>, AppError> {
        let mut statement = connection.prepare(
            "SELECT DISTINCT sp.id, sp.amount, sp.payment_method, sp.payment_date, sp.notes, sp.created_at
             FROM supplier_payments sp
             JOIN purchase_payment_allocations a ON a.supplier_payment_id = sp.id
             WHERE a.purchase_id = ?1 ORDER BY sp.payment_date, sp.id",
        )?;
        let rows = statement.query_map([purchase_id], map_payment_header)?;
        let headers = rows.collect::<Result<Vec<_>, _>>()?;
        headers
            .into_iter()
            .map(|header| load_allocations(connection, header))
            .collect()
    }

    pub fn list_unallocated_for_supplier(
        connection: &Connection,
        supplier_id: i64,
    ) -> Result<Vec<SupplierPayment>, AppError> {
        Self::list_by_supplier(connection, supplier_id).map(|mut payments| {
            payments.sort_by_key(|payment| payment.id);
            payments
                .into_iter()
                .filter(|payment| payment.unallocated_amount > 0)
                .collect()
        })
    }
}

fn load_allocations(
    connection: &Connection,
    mut payment: SupplierPayment,
) -> Result<SupplierPayment, AppError> {
    let mut statement = connection.prepare(
        "SELECT MIN(a.id), a.purchase_id, p.purchase_number, SUM(a.amount),
                SUM(COALESCE((SELECT SUM(r.amount) FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id), 0)) AS reversed_amount,
                SUM(a.amount - COALESCE((SELECT SUM(r.amount) FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id), 0)) AS active_amount
         FROM purchase_payment_allocations a
         JOIN purchases p ON p.id = a.purchase_id
         WHERE a.supplier_payment_id = ?1
         GROUP BY a.purchase_id, p.purchase_number
         HAVING SUM(a.amount) > 0
         ORDER BY MIN(a.id)",
    )?;
    let rows = statement.query_map([payment.id], |row| {
        Ok(SupplierPaymentAllocationDetail {
            id: row.get(0)?,
            purchase_id: row.get(1)?,
            purchase_number: row.get(2)?,
            amount: row.get(3)?,
            reversed_amount: row.get(4)?,
        })
    })?;
    payment.allocations = rows.collect::<Result<Vec<_>, _>>()?.into_iter().collect();
    payment.allocated_amount = payment
        .allocations
        .iter()
        .try_fold(0_i64, |total, allocation| {
            total.checked_add(allocation.amount.checked_sub(allocation.reversed_amount)?)
        })
        .ok_or_else(|| {
            AppError::invalid_state("Supplier payment allocations exceed the supported range.")
        })?;
    payment.unallocated_amount = payment
        .amount
        .checked_sub(payment.allocated_amount)
        .ok_or_else(|| {
            AppError::invalid_state("Supplier payment allocations exceed the payment amount.")
        })?;
    Ok(payment)
}

fn map_payment_header(row: &rusqlite::Row<'_>) -> rusqlite::Result<SupplierPayment> {
    Ok(SupplierPayment {
        id: row.get(0)?,
        amount: row.get(1)?,
        payment_method: row.get(2)?,
        payment_date: row.get(3)?,
        notes: row.get(4)?,
        created_at: row.get(5)?,
        allocated_amount: 0,
        unallocated_amount: row.get(1)?,
        allocations: Vec::new(),
    })
}
