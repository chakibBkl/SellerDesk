use crate::{
    database::Database,
    error::AppError,
    models::{StockAlert, StockMovement, StockReconciliation},
    repositories::{ProductRepository, StockMovementRepository},
    services::management_security_service::insert_management_audit,
};

pub struct StockService;

impl StockService {
    pub fn increase(
        database: &mut Database,
        product_id: i64,
        quantity: i64,
        reason: String,
    ) -> Result<StockMovement, AppError> {
        Self::adjust(database, product_id, quantity, reason, Direction::Increase)
    }

    pub fn decrease(
        database: &mut Database,
        product_id: i64,
        quantity: i64,
        reason: String,
    ) -> Result<StockMovement, AppError> {
        Self::adjust(database, product_id, quantity, reason, Direction::Decrease)
    }

    pub fn list_movements(
        database: &Database,
        product_id: i64,
    ) -> Result<Vec<StockMovement>, AppError> {
        validate_id(product_id)?;
        StockMovementRepository::list_by_product(&database.connection, product_id)
    }

    pub fn list_alerts(database: &Database) -> Result<Vec<StockAlert>, AppError> {
        StockMovementRepository::list_alerts(&database.connection)
    }

    pub fn reconcile(
        database: &Database,
        product_id: i64,
    ) -> Result<StockReconciliation, AppError> {
        validate_id(product_id)?;
        let product = ProductRepository::get(&database.connection, product_id)?
            .ok_or_else(|| AppError::not_found("Product"))?;
        let expected_quantity =
            StockMovementRepository::expected_quantity(&database.connection, product_id)?;
        Ok(StockReconciliation {
            product_id,
            expected_quantity,
            cached_quantity: product.stock_quantity,
            matches: expected_quantity == product.stock_quantity,
        })
    }

    fn adjust(
        database: &mut Database,
        product_id: i64,
        quantity: i64,
        reason: String,
        direction: Direction,
    ) -> Result<StockMovement, AppError> {
        validate_id(product_id)?;
        if quantity <= 0 {
            return Err(AppError::validation(
                "Stock adjustment quantity must be a positive whole quantity.",
            ));
        }
        let reason = reason.trim().to_owned();
        if reason.is_empty() {
            return Err(AppError::validation(
                "A reason is required for manual stock adjustments.",
            ));
        }

        let movement_id = database.transaction(|transaction| {
            let product = ProductRepository::get(transaction, product_id)?
                .ok_or_else(|| AppError::not_found("Product"))?;
            let movement_type = match direction {
                Direction::Increase => "manual_increase",
                Direction::Decrease => "manual_decrease",
            };
            let new_quantity = match direction {
                Direction::Increase => product.stock_quantity.checked_add(quantity),
                Direction::Decrease => {
                    if quantity > product.stock_quantity {
                        return Err(AppError::validation("Stock cannot become negative."));
                    }
                    product.stock_quantity.checked_sub(quantity)
                }
            }
            .ok_or_else(|| AppError::validation("Stock quantity is out of range."))?;

            let movement_id = StockMovementRepository::insert(
                transaction,
                product_id,
                movement_type,
                quantity,
                Some(product.purchase_price),
                None,
                None,
                &reason,
                None,
            )?;
            ProductRepository::set_stock_quantity(transaction, product_id, new_quantity)?;
            insert_management_audit(transaction,"adjust_stock","stock_movement",Some(movement_id),Some(serde_json::json!({"stockQuantity":product.stock_quantity})),Some(serde_json::json!({"stockQuantity":new_quantity,"quantityChange":quantity,"movementType":movement_type})),Some(&reason))?;
            Ok(movement_id)
        })?;

        StockMovementRepository::get(&database.connection, movement_id)?
            .ok_or_else(|| AppError::invalid_state("Stock movement could not be reloaded."))
    }
}

#[derive(Clone, Copy)]
enum Direction {
    Increase,
    Decrease,
}

fn validate_id(id: i64) -> Result<(), AppError> {
    if id > 0 {
        Ok(())
    } else {
        Err(AppError::validation("Product ID must be positive."))
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        database::Database,
        error::AppError,
        models::ProductCreateInput,
        repositories::{ProductRepository, StockMovementRepository},
        services::{ProductService, StockService},
    };

    fn create_product(
        database: &mut Database,
        initial_stock: i64,
        min_stock_threshold: i64,
    ) -> crate::models::Product {
        ProductService::create(
            database,
            ProductCreateInput {
                name: "Stock product".into(),
                description: None,
                price: 200,
                purchase_price: 120,
                initial_stock,
                min_stock_threshold,
            },
        )
        .expect("product creates")
    }

    fn movement_count(database: &Database, product_id: i64) -> i64 {
        database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM stock_movements WHERE product_id = ?1",
                [product_id],
                |row| row.get(0),
            )
            .expect("movement count")
    }

    #[test]
    fn manual_increase_and_decrease_update_ledger_and_cached_balance() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, 5, 2);

        let increased =
            StockService::increase(&mut database, product.id, 7, "Delivery received".into())
                .expect("increase");
        assert_eq!(increased.movement_type, "manual_increase");
        assert_eq!(increased.quantity_change, 7);
        assert_eq!(increased.reason, "Delivery received");
        assert_eq!(
            ProductService::get(&database, product.id)
                .expect("product")
                .stock_quantity,
            12
        );

        let decreased =
            StockService::decrease(&mut database, product.id, 4, "Damaged items".into())
                .expect("decrease");
        assert_eq!(decreased.movement_type, "manual_decrease");
        assert_eq!(decreased.quantity_change, 4);
        assert_eq!(
            ProductService::get(&database, product.id)
                .expect("product")
                .stock_quantity,
            8
        );
        assert_eq!(movement_count(&database, product.id), 3);
    }

    #[test]
    fn manual_adjustments_require_a_reason() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, 5, 2);

        assert_eq!(
            StockService::increase(&mut database, product.id, 1, "   ".into())
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        assert_eq!(
            StockService::decrease(&mut database, product.id, 1, String::new())
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        assert_eq!(movement_count(&database, product.id), 1);
        assert_eq!(
            ProductService::get(&database, product.id)
                .expect("product")
                .stock_quantity,
            5
        );
    }

    #[test]
    fn negative_stock_is_rejected_without_creating_a_movement() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, 3, 1);

        assert_eq!(
            StockService::decrease(&mut database, product.id, 4, "Too much".into())
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        assert_eq!(movement_count(&database, product.id), 1);
        assert_eq!(
            ProductService::get(&database, product.id)
                .expect("product")
                .stock_quantity,
            3
        );

        assert!(
            StockMovementRepository::insert(
                &database.connection,
                product.id,
                "manual_decrease",
                4,
                None,
                None,
                None,
                "Database guard",
                None,
            )
            .is_err()
        );
    }

    #[test]
    fn append_only_ledger_rejects_updates_and_deletes() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, 5, 2);
        let movement_id: i64 = database
            .connection
            .query_row(
                "SELECT id FROM stock_movements WHERE product_id = ?1",
                [product.id],
                |row| row.get(0),
            )
            .expect("movement id");

        assert!(
            database
                .connection
                .execute(
                    "UPDATE stock_movements SET quantity_change = 99 WHERE id = ?1",
                    [movement_id],
                )
                .is_err()
        );
        assert!(
            database
                .connection
                .execute("DELETE FROM stock_movements WHERE id = ?1", [movement_id])
                .is_err()
        );
        assert_eq!(movement_count(&database, product.id), 1);
    }

    #[test]
    fn reconciliation_detects_matching_and_mismatching_balances() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, 6, 2);
        StockService::decrease(&mut database, product.id, 2, "Sold outside app".into())
            .expect("decrease");

        let matching = StockService::reconcile(&database, product.id).expect("reconcile");
        assert!(matching.matches);
        assert_eq!(matching.expected_quantity, 4);
        assert_eq!(matching.cached_quantity, 4);

        ProductRepository::set_stock_quantity(&database.connection, product.id, 9)
            .expect("tamper cached balance");
        let mismatching = StockService::reconcile(&database, product.id).expect("reconcile");
        assert!(!mismatching.matches);
        assert_eq!(mismatching.expected_quantity, 4);
        assert_eq!(mismatching.cached_quantity, 9);
    }

    #[test]
    fn stock_alerts_classify_out_of_stock_low_stock_and_normal() {
        let mut database = Database::in_memory().expect("database initializes");
        let out = create_product(&mut database, 0, 2);
        let low = create_product(&mut database, 1, 2);
        let normal = create_product(&mut database, 5, 2);

        let alerts = StockService::list_alerts(&database).expect("alerts");
        assert_eq!(alerts.len(), 2);
        let out_alert = alerts
            .iter()
            .find(|alert| alert.product_id == out.id)
            .expect("out alert");
        let low_alert = alerts
            .iter()
            .find(|alert| alert.product_id == low.id)
            .expect("low alert");
        assert_eq!(out_alert.status, "out_of_stock");
        assert_eq!(low_alert.status, "low_stock");
        assert!(alerts.iter().all(|alert| alert.product_id != normal.id));
    }

    #[test]
    fn archived_products_keep_stock_and_allow_manual_decrease() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, 5, 2);
        ProductService::set_active(&mut database, product.id, false).expect("archive");
        assert_eq!(movement_count(&database, product.id), 1);

        StockService::decrease(
            &mut database,
            product.id,
            2,
            "Disposed after archive".into(),
        )
        .expect("archived decrease");
        let archived = ProductService::get(&database, product.id).expect("product");
        assert!(!archived.is_active);
        assert_eq!(archived.stock_quantity, 3);
        assert_eq!(movement_count(&database, product.id), 2);
    }

    #[test]
    fn database_guards_reject_negative_stock_and_empty_manual_reasons() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, 5, 2);

        assert!(
            database
                .connection
                .execute(
                    "UPDATE products SET stock_quantity = -1 WHERE id = ?1",
                    [product.id],
                )
                .is_err()
        );
        assert!(
            StockMovementRepository::insert(
                &database.connection,
                product.id,
                "manual_increase",
                1,
                None,
                None,
                None,
                "   ",
                None,
            )
            .is_err()
        );
        assert_eq!(movement_count(&database, product.id), 1);
    }

    #[test]
    fn failed_stock_transaction_rolls_back_ledger_and_balance() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, 5, 2);

        let result: Result<(), AppError> = database.transaction(|transaction| {
            StockMovementRepository::insert(
                transaction,
                product.id,
                "manual_increase",
                4,
                None,
                None,
                None,
                "Forced rollback",
                None,
            )?;
            ProductRepository::set_stock_quantity(transaction, product.id, 9)?;
            Err(AppError::validation("forced failure"))
        });

        assert!(result.is_err());
        assert_eq!(movement_count(&database, product.id), 1);
        assert_eq!(
            ProductService::get(&database, product.id)
                .expect("product")
                .stock_quantity,
            5
        );
    }
}
