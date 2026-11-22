use crate::{
    database::Database,
    error::AppError,
    models::{Product, ProductInput},
    repositories::ProductRepository,
};

pub struct ProductService;

impl ProductService {
    pub fn list(
        database: &Database,
        search: String,
        status: String,
    ) -> Result<Vec<Product>, AppError> {
        let search = search.trim();
        validate_status(&status)?;
        ProductRepository::list(&database.connection, search, &status)
    }

    pub fn get(database: &Database, id: i64) -> Result<Product, AppError> {
        validate_id(id)?;
        ProductRepository::get(&database.connection, id)?
            .ok_or_else(|| AppError::not_found("Product"))
    }

    pub fn create(database: &mut Database, input: ProductInput) -> Result<Product, AppError> {
        let (name, description, price) = validate_input(input)?;
        let id = database.transaction(|transaction| {
            ProductRepository::insert(transaction, &name, description.as_deref(), price)
        })?;
        Self::get(database, id)
    }

    pub fn update(
        database: &mut Database,
        id: i64,
        input: ProductInput,
    ) -> Result<Product, AppError> {
        validate_id(id)?;
        let (name, description, price) = validate_input(input)?;
        let changed = database.transaction(|transaction| {
            ProductRepository::update(transaction, id, &name, description.as_deref(), price)
        })?;
        if !changed {
            return Err(AppError::not_found("Product"));
        }
        Self::get(database, id)
    }

    pub fn set_active(database: &mut Database, id: i64, active: bool) -> Result<Product, AppError> {
        validate_id(id)?;
        let changed = database
            .transaction(|transaction| ProductRepository::set_active(transaction, id, active))?;
        if !changed {
            return Err(AppError::not_found("Product"));
        }
        Self::get(database, id)
    }
}

fn validate_input(input: ProductInput) -> Result<(String, Option<String>, i64), AppError> {
    let name = input.name.trim().to_owned();
    if name.is_empty() {
        return Err(AppError::validation("Product name is required."));
    }
    if input.price <= 0 {
        return Err(AppError::validation(
            "Product price must be a positive whole DZD amount.",
        ));
    }
    Ok((name, clean_optional(input.description), input.price))
}

fn validate_status(status: &str) -> Result<(), AppError> {
    if matches!(status, "all" | "active" | "archived") {
        Ok(())
    } else {
        Err(AppError::validation("Product status filter is invalid."))
    }
}

fn validate_id(id: i64) -> Result<(), AppError> {
    if id > 0 {
        Ok(())
    } else {
        Err(AppError::validation("Product ID must be positive."))
    }
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value.and_then(|text| {
        let trimmed = text.trim().to_owned();
        (!trimmed.is_empty()).then_some(trimmed)
    })
}

#[cfg(test)]
mod tests {
    use crate::{database::Database, models::ProductInput, services::ProductService};

    fn input(name: &str, price: i64) -> ProductInput {
        ProductInput {
            name: name.to_owned(),
            description: None,
            price,
        }
    }

    #[test]
    fn product_create_edit_search_archive_and_reactivate_are_persistent() {
        let mut database = Database::in_memory().expect("database initializes");
        let created = ProductService::create(&mut database, input("  Widget  ", 125))
            .expect("product creates");
        assert_eq!(created.name, "Widget");
        assert!(created.is_active);

        let edited = ProductService::update(&mut database, created.id, input("Widget Plus", 250))
            .expect("product edits");
        assert_eq!(edited.price, 250);
        assert_eq!(edited.name, "Widget Plus");

        let found = ProductService::list(&database, "plus".into(), "active".into())
            .expect("search succeeds");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, created.id);

        let archived =
            ProductService::set_active(&mut database, created.id, false).expect("product archives");
        assert!(!archived.is_active);
        assert!(
            ProductService::list(&database, String::new(), "active".into())
                .expect("active list")
                .is_empty()
        );
        assert_eq!(
            ProductService::list(&database, String::new(), "archived".into())
                .expect("archived list")
                .len(),
            1
        );

        ProductService::set_active(&mut database, created.id, true).expect("reactivates");
        assert!(
            ProductService::get(&database, created.id)
                .expect("product remains stored")
                .is_active
        );
    }

    #[test]
    fn product_backend_rejects_empty_names_and_nonpositive_prices() {
        let mut database = Database::in_memory().expect("database initializes");
        assert_eq!(
            ProductService::create(&mut database, input("  ", 1))
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        assert_eq!(
            ProductService::create(&mut database, input("Widget", 0))
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        let count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM products", [], |row| row.get(0))
            .expect("count");
        assert_eq!(count, 0);
        assert!(database.connection.execute(
            "INSERT INTO products (name, price, is_active, created_at, updated_at) VALUES ('Invalid', 0, 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        ).is_err());
    }

    #[test]
    fn archived_product_record_is_retained() {
        let mut database = Database::in_memory().expect("database initializes");
        let product =
            ProductService::create(&mut database, input("Historical", 100)).expect("create");
        ProductService::set_active(&mut database, product.id, false).expect("archive");
        assert_eq!(
            ProductService::list(&database, "Historical".into(), "all".into())
                .expect("search")
                .len(),
            1
        );
    }

    #[test]
    fn archiving_product_preserves_historical_sale_item_snapshot() {
        let mut database = Database::in_memory().expect("database initializes");
        let product =
            ProductService::create(&mut database, input("Original label", 300)).expect("create");
        database
            .connection
            .execute(
                "INSERT INTO sales (sale_number, total_amount, created_at) VALUES ('SD-TEST-0002', 300, '2026-01-01T00:00:00Z')",
                [],
            )
            .expect("sale should be available for a historical item");
        database
            .connection
            .execute(
                "INSERT INTO sale_items (sale_id, product_id, product_name, unit_price, quantity, subtotal) VALUES (1, ?1, 'Original label', 300, 1, 300)",
                [product.id],
            )
            .expect("historical item should preserve its product reference and snapshot");

        ProductService::set_active(&mut database, product.id, false).expect("archive");

        let (product_id, snapshot_name, snapshot_price): (i64, String, i64) = database
            .connection
            .query_row(
                "SELECT product_id, product_name, unit_price FROM sale_items WHERE sale_id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("historical sale item remains readable");
        assert_eq!(product_id, product.id);
        assert_eq!(snapshot_name, "Original label");
        assert_eq!(snapshot_price, 300);
    }
}
