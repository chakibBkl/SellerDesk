use crate::{
    database::Database,
    error::AppError,
    models::{Product, ProductCreateInput, ProductInput},
    repositories::{ProductRepository, StockMovementRepository},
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

    pub fn create(database: &mut Database, input: ProductCreateInput) -> Result<Product, AppError> {
        let validated = validate_create_input(input)?;
        let id = database.transaction(|transaction| {
            let id = ProductRepository::insert(
                transaction,
                &validated.name,
                validated.description.as_deref(),
                validated.price,
                validated.purchase_price,
                validated.min_stock_threshold,
            )?;
            if validated.initial_stock > 0 {
                StockMovementRepository::insert(
                    transaction,
                    id,
                    "initial_stock",
                    validated.initial_stock,
                    Some(validated.purchase_price),
                    None,
                    None,
                    "Initial stock",
                    None,
                )?;
                ProductRepository::set_stock_quantity(transaction, id, validated.initial_stock)?;
            }
            Ok(id)
        })?;
        Self::get(database, id)
    }

    pub fn update(
        database: &mut Database,
        id: i64,
        input: ProductInput,
    ) -> Result<Product, AppError> {
        validate_id(id)?;
        let validated = validate_input(input)?;
        let changed = database.transaction(|transaction| {
            ProductRepository::update(
                transaction,
                id,
                &validated.name,
                validated.description.as_deref(),
                validated.price,
                validated.purchase_price,
                validated.min_stock_threshold,
            )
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

struct ValidatedProduct {
    name: String,
    description: Option<String>,
    price: i64,
    purchase_price: i64,
    min_stock_threshold: i64,
}

fn validate_input(input: ProductInput) -> Result<ValidatedProduct, AppError> {
    validate_product_fields(
        input.name,
        input.description,
        input.price,
        input.purchase_price,
        input.min_stock_threshold,
    )
}

fn validate_create_input(input: ProductCreateInput) -> Result<CreateProduct, AppError> {
    if input.initial_stock < 0 {
        return Err(AppError::validation(
            "Initial stock must be zero or a positive whole quantity.",
        ));
    }
    let product = validate_product_fields(
        input.name,
        input.description,
        input.price,
        input.purchase_price,
        input.min_stock_threshold,
    )?;
    Ok(CreateProduct {
        name: product.name,
        description: product.description,
        price: product.price,
        purchase_price: product.purchase_price,
        min_stock_threshold: product.min_stock_threshold,
        initial_stock: input.initial_stock,
    })
}

struct CreateProduct {
    name: String,
    description: Option<String>,
    price: i64,
    purchase_price: i64,
    min_stock_threshold: i64,
    initial_stock: i64,
}

fn validate_product_fields(
    name: String,
    description: Option<String>,
    price: i64,
    purchase_price: i64,
    min_stock_threshold: i64,
) -> Result<ValidatedProduct, AppError> {
    let name = name.trim().to_owned();
    if name.is_empty() {
        return Err(AppError::validation("Product name is required."));
    }
    if price <= 0 {
        return Err(AppError::validation(
            "Selling price must be a positive whole DZD amount.",
        ));
    }
    if purchase_price < 0 {
        return Err(AppError::validation(
            "Purchase price must be zero or a positive whole DZD amount.",
        ));
    }
    if min_stock_threshold < 0 {
        return Err(AppError::validation(
            "Minimum stock threshold must be zero or a positive whole quantity.",
        ));
    }
    Ok(ValidatedProduct {
        name,
        description: clean_optional(description),
        price,
        purchase_price,
        min_stock_threshold,
    })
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
    use crate::{
        database::Database,
        models::{ProductCreateInput, ProductInput},
        services::ProductService,
    };

    fn create_input(
        name: &str,
        price: i64,
        purchase_price: i64,
        initial_stock: i64,
        min_stock_threshold: i64,
    ) -> ProductCreateInput {
        ProductCreateInput {
            name: name.to_owned(),
            description: None,
            price,
            purchase_price,
            initial_stock,
            min_stock_threshold,
        }
    }

    fn input(name: &str, price: i64) -> ProductInput {
        ProductInput {
            name: name.to_owned(),
            description: None,
            price,
            purchase_price: 50,
            min_stock_threshold: 3,
        }
    }

    #[test]
    fn product_create_edit_search_archive_and_reactivate_are_persistent() {
        let mut database = Database::in_memory().expect("database initializes");
        let created =
            ProductService::create(&mut database, create_input("  Widget  ", 125, 80, 4, 2))
                .expect("product creates");
        assert_eq!(created.name, "Widget");
        assert_eq!(created.purchase_price, 80);
        assert_eq!(created.stock_quantity, 4);
        assert_eq!(created.min_stock_threshold, 2);
        assert_eq!(created.price - created.purchase_price, 45);
        assert!(created.is_active);

        let edited = ProductService::update(&mut database, created.id, input("Widget Plus", 250))
            .expect("product edits");
        assert_eq!(edited.price, 250);
        assert_eq!(edited.name, "Widget Plus");
        assert_eq!(edited.stock_quantity, 4);

        let found = ProductService::list(&database, "plus".into(), "active".into())
            .expect("search succeeds");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, created.id);

        let archived =
            ProductService::set_active(&mut database, created.id, false).expect("product archives");
        assert!(!archived.is_active);
        assert_eq!(archived.stock_quantity, 4);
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
    fn product_backend_rejects_invalid_names_prices_and_stock_values() {
        let mut database = Database::in_memory().expect("database initializes");
        assert_eq!(
            ProductService::create(&mut database, create_input("  ", 1, 0, 0, 0))
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        assert_eq!(
            ProductService::create(&mut database, create_input("Widget", 0, 0, 0, 0))
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        assert_eq!(
            ProductService::create(&mut database, create_input("Widget", 100, -1, 0, 0))
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        assert_eq!(
            ProductService::create(&mut database, create_input("Widget", 100, 10, -1, 0))
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        assert_eq!(
            ProductService::create(&mut database, create_input("Widget", 100, 10, 0, -1))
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
            "INSERT INTO products (name, price, purchase_price, stock_quantity, min_stock_threshold, is_active, created_at, updated_at) VALUES ('Invalid', 0, 0, 0, 0, 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        ).is_err());
        assert!(database.connection.execute(
            "INSERT INTO products (name, price, purchase_price, stock_quantity, min_stock_threshold, is_active, created_at, updated_at) VALUES ('Invalid', 100, -1, 0, 0, 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        ).is_err());
    }

    #[test]
    fn initial_stock_is_recorded_in_the_ledger_and_cached_balance() {
        let mut database = Database::in_memory().expect("database initializes");
        let product =
            ProductService::create(&mut database, create_input("Stocked", 100, 60, 12, 3))
                .expect("product creates");
        assert_eq!(product.stock_quantity, 12);

        let (movement_type, quantity, reason): (String, i64, String) = database
            .connection
            .query_row(
                "SELECT movement_type, quantity_change, reason FROM stock_movements WHERE product_id = ?1",
                [product.id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("initial movement exists");
        assert_eq!(movement_type, "initial_stock");
        assert_eq!(quantity, 12);
        assert_eq!(reason, "Initial stock");
    }

    #[test]
    fn zero_initial_stock_creates_no_movement() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = ProductService::create(&mut database, create_input("Empty", 100, 60, 0, 3))
            .expect("product creates");
        assert_eq!(product.stock_quantity, 0);
        let count: i64 = database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM stock_movements WHERE product_id = ?1",
                [product.id],
                |row| row.get(0),
            )
            .expect("count");
        assert_eq!(count, 0);
    }

    #[test]
    fn editing_product_information_does_not_change_stock_or_create_movements() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = ProductService::create(&mut database, create_input("Stocked", 100, 60, 9, 3))
            .expect("product creates");
        ProductService::update(&mut database, product.id, input("Renamed", 150))
            .expect("product edits");
        let stock: i64 = database
            .connection
            .query_row(
                "SELECT stock_quantity FROM products WHERE id = ?1",
                [product.id],
                |row| row.get(0),
            )
            .expect("stock");
        let movement_count: i64 = database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM stock_movements WHERE product_id = ?1",
                [product.id],
                |row| row.get(0),
            )
            .expect("movements");
        assert_eq!(stock, 9);
        assert_eq!(movement_count, 1);
    }

    #[test]
    fn archived_product_record_is_retained() {
        let mut database = Database::in_memory().expect("database initializes");
        let product =
            ProductService::create(&mut database, create_input("Historical", 100, 40, 5, 2))
                .expect("create");
        ProductService::set_active(&mut database, product.id, false).expect("archive");
        assert_eq!(
            ProductService::list(&database, "Historical".into(), "all".into())
                .expect("search")
                .len(),
            1
        );
        let archived = ProductService::get(&database, product.id).expect("retained");
        assert_eq!(archived.stock_quantity, 5);
    }

    #[test]
    fn archiving_product_preserves_historical_sale_item_snapshot() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = ProductService::create(
            &mut database,
            create_input("Original label", 300, 120, 2, 1),
        )
        .expect("create");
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
