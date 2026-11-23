use rusqlite::{Connection, OptionalExtension, params};

use crate::{
    error::AppError,
    models::{CustomerPayment, PaymentAllocationDetail},
};

pub struct PaymentRepository;

impl PaymentRepository {
    pub fn insert(
        connection: &Connection,
        customer_id: Option<i64>,
        amount: i64,
        payment_method: &str,
        notes: Option<&str>,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO payments (customer_id, amount, payment_method, payment_date, notes, created_at)
             VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?4, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![customer_id, amount, payment_method, notes],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn insert_allocation(
        connection: &Connection,
        payment_id: i64,
        sale_id: i64,
        amount: i64,
    ) -> Result<i64, AppError> {
        connection.execute(
            "INSERT INTO payment_allocations (payment_id, sale_id, amount) VALUES (?1, ?2, ?3)",
            params![payment_id, sale_id, amount],
        )?;
        Ok(connection.last_insert_rowid())
    }

    pub fn list_by_customer(
        connection: &Connection,
        customer_id: i64,
    ) -> Result<Vec<CustomerPayment>, AppError> {
        let mut statement = connection.prepare(
            "SELECT p.id, p.amount, p.payment_method, p.payment_date, p.notes, p.created_at,
                    COALESCE((SELECT SUM(pa.amount) FROM payment_allocations pa WHERE pa.payment_id = p.id), 0) AS allocated_amount
             FROM payments p
             WHERE p.customer_id = ?1
             ORDER BY p.payment_date DESC, p.id DESC",
        )?;
        let rows = statement.query_map([customer_id], |row| {
            let id: i64 = row.get(0)?;
            let amount: i64 = row.get(1)?;
            let allocated_amount: i64 = row.get(6)?;
            let allocations = PaymentRepository::allocations_for_payment(connection, id)?;
            Ok(CustomerPayment {
                id,
                amount,
                payment_method: row.get(2)?,
                payment_date: row.get(3)?,
                notes: row.get(4)?,
                created_at: row.get(5)?,
                allocated_amount,
                unallocated_amount: amount - allocated_amount,
                allocations,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError::from(e))
    }

    pub fn get_with_allocations(
        connection: &Connection,
        payment_id: i64,
    ) -> Result<Option<CustomerPayment>, AppError> {
        let row = connection.query_row(
            "SELECT p.id, p.customer_id, p.amount, p.payment_method, p.payment_date, p.notes, p.created_at,
                    COALESCE((SELECT SUM(pa.amount) FROM payment_allocations pa WHERE pa.payment_id = p.id), 0) AS allocated_amount
             FROM payments p
             WHERE p.id = ?1",
            [payment_id],
            |row| {
                let id: i64 = row.get(0)?;
                let amount: i64 = row.get(2)?;
                let allocated_amount: i64 = row.get(7)?;
                let allocations = PaymentRepository::allocations_for_payment(connection, id)?;
                Ok(CustomerPayment {
                    id,
                    amount,
                    payment_method: row.get(3)?,
                    payment_date: row.get(4)?,
                    notes: row.get(5)?,
                    created_at: row.get(6)?,
                    allocated_amount,
                    unallocated_amount: amount - allocated_amount,
                    allocations,
                })
            },
        )
        .optional()
        .map_err(|e| AppError::from(e))?;
        Ok(row)
    }

    fn allocations_for_payment(
        connection: &Connection,
        payment_id: i64,
    ) -> rusqlite::Result<Vec<PaymentAllocationDetail>> {
        let mut statement = connection.prepare(
            "SELECT pa.id, pa.sale_id, s.sale_number, pa.amount
             FROM payment_allocations pa
             JOIN sales s ON s.id = pa.sale_id
             WHERE pa.payment_id = ?1
             ORDER BY pa.id",
        )?;
        let rows = statement.query_map([payment_id], |row| {
            Ok(PaymentAllocationDetail {
                id: row.get(0)?,
                sale_id: row.get(1)?,
                sale_number: row.get(2)?,
                amount: row.get(3)?,
            })
        })?;
        rows.collect()
    }
}
