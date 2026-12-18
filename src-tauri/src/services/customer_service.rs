use crate::{
    database::Database,
    error::AppError,
    models::{Customer, CustomerFinancialSummary, CustomerInput, CustomerListItem, PosCustomer},
    repositories::CustomerRepository,
};

pub struct CustomerService;

impl CustomerService {
    pub fn list_pos(database: &Database) -> Result<Vec<PosCustomer>, AppError> {
        CustomerRepository::list_with_summary(&database.connection, "", "active").map(|rows| {
            rows.into_iter()
                .map(|row| PosCustomer {
                    id: row.id,
                    name: row.name,
                    amount_due: row.amount_due,
                    available_credit: row.available_credit,
                })
                .collect()
        })
    }

    pub fn list(
        database: &Database,
        search: String,
        status: String,
    ) -> Result<Vec<Customer>, AppError> {
        let search = search.trim();
        validate_status(&status)?;
        CustomerRepository::list(&database.connection, search, &status)
    }

    pub fn list_with_summary(
        database: &Database,
        search: String,
        status: String,
    ) -> Result<Vec<CustomerListItem>, AppError> {
        let search = search.trim();
        validate_status(&status)?;
        CustomerRepository::list_with_summary(&database.connection, search, &status)
    }

    pub fn financial_summary(
        database: &Database,
        id: i64,
    ) -> Result<CustomerFinancialSummary, AppError> {
        validate_id(id)?;
        CustomerRepository::financial_summary(&database.connection, id)
    }

    pub fn get(database: &Database, id: i64) -> Result<Customer, AppError> {
        validate_id(id)?;
        CustomerRepository::get(&database.connection, id)?
            .ok_or_else(|| AppError::not_found("Customer"))
    }

    pub fn create(database: &mut Database, input: CustomerInput) -> Result<Customer, AppError> {
        let (name, phone, address, notes) = validate_input(input)?;
        let id = database.transaction(|transaction| {
            CustomerRepository::insert(
                transaction,
                &name,
                phone.as_deref(),
                address.as_deref(),
                notes.as_deref(),
            )
        })?;
        Self::get(database, id)
    }

    pub fn update(
        database: &mut Database,
        id: i64,
        input: CustomerInput,
    ) -> Result<Customer, AppError> {
        validate_id(id)?;
        let (name, phone, address, notes) = validate_input(input)?;
        let changed = database.transaction(|transaction| {
            CustomerRepository::update(
                transaction,
                id,
                &name,
                phone.as_deref(),
                address.as_deref(),
                notes.as_deref(),
            )
        })?;
        if !changed {
            return Err(AppError::not_found("Customer"));
        }
        Self::get(database, id)
    }

    pub fn set_archived(
        database: &mut Database,
        id: i64,
        archived: bool,
    ) -> Result<Customer, AppError> {
        validate_id(id)?;
        let changed = database.transaction(|transaction| {
            CustomerRepository::set_archived(transaction, id, archived)
        })?;
        if !changed {
            return Err(AppError::not_found("Customer"));
        }
        Self::get(database, id)
    }
}

fn validate_input(
    input: CustomerInput,
) -> Result<(String, Option<String>, Option<String>, Option<String>), AppError> {
    let name = input.name.trim().to_owned();
    if name.is_empty() {
        return Err(AppError::validation("Customer name is required."));
    }
    Ok((
        name,
        clean_optional(input.phone),
        clean_optional(input.address),
        clean_optional(input.notes),
    ))
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value.and_then(|text| {
        let trimmed = text.trim().to_owned();
        (!trimmed.is_empty()).then_some(trimmed)
    })
}

fn validate_status(status: &str) -> Result<(), AppError> {
    if matches!(status, "all" | "active" | "archived") {
        Ok(())
    } else {
        Err(AppError::validation("Customer status filter is invalid."))
    }
}

fn validate_id(id: i64) -> Result<(), AppError> {
    if id > 0 {
        Ok(())
    } else {
        Err(AppError::validation("Customer ID must be positive."))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use crate::{database::Database, models::CustomerInput, services::CustomerService};

    static NEXT_DB_ID: AtomicU64 = AtomicU64::new(0);

    fn input(name: &str) -> CustomerInput {
        CustomerInput {
            name: name.to_owned(),
            phone: Some("  ".into()),
            address: Some("  12 Main Street ".into()),
            notes: None,
        }
    }

    #[test]
    fn customer_create_edit_search_archive_and_reactivate_are_persistent() {
        let mut database = Database::in_memory().expect("database initializes");
        let created =
            CustomerService::create(&mut database, input("  Samir  ")).expect("customer creates");
        assert_eq!(created.name, "Samir");
        assert_eq!(created.phone, None);
        assert_eq!(created.address.as_deref(), Some("12 Main Street"));
        assert!(created.archived_at.is_none());

        let updated = CustomerService::update(
            &mut database,
            created.id,
            CustomerInput {
                name: "Samir B.".into(),
                phone: Some("0550 000 000".into()),
                address: None,
                notes: Some("VIP".into()),
            },
        )
        .expect("customer edits");
        assert_eq!(updated.name, "Samir B.");
        assert_eq!(updated.phone.as_deref(), Some("0550 000 000"));

        assert_eq!(
            CustomerService::list(&database, "0550".into(), "active".into())
                .expect("search")
                .len(),
            1
        );
        let archived =
            CustomerService::set_archived(&mut database, created.id, true).expect("archive");
        assert!(archived.archived_at.is_some());
        assert!(
            CustomerService::list(&database, String::new(), "active".into())
                .expect("active")
                .is_empty()
        );
        assert_eq!(
            CustomerService::list(&database, String::new(), "archived".into())
                .expect("archived")
                .len(),
            1
        );

        let reactivated =
            CustomerService::set_archived(&mut database, created.id, false).expect("reactivate");
        assert!(reactivated.archived_at.is_none());
        assert_eq!(
            CustomerService::get(&database, created.id)
                .expect("record remains")
                .name,
            "Samir B."
        );
    }

    #[test]
    fn customer_list_with_summary_returns_financial_totals() {
        let mut database = Database::in_memory().expect("database initializes");
        let customer =
            CustomerService::create(&mut database, input("Summary customer")).expect("create");
        let items = CustomerService::list_with_summary(&database, String::new(), "active".into())
            .expect("list with summary loads");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, customer.id);
        assert_eq!(items[0].total_purchases, 0);
        assert_eq!(items[0].payment_status, "no_purchases");

        let searched =
            CustomerService::list_with_summary(&database, "Summary".into(), "active".into())
                .expect("search with summary loads");
        assert_eq!(searched.len(), 1);
    }

    #[test]
    fn pos_customer_list_uses_ledger_due_and_credit_balances() {
        let mut database = Database::in_memory().expect("database initializes");
        let due = CustomerService::create(&mut database, input("Due customer"))
            .expect("create due customer");
        let credit = CustomerService::create(&mut database, input("Credit customer"))
            .expect("create credit customer");
        database.connection.execute(
            "INSERT INTO sales (sale_number,customer_id,total_amount,created_at) VALUES ('SD-POS-DUE',?1,200,'2026-01-01T00:00:00Z'),('SD-POS-CREDIT',?2,100,'2026-01-01T00:00:00Z')",
            rusqlite::params![due.id, credit.id],
        ).expect("sales insert");
        database.connection.execute(
            "INSERT INTO payments (customer_id,amount,payment_method,payment_date,created_at) VALUES (?1,50,'cash','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z'),(?2,150,'cash','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')",
            rusqlite::params![due.id, credit.id],
        ).expect("payments insert");
        let rows = CustomerService::list_pos(&database).expect("POS customers");
        let due = rows.iter().find(|row| row.id == due.id).expect("due row");
        assert_eq!((due.amount_due, due.available_credit), (150, 0));
        let credit = rows
            .iter()
            .find(|row| row.id == credit.id)
            .expect("credit row");
        assert_eq!((credit.amount_due, credit.available_credit), (0, 150));
    }

    #[test]
    fn customer_backend_rejects_empty_names_without_inserting() {
        let mut database = Database::in_memory().expect("database initializes");
        assert_eq!(
            CustomerService::create(&mut database, input("  "))
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        let count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM customers", [], |row| row.get(0))
            .expect("count");
        assert_eq!(count, 0);
        assert!(database.connection.execute(
            "INSERT INTO customers (name, created_at, updated_at) VALUES ('   ', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        ).is_err());
    }

    #[test]
    fn archiving_customer_preserves_historical_foreign_key_relationships() {
        let mut database = Database::in_memory().expect("database initializes");
        let customer =
            CustomerService::create(&mut database, input("Historical customer")).expect("create");
        database.connection.execute(
            "INSERT INTO sales (sale_number, customer_id, total_amount, created_at) VALUES ('SD-TEST-0001', ?1, 100, '2026-01-01T00:00:00Z')",
            [customer.id],
        ).expect("existing customer can be referenced");
        CustomerService::set_archived(&mut database, customer.id, true).expect("archive");
        let sale_customer_id: i64 = database
            .connection
            .query_row(
                "SELECT customer_id FROM sales WHERE sale_number = 'SD-TEST-0001'",
                [],
                |row| row.get(0),
            )
            .expect("historical reference remains");
        assert_eq!(sale_customer_id, customer.id);
    }

    #[test]
    fn phase_two_records_and_archive_status_survive_database_reopen() {
        let id = NEXT_DB_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "sellerdesk-phase2-{}-{id}.sqlite3",
            std::process::id()
        ));
        let (customer_id, product_id) = {
            let mut database = Database::open(&path).expect("database initializes");
            let customer = CustomerService::create(&mut database, input("Persistent customer"))
                .expect("customer creates");
            let product = crate::services::ProductService::create(
                &mut database,
                crate::models::ProductCreateInput {
                    name: "Persistent product".into(),
                    description: None,
                    price: 500,
                    purchase_price: 300,
                    initial_stock: 2,
                    min_stock_threshold: 1,
                },
            )
            .expect("product creates");
            CustomerService::set_archived(&mut database, customer.id, true)
                .expect("customer archives");
            crate::services::ProductService::set_active(&mut database, product.id, false)
                .expect("product archives");
            (customer.id, product.id)
        };

        let reopened = Database::open(&path).expect("database reopens");
        assert!(
            CustomerService::get(&reopened, customer_id)
                .expect("customer survives")
                .archived_at
                .is_some()
        );
        assert!(
            !crate::services::ProductService::get(&reopened, product_id)
                .expect("product survives")
                .is_active
        );
        drop(reopened);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }
}
