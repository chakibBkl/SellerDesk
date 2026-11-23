use std::collections::BTreeMap;

use crate::{
    database::Database,
    error::AppError,
    models::{Sale, SaleDetail, SaleInput, SaleItemInput},
    repositories::{
        CustomerRepository, PaymentRepository, ProductRepository, SaleRepository,
        StockMovementRepository,
    },
};

pub struct SaleService;

impl SaleService {
    pub fn list(
        database: &Database,
        search: String,
        status: String,
    ) -> Result<Vec<Sale>, AppError> {
        validate_status(&status)?;
        SaleRepository::list(&database.connection, search.trim(), &status)
    }

    pub fn get(database: &Database, id: i64) -> Result<SaleDetail, AppError> {
        validate_id(id)?;
        let sale = SaleRepository::get(&database.connection, id)?
            .ok_or_else(|| AppError::not_found("Sale"))?;
        let items = SaleRepository::list_items(&database.connection, id)?;
        let payments = SaleRepository::list_payments(&database.connection, id)?;
        Ok(SaleDetail {
            sale,
            items,
            payments,
        })
    }

    pub fn create(database: &mut Database, input: SaleInput) -> Result<SaleDetail, AppError> {
        let sale_id = database.transaction(|transaction| {
            if let Some(customer_id) = input.customer_id {
                validate_id(customer_id)?;
                let customer = CustomerRepository::get(transaction, customer_id)?
                    .ok_or_else(|| AppError::not_found("Customer"))?;
                if customer.archived_at.is_some() {
                    return Err(AppError::validation(
                        "Archived customers cannot be used for new sales.",
                    ));
                }
            }
            if input.items.is_empty() {
                return Err(AppError::validation(
                    "A sale must contain at least one item.",
                ));
            }
            if input.initial_payment < 0 {
                return Err(AppError::validation(
                    "Initial payment must be zero or a positive whole DZD amount.",
                ));
            }

            let notes = clean_optional(input.notes);
            let mut prepared_items = Vec::new();
            let mut stock_needed: BTreeMap<i64, i64> = BTreeMap::new();
            let mut total_amount: i64 = 0;

            for item in input.items {
                let line = prepare_item(transaction, item)?;
                total_amount = total_amount.checked_add(line.subtotal).ok_or_else(|| {
                    AppError::validation("The sale total is outside the supported range.")
                })?;
                let needed = stock_needed.entry(line.product_id).or_insert(0);
                *needed = needed.checked_add(line.quantity).ok_or_else(|| {
                    AppError::validation("The sold quantity is outside the supported range.")
                })?;
                prepared_items.push(line);
            }

            if total_amount <= 0 {
                return Err(AppError::validation("The sale total must be positive."));
            }
            if input.customer_id.is_none() && input.initial_payment > total_amount {
                return Err(AppError::validation(
                    "A walk-in payment cannot exceed the sale total.",
                ));
            }

            for (product_id, quantity) in &stock_needed {
                let product = ProductRepository::get(transaction, *product_id)?
                    .ok_or_else(|| AppError::not_found("Product"))?;
                if *quantity > product.stock_quantity {
                    return Err(AppError::validation(format!(
                        "Insufficient stock for {}.",
                        product.name
                    )));
                }
            }

            let sale_number = SaleRepository::next_sale_number(transaction)?;
            let sale_id = SaleRepository::insert(
                transaction,
                &sale_number,
                input.customer_id,
                total_amount,
                notes.as_deref(),
            )?;

            for line in &prepared_items {
                SaleRepository::insert_item(
                    transaction,
                    sale_id,
                    line.product_id,
                    &line.product_name,
                    line.quantity,
                    line.unit_price,
                    line.purchase_unit_cost,
                    line.subtotal,
                )?;
            }

            for (product_id, quantity) in &stock_needed {
                let product = ProductRepository::get(transaction, *product_id)?
                    .ok_or_else(|| AppError::not_found("Product"))?;
                let new_stock = product
                    .stock_quantity
                    .checked_sub(*quantity)
                    .ok_or_else(|| AppError::validation("Stock cannot become negative."))?;
                StockMovementRepository::insert(
                    transaction,
                    *product_id,
                    "sale",
                    *quantity,
                    Some(product.purchase_price),
                    Some(sale_id),
                    Some("sale"),
                    "Sale",
                    None,
                )?;
                ProductRepository::set_stock_quantity(transaction, *product_id, new_stock)?;
            }

            if input.initial_payment > 0 {
                let payment_id = PaymentRepository::insert(
                    transaction,
                    input.customer_id,
                    input.initial_payment,
                    "cash",
                    None,
                )?;
                let allocated_amount = input.initial_payment.min(total_amount);
                if allocated_amount > 0 {
                    PaymentRepository::insert_allocation(
                        transaction,
                        payment_id,
                        sale_id,
                        allocated_amount,
                    )?;
                }
            }

            Ok(sale_id)
        })?;

        Self::get(database, sale_id)
    }
}

struct PreparedItem {
    product_id: i64,
    product_name: String,
    quantity: i64,
    unit_price: i64,
    purchase_unit_cost: i64,
    subtotal: i64,
}

fn prepare_item(
    connection: &rusqlite::Connection,
    item: SaleItemInput,
) -> Result<PreparedItem, AppError> {
    validate_id(item.product_id)?;
    if item.quantity <= 0 {
        return Err(AppError::validation(
            "Sale item quantity must be a positive whole quantity.",
        ));
    }
    let product = ProductRepository::get(connection, item.product_id)?
        .ok_or_else(|| AppError::not_found("Product"))?;
    if !product.is_active {
        return Err(AppError::validation("Archived products cannot be sold."));
    }
    if product.price <= 0 {
        return Err(AppError::validation(
            "The product selling price must be positive.",
        ));
    }
    let subtotal = product.price.checked_mul(item.quantity).ok_or_else(|| {
        AppError::validation("The sale line total is outside the supported range.")
    })?;
    Ok(PreparedItem {
        product_id: product.id,
        product_name: product.name,
        quantity: item.quantity,
        unit_price: product.price,
        purchase_unit_cost: product.purchase_price,
        subtotal,
    })
}

fn validate_status(status: &str) -> Result<(), AppError> {
    if matches!(status, "all" | "unpaid" | "partially_paid" | "fully_paid") {
        Ok(())
    } else {
        Err(AppError::validation(
            "Sale payment status filter is invalid.",
        ))
    }
}

fn validate_id(id: i64) -> Result<(), AppError> {
    if id > 0 {
        Ok(())
    } else {
        Err(AppError::validation("ID must be positive."))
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
        models::{CustomerInput, ProductCreateInput, ProductInput, SaleInput, SaleItemInput},
        services::{CustomerService, ProductService, SaleService},
    };

    fn create_product(
        database: &mut Database,
        name: &str,
        price: i64,
        purchase_price: i64,
        stock: i64,
    ) -> crate::models::Product {
        ProductService::create(
            database,
            ProductCreateInput {
                name: name.into(),
                description: None,
                price,
                purchase_price,
                initial_stock: stock,
                min_stock_threshold: 0,
            },
        )
        .expect("product creates")
    }

    fn create_customer(database: &mut Database, name: &str) -> crate::models::Customer {
        CustomerService::create(
            database,
            CustomerInput {
                name: name.into(),
                phone: None,
                address: None,
                notes: None,
            },
        )
        .expect("customer creates")
    }

    fn item(product_id: i64, quantity: i64) -> SaleItemInput {
        SaleItemInput {
            product_id,
            quantity,
        }
    }

    fn sale_input(
        customer_id: Option<i64>,
        items: Vec<SaleItemInput>,
        initial_payment: i64,
    ) -> SaleInput {
        SaleInput {
            customer_id,
            items,
            initial_payment,
            notes: None,
        }
    }

    fn sale_count(database: &Database) -> i64 {
        database
            .connection
            .query_row("SELECT COUNT(*) FROM sales", [], |row| row.get(0))
            .expect("sale count")
    }

    fn stock_movement_count(database: &Database, product_id: i64, movement_type: &str) -> i64 {
        database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM stock_movements WHERE product_id = ?1 AND movement_type = ?2",
                rusqlite::params![product_id, movement_type],
                |row| row.get(0),
            )
            .expect("movement count")
    }

    #[test]
    fn creates_sale_with_multiple_products_snapshots_and_stock_movements() {
        let mut database = Database::in_memory().expect("database initializes");
        let first = create_product(&mut database, "Rice", 100, 60, 10);
        let second = create_product(&mut database, "Oil", 250, 150, 5);

        let detail = SaleService::create(
            &mut database,
            sale_input(None, vec![item(first.id, 2), item(second.id, 1)], 0),
        )
        .expect("sale creates");

        assert!(detail.sale.sale_number.starts_with("SD-"));
        assert_eq!(detail.sale.customer_id, None);
        assert_eq!(detail.sale.total_amount, 450);
        assert_eq!(detail.sale.paid_amount, 0);
        assert_eq!(detail.sale.remaining_amount, 450);
        assert_eq!(detail.sale.payment_status, "unpaid");
        assert_eq!(detail.items.len(), 2);
        assert!(detail.payments.is_empty());
        assert_eq!(detail.items[0].product_name, "Rice");
        assert_eq!(detail.items[0].unit_price, 100);
        assert_eq!(detail.items[0].purchase_unit_cost, 60);
        assert_eq!(detail.items[0].subtotal, 200);

        assert_eq!(
            ProductService::get(&database, first.id)
                .expect("first product")
                .stock_quantity,
            8
        );
        assert_eq!(
            ProductService::get(&database, second.id)
                .expect("second product")
                .stock_quantity,
            4
        );
        assert_eq!(stock_movement_count(&database, first.id, "sale"), 1);
        assert_eq!(stock_movement_count(&database, second.id, "sale"), 1);
    }

    #[test]
    fn repeated_product_lines_are_preserved_and_stock_is_aggregated() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Repeated", 75, 40, 10);

        let detail = SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 2), item(product.id, 3)], 0),
        )
        .expect("sale creates");

        assert_eq!(detail.items.len(), 2);
        assert_eq!(detail.sale.total_amount, 375);
        assert_eq!(
            ProductService::get(&database, product.id)
                .expect("product")
                .stock_quantity,
            5
        );
        let sold_quantity: i64 = database
            .connection
            .query_row(
                "SELECT SUM(quantity_change) FROM stock_movements WHERE product_id = ?1 AND movement_type = 'sale'",
                [product.id],
                |row| row.get(0),
            )
            .expect("sold quantity");
        assert_eq!(sold_quantity, 5);
        assert_eq!(stock_movement_count(&database, product.id, "sale"), 1);
    }

    #[test]
    fn supports_unpaid_partial_and_full_sales_with_derived_statuses() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Status product", 100, 50, 10);
        let customer = create_customer(&mut database, "Status customer");

        let unpaid = SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 0),
        )
        .expect("unpaid sale");
        let partial = SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 40),
        )
        .expect("partial sale");
        let full = SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 100),
        )
        .expect("full sale");

        assert_eq!(unpaid.sale.payment_status, "unpaid");
        assert_eq!(unpaid.sale.remaining_amount, 100);
        assert_eq!(partial.sale.payment_status, "partially_paid");
        assert_eq!(partial.sale.paid_amount, 40);
        assert_eq!(partial.sale.remaining_amount, 60);
        assert_eq!(full.sale.payment_status, "fully_paid");
        assert_eq!(full.sale.paid_amount, 100);
        assert_eq!(full.sale.remaining_amount, 0);
        assert_eq!(partial.payments.len(), 1);
        assert_eq!(partial.payments[0].customer_id, Some(customer.id));
        assert_eq!(partial.payments[0].allocated_amount, 40);

        assert_eq!(
            SaleService::list(&database, String::new(), "all".into())
                .expect("all sales")
                .len(),
            3
        );
        assert_eq!(
            SaleService::list(&database, String::new(), "unpaid".into())
                .expect("unpaid sales")
                .len(),
            1
        );
        assert_eq!(
            SaleService::list(&database, String::new(), "partially_paid".into())
                .expect("partial sales")
                .len(),
            1
        );
        assert_eq!(
            SaleService::list(&database, String::new(), "fully_paid".into())
                .expect("full sales")
                .len(),
            1
        );
        assert_eq!(
            SaleService::list(&database, "Status customer".into(), "all".into())
                .expect("customer search")
                .len(),
            3
        );
    }

    #[test]
    fn walk_in_payment_is_linked_only_to_its_sale() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Walk-in", 100, 40, 5);

        let detail = SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 2)], 200),
        )
        .expect("walk-in sale");

        assert_eq!(detail.sale.customer_id, None);
        assert_eq!(detail.sale.payment_status, "fully_paid");
        assert_eq!(detail.payments.len(), 1);
        assert_eq!(detail.payments[0].customer_id, None);
        assert_eq!(detail.payments[0].amount, 200);
        assert_eq!(detail.payments[0].allocated_amount, 200);
        let (payment_id, sale_id): (i64, i64) = database
            .connection
            .query_row(
                "SELECT payment_id, sale_id FROM payment_allocations",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("allocation");
        assert_eq!(payment_id, detail.payments[0].id);
        assert_eq!(sale_id, detail.sale.id);
    }

    #[test]
    fn named_customer_overpayment_becomes_unallocated_credit() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Credit", 100, 50, 5);
        let customer = create_customer(&mut database, "Credit customer");

        let detail = SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 3)], 400),
        )
        .expect("sale with credit");

        assert_eq!(detail.sale.payment_status, "fully_paid");
        assert_eq!(detail.sale.paid_amount, 300);
        assert_eq!(detail.sale.remaining_amount, 0);
        assert_eq!(detail.payments[0].amount, 400);
        assert_eq!(detail.payments[0].allocated_amount, 300);
        let unallocated: i64 = database
            .connection
            .query_row(
                "SELECT p.amount - pa.amount FROM payments p JOIN payment_allocations pa ON pa.payment_id = p.id",
                [],
                |row| row.get(0),
            )
            .expect("unallocated");
        assert_eq!(unallocated, 100);
    }

    #[test]
    fn rejects_walk_in_overpayment_without_writing_anything() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "No credit", 100, 50, 5);

        let error = SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 1)], 150),
        )
        .unwrap_err();
        assert_eq!(error.code, "INVALID_INPUT");
        assert_eq!(sale_count(&database), 0);
        assert_eq!(stock_movement_count(&database, product.id, "sale"), 0);
        assert_eq!(
            ProductService::get(&database, product.id)
                .expect("product")
                .stock_quantity,
            5
        );
    }

    #[test]
    fn rejects_insufficient_stock_and_archived_products() {
        let mut database = Database::in_memory().expect("database initializes");
        let low = create_product(&mut database, "Low stock", 100, 50, 2);
        let archived = create_product(&mut database, "Archived", 100, 50, 5);
        ProductService::set_active(&mut database, archived.id, false).expect("archive");

        assert_eq!(
            SaleService::create(&mut database, sale_input(None, vec![item(low.id, 3)], 0))
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        assert_eq!(
            SaleService::create(
                &mut database,
                sale_input(None, vec![item(archived.id, 1)], 0)
            )
            .unwrap_err()
            .code,
            "INVALID_INPUT"
        );
        assert_eq!(sale_count(&database), 0);
        assert_eq!(
            ProductService::get(&database, low.id)
                .expect("low stock product")
                .stock_quantity,
            2
        );
        assert_eq!(
            ProductService::get(&database, archived.id)
                .expect("archived product")
                .stock_quantity,
            5
        );
    }

    #[test]
    fn rejects_archived_customers_and_empty_sales() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Customer guard", 100, 50, 5);
        let customer = create_customer(&mut database, "Archived customer");
        CustomerService::set_archived(&mut database, customer.id, true).expect("archive customer");

        assert_eq!(
            SaleService::create(
                &mut database,
                sale_input(Some(customer.id), vec![item(product.id, 1)], 0)
            )
            .unwrap_err()
            .code,
            "INVALID_INPUT"
        );
        assert_eq!(
            SaleService::create(&mut database, sale_input(None, vec![], 0))
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        assert_eq!(
            SaleService::create(
                &mut database,
                sale_input(None, vec![item(product.id, 0)], 0)
            )
            .unwrap_err()
            .code,
            "INVALID_INPUT"
        );
        assert_eq!(sale_count(&database), 0);
    }

    #[test]
    fn historical_snapshots_do_not_change_when_product_prices_change() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Snapshot", 100, 60, 10);
        let detail = SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 2)], 0),
        )
        .expect("sale creates");

        ProductService::update(
            &mut database,
            product.id,
            ProductInput {
                name: "Snapshot changed".into(),
                description: None,
                price: 999,
                purchase_price: 1,
                min_stock_threshold: 0,
            },
        )
        .expect("product update");

        let reloaded = SaleService::get(&database, detail.sale.id).expect("sale detail");
        assert_eq!(reloaded.items[0].product_name, "Snapshot");
        assert_eq!(reloaded.items[0].unit_price, 100);
        assert_eq!(reloaded.items[0].purchase_unit_cost, 60);
        assert_eq!(reloaded.items[0].subtotal, 200);
        assert_eq!(
            reloaded.items[0].quantity
                * (reloaded.items[0].unit_price - reloaded.items[0].purchase_unit_cost),
            80
        );
    }

    #[test]
    fn sale_numbers_use_local_date_and_daily_sequence_including_beyond_9999() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Numbered", 100, 50, 10);
        let first = SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 1)], 0),
        )
        .expect("first sale");
        let second = SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 1)], 0),
        )
        .expect("second sale");
        let local_date: String = database
            .connection
            .query_row("SELECT strftime('%Y%m%d', 'now', 'localtime')", [], |row| {
                row.get(0)
            })
            .expect("local date");
        let prefix = format!("SD-{local_date}-");
        assert_eq!(first.sale.sale_number, format!("{prefix}0001"));
        assert_eq!(second.sale.sale_number, format!("{prefix}0002"));

        database
            .connection
            .execute(
                "INSERT INTO sales (sale_number, total_amount, created_at) VALUES (?1, 1, '2026-01-01T00:00:00Z')",
                [format!("{prefix}9999")],
            )
            .expect("existing high sequence");
        let after_9999 = SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 1)], 0),
        )
        .expect("sale after 9999");
        assert_eq!(after_9999.sale.sale_number, format!("{prefix}10000"));
    }

    #[test]
    fn stock_movement_failure_rolls_back_sale_items_and_stock() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Rollback", 100, 50, 5);
        database
            .connection
            .execute_batch(
                "CREATE TRIGGER test_fail_sale_movement
                 BEFORE INSERT ON stock_movements
                 WHEN NEW.movement_type = 'sale'
                 BEGIN
                     SELECT RAISE(ABORT, 'forced sale movement failure');
                 END;",
            )
            .expect("failure trigger");

        let error = SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 2)], 100),
        )
        .unwrap_err();
        assert_eq!(error.code, "DATABASE_ERROR");
        assert_eq!(sale_count(&database), 0);
        let item_count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM sale_items", [], |row| row.get(0))
            .expect("item count");
        assert_eq!(item_count, 0);
        let payment_count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM payments", [], |row| row.get(0))
            .expect("payment count");
        assert_eq!(payment_count, 0);
        assert_eq!(
            ProductService::get(&database, product.id)
                .expect("product")
                .stock_quantity,
            5
        );
        assert_eq!(stock_movement_count(&database, product.id, "sale"), 0);
    }

    #[test]
    fn posted_sales_payments_and_items_are_immutable() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Immutable", 100, 50, 5);
        let detail = SaleService::create(
            &mut database,
            sale_input(None, vec![item(product.id, 1)], 100),
        )
        .expect("sale creates");
        let sale_id = detail.sale.id;
        let item_id = detail.items[0].id;
        let payment_id = detail.payments[0].id;
        let allocation_id: i64 = database
            .connection
            .query_row("SELECT id FROM payment_allocations", [], |row| row.get(0))
            .expect("allocation id");

        assert!(
            database
                .connection
                .execute("UPDATE sales SET total_amount = 1 WHERE id = ?1", [sale_id])
                .is_err()
        );
        assert!(
            database
                .connection
                .execute("DELETE FROM sales WHERE id = ?1", [sale_id])
                .is_err()
        );
        assert!(
            database
                .connection
                .execute(
                    "UPDATE sale_items SET quantity = 9 WHERE id = ?1",
                    [item_id]
                )
                .is_err()
        );
        assert!(
            database
                .connection
                .execute("DELETE FROM sale_items WHERE id = ?1", [item_id])
                .is_err()
        );
        assert!(
            database
                .connection
                .execute("UPDATE payments SET amount = 1 WHERE id = ?1", [payment_id])
                .is_err()
        );
        assert!(
            database
                .connection
                .execute("DELETE FROM payments WHERE id = ?1", [payment_id])
                .is_err()
        );
        assert!(
            database
                .connection
                .execute(
                    "UPDATE payment_allocations SET amount = 1 WHERE id = ?1",
                    [allocation_id],
                )
                .is_err()
        );
        assert!(
            database
                .connection
                .execute(
                    "DELETE FROM payment_allocations WHERE id = ?1",
                    [allocation_id]
                )
                .is_err()
        );
    }
}
