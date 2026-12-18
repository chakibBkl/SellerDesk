use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::{error::AppError, models::FlexyManualTransaction};

pub struct FlexyRepository;

impl FlexyRepository {
    pub fn insert(
        tx: &Transaction<'_>,
        amount_dzd: i64,
        profit_dzd: i64,
        total_collected_dzd: i64,
    ) -> Result<FlexyManualTransaction, AppError> {
        tx.execute(
            "INSERT INTO flexy_manual_transactions (amount_dzd, profit_dzd, total_collected_dzd, created_at)
             VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![amount_dzd, profit_dzd, total_collected_dzd],
        )?;
        Self::get(tx, tx.last_insert_rowid())?.ok_or_else(|| {
            AppError::invalid_state("The recorded Flexy transaction could not be reloaded.")
        })
    }

    pub fn get(
        connection: &Connection,
        id: i64,
    ) -> Result<Option<FlexyManualTransaction>, AppError> {
        connection
            .query_row(
                "SELECT id, amount_dzd, profit_dzd, total_collected_dzd, created_at
                 FROM flexy_manual_transactions WHERE id = ?1",
                [id],
                map_transaction,
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn list(
        connection: &Connection,
        start: &str,
        end: &str,
    ) -> Result<Vec<FlexyManualTransaction>, AppError> {
        let range = super::date_range::local_day_range("created_at");
        let mut statement = connection.prepare(&format!(
            "SELECT id, amount_dzd, profit_dzd, total_collected_dzd, created_at
             FROM flexy_manual_transactions WHERE {range} ORDER BY created_at DESC, id DESC"
        ))?;
        let rows = statement.query_map(params![start, end], map_transaction)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }
}

fn map_transaction(row: &rusqlite::Row<'_>) -> rusqlite::Result<FlexyManualTransaction> {
    Ok(FlexyManualTransaction {
        id: row.get(0)?,
        amount_dzd: row.get(1)?,
        profit_dzd: row.get(2)?,
        total_collected_dzd: row.get(3)?,
        created_at: row.get(4)?,
    })
}
