use std::collections::BTreeMap;

use crate::{
    database::Database,
    error::AppError,
    models::{Sale, SaleCancellationInput, SaleDetail, SaleInput, SaleItemInput, SpecialSaleInput},
    repositories::{
        CustomerRepository, PaymentRepository, ProductRepository, SaleRepository,
        StockMovementRepository,
    },
    services::{
        costing::average_cost_after_increase,
        management_security_service::{ManagementSecurityService, insert_management_audit},
        phase3_math::{
            allocate_inventory_cost_milli, nuts_line_total_dzd, tobacco_sale_cigarettes,
        },
    },
};

pub struct SaleService;

impl SaleService {
    pub fn create_special(
        database: &mut Database,
        input: SpecialSaleInput,
    ) -> Result<SaleDetail, AppError> {
        // Verify each actual tobacco price override against the current PIN before beginning the sale transaction.
        for item in &input.items {
            if let Some(override_price) = item.price_override {
                if override_price <= 0 {
                    return Err(AppError::validation("An override price must be positive."));
                }
                let reason = item.override_reason.as_deref().unwrap_or("").trim();
                if reason.is_empty() {
                    return Err(AppError::validation(
                        "A reason is required for a tobacco price override.",
                    ));
                }
                let pin = item.override_pin.as_deref().ok_or_else(|| {
                    AppError::validation(
                        "Verify the management PIN for each tobacco price override.",
                    )
                })?;
                ManagementSecurityService::verify_pin(database, pin)?;
            } else if item
                .override_reason
                .as_deref()
                .is_some_and(|reason| !reason.trim().is_empty())
            {
                return Err(AppError::validation(
                    "An override reason requires an override price.",
                ));
            }
        }
        let sale_id=database.transaction(|tx|{
            if let Some(customer_id)=input.customer_id {
                let customer=CustomerRepository::get(tx,customer_id)?.ok_or_else(||AppError::not_found("Customer"))?;
                if customer.archived_at.is_some(){return Err(AppError::validation("Archived customers cannot be used for new sales."));}
            }
            if input.items.is_empty(){return Err(AppError::validation("A sale must contain at least one item."));}
            if input.initial_payment<0{return Err(AppError::validation("Initial payment cannot be negative."));}
            let mut prepared=Vec::new(); let mut total=0_i64;
            let mut inventory:BTreeMap<i64,(crate::models::Product,i64,i64)>=BTreeMap::new();
            for item in &input.items {
                if item.quantity<=0{return Err(AppError::validation("Sale quantity must be positive."));}
                let product=ProductRepository::get(tx,item.product_id)?.ok_or_else(||AppError::not_found("Product"))?;
                if !product.is_active{return Err(AppError::validation("Archived products cannot be sold."));}
                if item.price_override.is_some() && product.product_type != "tobacco" { return Err(AppError::validation("PIN-authorized price overrides are only supported for tobacco checkout.")); }
                let (sale_unit,factor,configured_price)=match product.product_type.as_str(){
                    "standard"=>{if item.sale_unit.as_deref().unwrap_or("unit")!="unit" || item.price_override.is_some(){return Err(AppError::validation("Standard products use their configured price and unit in checkout."));}("unit".to_string(),1,product.price)}
                    "tobacco"=>match item.sale_unit.as_deref().unwrap_or("pack"){
                        "pack"=>("pack".into(),product.cigarettes_per_pack.ok_or_else(||AppError::invalid_state("Tobacco pack conversion is missing."))?,product.tobacco_pack_price.ok_or_else(||AppError::invalid_state("Tobacco pack price is missing."))?),
                        "cigarette"=>("cigarette".into(),1,product.tobacco_cigarette_price.ok_or_else(||AppError::invalid_state("Tobacco cigarette price is missing."))?),
                        "bundle"=>{let id=item.bundle_id.ok_or_else(||AppError::validation("Select a configured tobacco bundle."))?;let (count,price):(i64,i64)=tx.query_row("SELECT cigarette_quantity,selling_price FROM tobacco_bundles WHERE id=?1 AND product_id=?2 AND is_active=1",rusqlite::params![id,product.id],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|AppError::validation("Selected tobacco bundle is unavailable."))?;("bundle".into(),count,price)},
                        _=>return Err(AppError::validation("Tobacco sales must use a pack, cigarette or configured bundle.")),
                    },
                    "nuts"=>{if item.sale_unit.as_deref().unwrap_or("gram")!="gram"{return Err(AppError::validation("Nuts sale quantities must use whole grams."));}("gram".into(),1,product.nuts_selling_price_per_kg.ok_or_else(||AppError::invalid_state("Nuts selling price is missing."))?)}
                    _=>return Err(AppError::invalid_state("Product type is not supported.")),
                };
                let actual=item.price_override.unwrap_or(configured_price);
                if actual<=0{return Err(AppError::validation("Sale price must be positive."));}
                let base=if product.product_type=="tobacco"{tobacco_sale_cigarettes(item.quantity,factor)?}else{item.quantity};
                let subtotal=if product.product_type=="nuts"{nuts_line_total_dzd(actual,base)?}else{actual.checked_mul(item.quantity).ok_or_else(||AppError::validation("Sale line total exceeds supported range."))?};
                if !inventory.contains_key(&product.id) {
                    let value=if product.product_type=="standard" { product.purchase_price.checked_mul(product.stock_quantity).and_then(|v|v.checked_mul(1000)).ok_or_else(||AppError::validation("Inventory value exceeds supported range."))? } else { product.inventory_cost_milli_dzd };
                    inventory.insert(product.id,(product.clone(),product.stock_quantity,value));
                }
                let entry=inventory.get_mut(&product.id).ok_or_else(||AppError::invalid_state("Inventory state is missing."))?;
                if base>entry.1{return Err(AppError::validation(format!("Insufficient stock for {}.",product.name)));}
                let cost=if entry.1==0{0}else{allocate_inventory_cost_milli(entry.2,entry.1,base)?};
                entry.1-=base;entry.2=entry.2.checked_sub(cost).ok_or_else(||AppError::invalid_state("Inventory cost is insufficient for the sale."))?;
                total=total.checked_add(subtotal).ok_or_else(||AppError::validation("Sale total exceeds supported range."))?;
                let legacy_cost=if item.quantity==0{0}else{((cost+500)/(item.quantity*1000).max(1)).max(0)};
                prepared.push((product,sale_unit,item.quantity,base,factor,actual,configured_price,subtotal,cost,legacy_cost,item.override_reason.clone()));
            }
            if total<=0{return Err(AppError::validation("Sale total must be positive."));}
            if input.customer_id.is_none()&&input.initial_payment>total{return Err(AppError::validation("A walk-in payment cannot exceed the sale total."));}
            let number=SaleRepository::next_sale_number(tx)?;
            let sale_id=SaleRepository::insert(tx,&number,input.customer_id,total,clean_optional(input.notes.clone()).as_deref())?;
            let mut inserted_ids=Vec::new();
            for (product,unit,display,base,factor,actual,configured,subtotal,cost,legacy_cost,reason) in &prepared {
                let item_id=SaleRepository::insert_special_item(tx,sale_id,product.id,&product.name,*display,*actual,*legacy_cost,*subtotal,&product.product_type,product.origin.as_deref(),unit,*base,*factor,*cost,*configured,reason.as_deref())?;
                inserted_ids.push(item_id);
                if product.product_type=="standard" { StockMovementRepository::insert(tx,product.id,"sale",*base,Some(product.purchase_price),Some(sale_id),Some("sale"),"Sale",None)?; }
                else { StockMovementRepository::insert_with_cost(tx,product.id,"sale",*base,Some(*legacy_cost),cost.checked_neg().ok_or_else(||AppError::validation("Cost delta overflow."))?,Some(sale_id),Some("sale"),"Sale",None)?; }
            }
            for (product_id,(product,stock,cost)) in inventory {
                if product.product_type=="standard" {ProductRepository::set_stock_quantity(tx,product_id,stock)?;} else {ProductRepository::set_special_inventory(tx,product_id,stock,cost)?;}
            }
            for ((_product,unit,display,_base,_factor,actual,configured,subtotal,cost,_legacy_cost,reason),item_id) in prepared.iter().zip(inserted_ids.iter()) {
                if actual!=configured {
                    let before=serde_json::json!({"configuredPriceDzd":configured,"saleUnit":unit,"quantity":display});
                    let after=serde_json::json!({"configuredPriceDzd":configured,"chargedPriceDzd":actual,"subtotalDzd":subtotal,"costMilliDzd":cost,"saleUnit":unit,"quantity":display});
                    insert_management_audit(tx,"tobacco_price_override","sale_item",Some(*item_id),Some(before),Some(after),reason.as_deref())?;
                }
            }
            if input.initial_payment>0 {let payment=PaymentRepository::insert(tx,input.customer_id,input.initial_payment,"cash",None)?;PaymentRepository::insert_allocation(tx,payment,sale_id,input.initial_payment)?;}
            Ok(sale_id)
        })?;
        Self::get(database, sale_id)
    }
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
        let cancellation = SaleRepository::cancellation(&database.connection, id)?;
        Ok(SaleDetail {
            sale,
            items,
            payments,
            cancellation,
        })
    }

    pub fn cancel(
        database: &mut Database,
        id: i64,
        input: SaleCancellationInput,
    ) -> Result<SaleDetail, AppError> {
        validate_id(id)?;
        let reason = input.reason.trim().to_owned();
        if reason.is_empty() {
            return Err(AppError::validation("A cancellation reason is required."));
        }
        if input.cash_refunded_amount < 0 {
            return Err(AppError::validation("Cash refund cannot be negative."));
        }
        database.transaction(|tx| {
            let sale = SaleRepository::get(tx, id)?.ok_or_else(|| AppError::not_found("Sale"))?;
            if sale.payment_status == "cancelled" { return Err(AppError::validation("This sale has already been cancelled.")); }
            let mut stmt = tx.prepare("SELECT pa.id, pa.amount - COALESCE((SELECT SUM(ar.amount) FROM payment_allocation_reversals ar WHERE ar.allocation_id=pa.id),0) FROM payment_allocations pa WHERE pa.sale_id=?1")?;
            let rows = stmt.query_map([id], |r| Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?)))?;
            let allocations = rows.collect::<Result<Vec<_>,_>>()?;
            drop(stmt);
            let paid = allocations.iter().try_fold(0_i64, |sum, (_, amount)| sum.checked_add(*amount)).ok_or_else(|| AppError::validation("The paid amount is outside the supported range."))?;
            if input.cash_refunded_amount > paid {
                return Err(AppError::validation("Cash refund cannot exceed the amount paid."));
            }
            let debt = sale.total_amount.saturating_sub(paid).max(0);
            tx.execute("INSERT INTO sale_cancellations(sale_id,sale_number,reason,cancelled_at,refunded_amount,cancelled_debt) VALUES(?1,?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'),?4,?5)", rusqlite::params![id,sale.sale_number,reason,input.cash_refunded_amount,debt])?;
            let cancellation_id=tx.last_insert_rowid();
            for (allocation_id, amount) in allocations {
                if amount > 0 {
                    tx.execute("INSERT INTO payment_allocation_reversals(cancellation_id,allocation_id,amount,created_at) VALUES(?1,?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'))", rusqlite::params![cancellation_id,allocation_id,amount])?;
                }
            }
            tx.execute("INSERT INTO cash_refunds(cancellation_id,customer_id,amount,refund_method,created_at) VALUES(?1,?2,?3,'cash',strftime('%Y-%m-%dT%H:%M:%fZ','now'))", rusqlite::params![cancellation_id,sale.customer_id,input.cash_refunded_amount])?;

            let mut stmt=tx.prepare("SELECT product_id, SUM(base_quantity), SUM(COALESCE(cost_milli_dzd,purchase_unit_cost*quantity*1000)), MAX(purchase_unit_cost), MAX(product_type_snapshot) FROM sale_items WHERE sale_id=?1 AND product_id IS NOT NULL GROUP BY product_id")?;
            let rows=stmt.query_map([id],|r| Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?,r.get::<_,i64>(3)?,r.get::<_,String>(4)?)))?;
            let returned=rows.collect::<Result<Vec<_>,_>>()?;
            drop(stmt);
            for (product_id, quantity, cost_milli, cost, product_type) in returned {
                let product=ProductRepository::get(tx,product_id)?.ok_or_else(||AppError::invalid_state("A sold product is missing; cancellation was rolled back."))?;
                let stock=product.stock_quantity.checked_add(quantity).ok_or_else(||AppError::invalid_state("Returned stock exceeds the supported range."))?;
                if product_type != "standard" {
                    let restored_value=product.inventory_cost_milli_dzd.checked_add(cost_milli).ok_or_else(||AppError::invalid_state("Restored inventory value exceeds the supported range."))?;
                    StockMovementRepository::insert_with_cost(tx,product_id,"manual_increase",quantity,Some(cost),cost_milli,Some(cancellation_id),Some("sale_cancellation"),&format!("Return from {}",sale.sale_number),Some(&reason))?;
                    ProductRepository::set_special_inventory(tx,product_id,stock,restored_value)?;
                } else {
                    let average_cost = average_cost_after_increase(product.stock_quantity, product.purchase_price, quantity, cost)?;
                    StockMovementRepository::insert(tx,product_id,"manual_increase",quantity,Some(cost),Some(cancellation_id),Some("sale_cancellation"),&format!("Return from {}",sale.sale_number),Some(&reason))?;
                    ProductRepository::set_inventory_balance(tx,product_id,stock,average_cost)?;
                }
            }
            let after=SaleRepository::get(tx,id)?.ok_or_else(||AppError::not_found("Sale"))?;
            insert_management_audit(tx,"cancel_sale","sale",Some(id),Some(serde_json::to_value(&sale).map_err(|e|AppError::invalid_state(e.to_string()))?),Some(serde_json::to_value(after).map_err(|e|AppError::invalid_state(e.to_string()))?),Some(&reason))?;
            Ok(())
        })?;
        Self::get(database, id)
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
    if product.product_type != "standard" {
        return Err(AppError::validation(
            "Tobacco and nuts sales must use the configured specialized checkout.",
        ));
    }
    if !product.is_active {
        return Err(AppError::validation("Archived products cannot be sold."));
    }
    let unit_price = item.unit_price.unwrap_or(product.price);
    if unit_price <= 0 {
        return Err(AppError::validation(
            "The product selling price must be positive.",
        ));
    }
    let subtotal = unit_price.checked_mul(item.quantity).ok_or_else(|| {
        AppError::validation("The sale line total is outside the supported range.")
    })?;
    Ok(PreparedItem {
        product_id: product.id,
        product_name: product.name,
        quantity: item.quantity,
        unit_price,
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
        models::{
            AllocationInput, CustomerInput, ProductClassificationInput, ProductCreateInput,
            ProductInput, RecordPaymentInput, SaleCancellationInput, SaleInput, SaleItemInput,
            SpecialPurchaseInput, SpecialPurchaseItemInput, SpecialSaleInput, SpecialSaleItemInput,
        },
        repositories::{
            CustomerRepository, ProductRepository, SaleRepository, StockMovementRepository,
        },
        services::{CustomerService, PaymentService, ProductService, SaleService},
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
            unit_price: None,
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
    fn cancellation_refunds_only_this_sales_allocations_and_returns_inventory_once() {
        let mut database = Database::in_memory().expect("database");
        let product = create_product(&mut database, "Cancel item", 1000, 600, 12);
        let customer = create_customer(&mut database, "Cancel customer");
        let first = SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 5)], 0),
        )
        .expect("first sale");
        let second = SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 5)], 0),
        )
        .expect("second sale");
        PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 6000,
                notes: None,
                allocations: vec![
                    AllocationInput {
                        sale_id: first.sale.id,
                        amount: 2000,
                    },
                    AllocationInput {
                        sale_id: second.sale.id,
                        amount: 3000,
                    },
                ],
            },
        )
        .expect("shared payment");
        PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 1000,
                notes: None,
                allocations: vec![AllocationInput {
                    sale_id: first.sale.id,
                    amount: 1000,
                }],
            },
        )
        .expect("later payment");

        let cancelled = SaleService::cancel(
            &mut database,
            first.sale.id,
            SaleCancellationInput {
                reason: "Customer returned order".into(),
                cash_refunded_amount: 3000,
            },
        )
        .expect("cancel");
        assert_eq!(cancelled.sale.payment_status, "cancelled");
        assert_eq!(cancelled.sale.paid_amount, 0);
        assert_eq!(
            cancelled.cancellation.as_ref().unwrap().refunded_amount,
            3000
        );
        assert_eq!(
            cancelled.cancellation.as_ref().unwrap().cancelled_debt,
            2000
        );
        assert_eq!(
            ProductRepository::get(&database.connection, product.id)
                .unwrap()
                .unwrap()
                .stock_quantity,
            7
        );
        assert_eq!(
            StockMovementRepository::expected_quantity(&database.connection, product.id)
                .expect("stock ledger"),
            7
        );
        let second_after = SaleService::get(&database, second.sale.id).expect("other sale");
        assert_eq!(second_after.sale.paid_amount, 3000);
        assert_eq!(second_after.sale.remaining_amount, 2000);
        let summary = CustomerRepository::financial_summary(&database.connection, customer.id)
            .expect("customer balance");
        assert_eq!(summary.total_purchases, 5000);
        assert_eq!(summary.total_payments, 4000);
        assert_eq!(summary.total_allocated, 3000);
        assert_eq!(summary.remaining_debt, 2000);
        assert_eq!(summary.unallocated_amount, 1000);
        assert!(
            SaleService::cancel(
                &mut database,
                first.sale.id,
                SaleCancellationInput {
                    reason: "duplicate".into(),
                    cash_refunded_amount: 0,
                }
            )
            .is_err()
        );
        let refund_count: i64 = database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM cash_refunds WHERE cancellation_id=?1",
                [cancelled.cancellation.unwrap().id],
                |r| r.get(0),
            )
            .expect("refund record");
        assert_eq!(refund_count, 1);
        assert_eq!(
            SaleRepository::list(&database.connection, "", "cancelled")
                .expect("cancelled filter")
                .len(),
            1
        );
    }

    #[test]
    fn cancellation_handles_unpaid_sales_and_rolls_back_everything_if_refund_insert_fails() {
        let mut database = Database::in_memory().expect("database");
        let product = create_product(&mut database, "Rollback item", 500, 250, 4);
        let customer = create_customer(&mut database, "Rollback customer");
        let sale = SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 2)], 0),
        )
        .expect("sale");
        database.connection.execute_batch("CREATE TRIGGER fail_refund BEFORE INSERT ON cash_refunds BEGIN SELECT RAISE(ABORT,'forced refund failure'); END;").expect("test trigger");
        assert!(
            SaleService::cancel(
                &mut database,
                sale.sale.id,
                SaleCancellationInput {
                    reason: "failed".into(),
                    cash_refunded_amount: 0,
                }
            )
            .is_err()
        );
        assert_eq!(
            ProductRepository::get(&database.connection, product.id)
                .unwrap()
                .unwrap()
                .stock_quantity,
            2
        );
        let cancellation_count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM sale_cancellations", [], |r| r.get(0))
            .expect("cancellations");
        assert_eq!(cancellation_count, 0);
        database
            .connection
            .execute_batch("DROP TRIGGER fail_refund;")
            .expect("drop test trigger");
        let cancelled = SaleService::cancel(
            &mut database,
            sale.sale.id,
            SaleCancellationInput {
                reason: "unpaid cancellation".into(),
                cash_refunded_amount: 0,
            },
        )
        .expect("unpaid cancellation");
        assert_eq!(cancelled.cancellation.unwrap().refunded_amount, 0);
        assert_eq!(cancelled.sale.payment_status, "cancelled");
        assert_eq!(
            ProductRepository::get(&database.connection, product.id)
                .unwrap()
                .unwrap()
                .stock_quantity,
            4
        );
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
    fn customer_purchase_uses_custom_price_snapshot_and_allocates_initial_payment() {
        let mut database = Database::in_memory().expect("database initializes");
        let customer = create_customer(&mut database, "Purchase customer");
        let product = create_product(&mut database, "Priced product", 3000, 1800, 5);
        let mut line = item(product.id, 2);
        line.unit_price = Some(3250);

        let detail = SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![line], 4000),
        )
        .expect("customer purchase creates");

        assert_eq!(detail.sale.total_amount, 6500);
        assert_eq!(detail.sale.paid_amount, 4000);
        assert_eq!(detail.sale.remaining_amount, 2500);
        assert_eq!(detail.items[0].unit_price, 3250);
        assert_eq!(detail.items[0].purchase_unit_cost, 1800);
        assert_eq!(detail.items[0].subtotal, 6500);
        assert_eq!(detail.payments.len(), 1);
        assert_eq!(detail.payments[0].allocated_amount, 4000);
        assert_eq!(
            ProductService::get(&database, product.id)
                .unwrap()
                .stock_quantity,
            3
        );
    }

    #[test]
    fn rejects_nonpositive_custom_unit_price_without_writing_purchase() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Invalid price", 100, 50, 2);
        let mut line = item(product.id, 1);
        line.unit_price = Some(0);

        assert_eq!(
            SaleService::create(&mut database, sale_input(None, vec![line], 0))
                .unwrap_err()
                .code,
            "INVALID_INPUT"
        );
        assert_eq!(sale_count(&database), 0);
        assert_eq!(
            ProductService::get(&database, product.id)
                .unwrap()
                .stock_quantity,
            2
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
    fn historical_snapshots_do_not_change_when_non_cost_product_fields_change() {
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
                purchase_price: 60,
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

    #[cfg(windows)]
    #[test]
    fn tobacco_override_requires_pin_and_records_configured_charged_price_reason_and_snapshot() {
        use crate::services::ManagementSecurityService;
        let mut database = Database::in_memory().expect("database initializes");
        database.connection.execute(
            "INSERT INTO suppliers (name,created_at,updated_at) VALUES ('Tobacco supplier','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')", [],
        ).expect("supplier inserted");
        let product = ProductService::create(
            &mut database,
            ProductCreateInput {
                name: "Override cigarettes".into(),
                description: None,
                price: 100,
                purchase_price: 0,
                initial_stock: 0,
                min_stock_threshold: 0,
            },
        )
        .expect("product created");
        ProductService::set_classification(
            &mut database,
            product.id,
            ProductClassificationInput {
                product_type: "tobacco".into(),
                origin: Some("local".into()),
                packs_per_carton: Some(10),
                cigarettes_per_pack: Some(20),
                pack_price: Some(100),
                cigarette_price: Some(10),
                nuts_purchase_price_per_kg: None,
                nuts_selling_price_per_kg: None,
            },
        )
        .expect("product classified");
        crate::services::PurchaseService::create_special(
            &mut database,
            SpecialPurchaseInput {
                supplier_id: 1,
                items: vec![SpecialPurchaseItemInput {
                    product_id: product.id,
                    quantity: "1".into(),
                    purchase_unit: Some("carton".into()),
                    unit_purchase_price: 1000,
                }],
                initial_payment: 0,
                payment_method: "cash".into(),
                notes: None,
            },
        )
        .expect("stock purchased");

        let no_pin = SaleService::create_special(
            &mut database,
            SpecialSaleInput {
                customer_id: None,
                items: vec![SpecialSaleItemInput {
                    product_id: product.id,
                    quantity: 1,
                    sale_unit: Some("pack".into()),
                    bundle_id: None,
                    price_override: Some(120),
                    override_reason: Some("manual override".into()),
                    override_pin: None,
                }],
                initial_payment: 0,
                notes: None,
            },
        );
        assert!(
            no_pin.is_err(),
            "override must fail without fresh PIN verification"
        );
        let sales_after_rejection: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0))
            .expect("sale count");
        assert_eq!(sales_after_rejection, 0);

        ManagementSecurityService::configure_initial_pin(&mut database, "123456")
            .expect("PIN configured");
        let sale = SaleService::create_special(
            &mut database,
            SpecialSaleInput {
                customer_id: None,
                items: vec![SpecialSaleItemInput {
                    product_id: product.id,
                    quantity: 1,
                    sale_unit: Some("pack".into()),
                    bundle_id: None,
                    price_override: Some(120),
                    override_reason: Some("manual override".into()),
                    override_pin: Some("123456".into()),
                }],
                initial_payment: 0,
                notes: None,
            },
        )
        .expect("authorized override posts");
        let item = &sale.items[0];
        assert_eq!(
            (
                item.configured_unit_price,
                item.unit_price,
                item.subtotal,
                item.base_quantity,
                item.cost_milli_dzd
            ),
            (100, 120, 120, 20, Some(100_000))
        );
        let audit: (String, String, String, String) = database.connection.query_row(
            "SELECT authorization_method,actor_description,reason,after_values_json FROM management_audit_log WHERE action_type='tobacco_price_override'", [],
            |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)),
        ).expect("override audit entry");
        assert_eq!(
            (audit.0.as_str(), audit.1.as_str(), audit.2.as_str()),
            (
                "management_pin",
                "PIN-authorized operator",
                "manual override"
            )
        );
        let after: serde_json::Value =
            serde_json::from_str(&audit.3).expect("after values are JSON");
        assert_eq!(after["configuredPriceDzd"], 100);
        assert_eq!(after["chargedPriceDzd"], 120);
    }
}
