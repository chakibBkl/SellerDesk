use std::collections::{BTreeMap, HashSet};

use crate::{
    database::Database,
    error::AppError,
    models::{
        ApplySupplierCreditInput, OutstandingPurchase, Purchase, PurchaseCancellationInput,
        PurchaseDetail, PurchaseInput, PurchaseItemInput, SpecialPurchaseInput, SupplierPayment,
        SupplierPaymentAllocationDetail, SupplierPaymentAllocationInput, SupplierPaymentInput,
    },
    repositories::{
        ProductRepository, PurchaseRepository, StockMovementRepository, SupplierPaymentRepository,
        SupplierRepository,
    },
    services::costing::{average_cost_after_increase, average_cost_after_removal},
    services::{
        management_security_service::insert_management_audit,
        phase3_math::{
            nuts_grams, nuts_inventory_cost_milli, nuts_line_total_dzd,
            parse_nuts_kilograms_to_grams, rounding_adjustment_milli, tobacco_carton_cigarettes,
        },
    },
};

pub struct PurchaseService;

impl PurchaseService {
    pub fn create_special(
        database: &mut Database,
        input: SpecialPurchaseInput,
    ) -> Result<PurchaseDetail, AppError> {
        let id = database.transaction(|tx| {
            validate_id(input.supplier_id,"Supplier")?;
            let supplier=SupplierRepository::get(tx,input.supplier_id)?.ok_or_else(||AppError::not_found("Supplier"))?;
            if supplier.archived_at.is_some(){return Err(AppError::validation("Archived suppliers cannot be used for purchases."));}
            if input.items.is_empty(){return Err(AppError::validation("A purchase must contain at least one item."));}
            if input.initial_payment<0{return Err(AppError::validation("Initial payment cannot be negative."));}
            validate_payment_method(&input.payment_method)?;
            let mut seen=HashSet::new(); let mut prepared=Vec::new(); let mut total=0_i64;
            for line in input.items {
                if !seen.insert(line.product_id){return Err(AppError::validation("A product may appear only once in a purchase."));}
                let product=ProductRepository::get(tx,line.product_id)?.ok_or_else(||AppError::not_found("Product"))?;
                if !product.is_active{return Err(AppError::validation("Archived products cannot be used for purchases."));}
                if line.unit_purchase_price<0{return Err(AppError::validation("Purchase price cannot be negative."));}
                let (unit,display,base,factor,subtotal,cost_milli)=match product.product_type.as_str(){
                    "standard"=>{let q=line.quantity.parse::<i64>().map_err(|_|AppError::validation("Standard quantities must be whole units."))?; if line.purchase_unit.as_deref().unwrap_or("unit")!="unit" || q<=0{return Err(AppError::validation("Standard purchase quantity must be positive whole units."));} let amount=line.unit_purchase_price.checked_mul(q).ok_or_else(||AppError::validation("Purchase line exceeds supported range."))?; ("unit".to_string(),q,q,1,amount,amount.checked_mul(1000).ok_or_else(||AppError::validation("Inventory cost exceeds supported range."))?)}
                    "tobacco" => {
                        let cartons = line.quantity.parse::<i64>().map_err(|_| {
                            AppError::validation("Tobacco carton quantity must be a whole number.")
                        })?;
                        if cartons <= 0 {
                            return Err(AppError::validation(
                                "Tobacco carton quantity must be positive.",
                            ));
                        }
                        if line.purchase_unit.as_deref().unwrap_or("carton") != "carton" {
                            return Err(AppError::validation(
                                "Tobacco purchases must be entered in cartons.",
                            ));
                        }
                        let packs_per_carton = product.packs_per_carton.ok_or_else(|| {
                            AppError::invalid_state("Tobacco carton conversion is not configured.")
                        })?;
                        let cigarettes_per_pack = product.cigarettes_per_pack.ok_or_else(|| {
                            AppError::invalid_state("Tobacco pack conversion is not configured.")
                        })?;
                        let conversion_factor = tobacco_carton_cigarettes(
                            1,
                            packs_per_carton,
                            cigarettes_per_pack,
                        )?;
                        let base_quantity = conversion_factor.checked_mul(cartons).ok_or_else(|| {
                            AppError::validation("Tobacco carton quantity is outside the supported range.")
                        })?;
                        let subtotal = line.unit_purchase_price.checked_mul(cartons).ok_or_else(|| {
                            AppError::validation("Purchase line exceeds supported range.")
                        })?;
                        let cost_milli = subtotal.checked_mul(1_000).ok_or_else(|| {
                            AppError::validation("Inventory cost exceeds supported range.")
                        })?;
                        (
                            "carton".into(),
                            cartons,
                            base_quantity,
                            conversion_factor,
                            subtotal,
                            cost_milli,
                        )
                    }
                    "nuts"=>{let unit=line.purchase_unit.as_deref().unwrap_or("gram");let grams=if unit=="kg"{parse_nuts_kilograms_to_grams(&line.quantity)?}else if unit=="gram"{nuts_grams(line.quantity.parse::<i64>().map_err(|_|AppError::validation("Nuts quantity must be a whole gram or decimal kilogram amount."))?,"gram")?}else{return Err(AppError::validation("Nuts purchases must use kilograms or grams."));};let subtotal=nuts_line_total_dzd(line.unit_purchase_price,grams)?;let cost=nuts_inventory_cost_milli(line.unit_purchase_price,grams)?;("gram".into(),grams,grams,1,subtotal,cost)}
                    _=>return Err(AppError::invalid_state("Unknown product type.")),
                };
                if display<=0{return Err(AppError::validation("Purchase quantities must be positive."));}
                let adjustment=rounding_adjustment_milli(subtotal,cost_milli)?;
                let current_cost=if product.product_type=="standard"{product.purchase_price.checked_mul(product.stock_quantity).and_then(|x|x.checked_mul(1000)).ok_or_else(||AppError::validation("Inventory value exceeds supported range."))?}else{product.inventory_cost_milli_dzd};
                let new_stock=product.stock_quantity.checked_add(base).ok_or_else(||AppError::validation("Stock exceeds supported range."))?;
                let new_cost=current_cost.checked_add(cost_milli).ok_or_else(||AppError::validation("Inventory value exceeds supported range."))?;
                let avg=average_cost_after_increase(product.stock_quantity,product.purchase_price,base,if base==0{0}else{(cost_milli/base/1000).max(0)})?;
                total=total.checked_add(subtotal).ok_or_else(||AppError::validation("Purchase total exceeds supported range."))?;
                prepared.push((product,unit,display,base,factor,subtotal,cost_milli,adjustment,new_stock,new_cost,avg,line.unit_purchase_price));
            }
            if input.initial_payment>total{return Err(AppError::validation("Initial payment cannot exceed purchase total."));}
            let number=PurchaseRepository::next_purchase_number(tx)?;let notes=clean_optional(input.notes);
            let purchase_id=PurchaseRepository::insert(tx,&number,input.supplier_id,total,notes.as_deref())?;
            for (p,unit,display,base,factor,subtotal,cost,adjustment,new_stock,new_cost,avg,unit_price) in &prepared {
                PurchaseRepository::insert_special_item(tx,purchase_id,p.id,&p.name,*unit_price,*display,*subtotal,unit,*base,*factor,*cost,*adjustment)?;
                if p.product_type=="standard" {
                    StockMovementRepository::insert(tx,p.id,"manual_increase",*base,Some(*unit_price),Some(purchase_id),Some("purchase"),&format!("Purchase {number}"),None)?;
                    ProductRepository::set_inventory_balance(tx,p.id,*new_stock,*avg)?;
                } else {
                    StockMovementRepository::insert_with_cost(tx,p.id,"manual_increase",*base,Some(*unit_price),*cost,Some(purchase_id),Some("purchase"),&format!("Purchase {number}"),None)?;
                    ProductRepository::set_special_inventory(tx,p.id,*new_stock,*new_cost)?;
                    if p.product_type=="nuts" { tx.execute("UPDATE products SET nuts_purchase_price_per_kg=?1 WHERE id=?2",rusqlite::params![*unit_price,p.id])?; }
                }
            }
            if input.initial_payment>0 {let payment=SupplierPaymentRepository::insert(tx,input.supplier_id,input.initial_payment,&input.payment_method,notes.as_deref())?;SupplierPaymentRepository::insert_allocation(tx,payment,purchase_id,input.initial_payment)?;}
            let after=PurchaseRepository::get(tx,purchase_id)?.ok_or_else(||AppError::not_found("Purchase"))?;
            insert_management_audit(tx,"create_purchase","purchase",Some(purchase_id),None,Some(serde_json::to_value(after).map_err(|e|AppError::invalid_state(e.to_string()))?),None)?;
            Ok(purchase_id)
        })?;
        Self::get(database, id)
    }
    pub fn list(
        database: &Database,
        search: String,
        status: String,
        supplier_id: Option<i64>,
    ) -> Result<Vec<Purchase>, AppError> {
        validate_purchase_status(&status)?;
        if let Some(id) = supplier_id {
            validate_id(id, "Supplier")?;
        }
        PurchaseRepository::list(&database.connection, search.trim(), &status, supplier_id)
    }

    pub fn get(database: &Database, id: i64) -> Result<PurchaseDetail, AppError> {
        validate_id(id, "Purchase")?;
        let purchase = PurchaseRepository::get(&database.connection, id)?
            .ok_or_else(|| AppError::not_found("Purchase"))?;
        let items = PurchaseRepository::list_items(&database.connection, id)?;
        let payments = SupplierPaymentRepository::list_for_purchase(&database.connection, id)?;
        let cancellation = PurchaseRepository::cancellation(&database.connection, id)?;
        Ok(PurchaseDetail {
            purchase,
            items,
            payments,
            cancellation,
        })
    }

    pub fn create(
        database: &mut Database,
        input: PurchaseInput,
    ) -> Result<PurchaseDetail, AppError> {
        let purchase_id = database.transaction(|transaction| {
            validate_id(input.supplier_id, "Supplier")?;
            let supplier = SupplierRepository::get(transaction, input.supplier_id)?
                .ok_or_else(|| AppError::not_found("Supplier"))?;
            if supplier.archived_at.is_some() {
                return Err(AppError::validation(
                    "Archived suppliers cannot be used for purchases.",
                ));
            }
            if input.items.is_empty() {
                return Err(AppError::validation(
                    "A purchase must contain at least one item.",
                ));
            }
            if input.initial_payment < 0 {
                return Err(AppError::validation(
                    "Initial payment must be zero or a positive whole DZD amount.",
                ));
            }
            validate_payment_method(&input.payment_method)?;

            let mut seen_products = HashSet::new();
            let mut prepared_items = Vec::with_capacity(input.items.len());
            let mut total_amount = 0_i64;
            for item in input.items {
                if !seen_products.insert(item.product_id) {
                    return Err(AppError::validation(
                        "A product may appear only once in a purchase.",
                    ));
                }
                let prepared = prepare_item(transaction, item)?;
                total_amount = total_amount.checked_add(prepared.subtotal).ok_or_else(|| {
                    AppError::validation("The purchase total is outside the supported range.")
                })?;
                prepared_items.push(prepared);
            }
            if input.initial_payment > total_amount {
                return Err(AppError::validation(
                    "Initial payment cannot exceed the purchase total.",
                ));
            }

            let purchase_number = PurchaseRepository::next_purchase_number(transaction)?;
            let notes = clean_optional(input.notes);
            let purchase_id = PurchaseRepository::insert(
                transaction,
                &purchase_number,
                input.supplier_id,
                total_amount,
                notes.as_deref(),
            )?;

            for item in &prepared_items {
                PurchaseRepository::insert_item(
                    transaction,
                    purchase_id,
                    item.product_id,
                    &item.product_name,
                    item.unit_purchase_price,
                    item.quantity,
                    item.subtotal,
                )?;
            }

            for item in &prepared_items {
                let new_stock = item
                    .current_stock
                    .checked_add(item.quantity)
                    .ok_or_else(|| {
                        AppError::validation("Stock quantity is outside the supported range.")
                    })?;
                StockMovementRepository::insert(
                    transaction,
                    item.product_id,
                    "manual_increase",
                    item.quantity,
                    Some(item.unit_purchase_price),
                    Some(purchase_id),
                    Some("purchase"),
                    &format!("Purchase {purchase_number}"),
                    None,
                )?;
                ProductRepository::set_inventory_balance(
                    transaction,
                    item.product_id,
                    new_stock,
                    item.new_average_cost,
                )?;
            }

            if input.initial_payment > 0 {
                let payment_id = SupplierPaymentRepository::insert(
                    transaction,
                    input.supplier_id,
                    input.initial_payment,
                    &input.payment_method,
                    notes.as_deref(),
                )?;
                SupplierPaymentRepository::insert_allocation(
                    transaction,
                    payment_id,
                    purchase_id,
                    input.initial_payment,
                )?;
            }
            let created = PurchaseRepository::get(transaction, purchase_id)?
                .ok_or_else(|| AppError::not_found("Purchase"))?;
            insert_management_audit(
                transaction,
                "create_purchase",
                "purchase",
                Some(purchase_id),
                None,
                Some(
                    serde_json::to_value(created)
                        .map_err(|e| AppError::invalid_state(e.to_string()))?,
                ),
                None,
            )?;
            Ok(purchase_id)
        })?;
        Self::get(database, purchase_id)
    }

    pub fn cancel(
        database: &mut Database,
        id: i64,
        input: PurchaseCancellationInput,
    ) -> Result<PurchaseDetail, AppError> {
        validate_id(id, "Purchase")?;
        let reason = input.reason.trim().to_owned();
        if reason.is_empty() {
            return Err(AppError::validation(
                "A purchase cancellation reason is required.",
            ));
        }

        database.transaction(|transaction| {
            let purchase = PurchaseRepository::get(transaction, id)?
                .ok_or_else(|| AppError::not_found("Purchase"))?;
            if purchase.payment_status == "cancelled" {
                return Err(AppError::validation("This purchase has already been cancelled."));
            }
            let items = PurchaseRepository::list_items(transaction, id)?;
            let mut stock_changes = Vec::with_capacity(items.len());
            for item in &items {
                let product = ProductRepository::get(transaction, item.product_id)?
                    .ok_or_else(|| AppError::invalid_state("A purchased product is missing; cancellation was rolled back."))?;
                let base_quantity = item.base_quantity;
                if product.stock_quantity < base_quantity {
                    return Err(AppError::validation(format!(
                        "Purchase cannot be cancelled because not enough {} remains in stock.",
                        product.name
                    )));
                }
                let new_stock = product.stock_quantity - base_quantity;
                if product.product_type == "standard" {
                    let new_average_cost = average_cost_after_removal(product.stock_quantity, product.purchase_price, base_quantity, item.unit_purchase_price)?;
                    stock_changes.push((item.clone(), new_stock, new_average_cost, None, base_quantity, 0));
                } else {
                    let removed_cost = if new_stock == 0 { product.inventory_cost_milli_dzd } else { item.cost_milli_dzd.unwrap_or(item.unit_purchase_price.checked_mul(base_quantity).and_then(|v|v.checked_mul(1000)).ok_or_else(||AppError::invalid_state("Purchase cost snapshot exceeds supported range."))?) };
                    let new_cost = product.inventory_cost_milli_dzd.checked_sub(removed_cost).ok_or_else(|| AppError::invalid_state("Inventory cost is insufficient for purchase cancellation."))?;
                    stock_changes.push((item.clone(), new_stock, product.purchase_price, Some(new_cost), base_quantity, removed_cost));
                }
            }

            let mut statement = transaction.prepare(
                "SELECT a.id, a.amount - COALESCE((SELECT SUM(r.amount)
                     FROM purchase_payment_allocation_reversals r WHERE r.allocation_id = a.id), 0)
                 FROM purchase_payment_allocations a WHERE a.purchase_id = ?1",
            )?;
            let rows = statement.query_map([id], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
            let allocations = rows.collect::<Result<Vec<_>, _>>()?;
            drop(statement);
            let paid_amount = allocations.iter().try_fold(0_i64, |sum, (_, amount)| sum.checked_add(*amount))
                .ok_or_else(|| AppError::invalid_state("Allocated supplier payments exceed the supported range."))?;
            let cancelled_debt = purchase.total_amount.checked_sub(paid_amount)
                .ok_or_else(|| AppError::invalid_state("Purchase allocations exceed the purchase total."))?;
            transaction.execute(
                "INSERT INTO purchase_cancellations (purchase_id, purchase_number, reason, cancelled_at, paid_amount, cancelled_debt)
                 VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), ?4, ?5)",
                rusqlite::params![id, purchase.purchase_number, reason, paid_amount, cancelled_debt],
            )?;
            let cancellation_id = transaction.last_insert_rowid();
            for (allocation_id, amount) in allocations {
                if amount > 0 {
                    transaction.execute(
                        "INSERT INTO purchase_payment_allocation_reversals (cancellation_id, allocation_id, amount, created_at)
                         VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
                        rusqlite::params![cancellation_id, allocation_id, amount],
                    )?;
                }
            }
            for (item, new_stock, new_average_cost, special_cost, base_quantity, removed_cost) in stock_changes {
                if let Some(new_cost) = special_cost {
                    let delta = removed_cost.checked_neg().ok_or_else(||AppError::invalid_state("Inventory cost delta overflow."))?;
                    StockMovementRepository::insert_with_cost(transaction,item.product_id,"manual_decrease",base_quantity,Some(item.unit_purchase_price),delta,Some(cancellation_id),Some("purchase_cancellation"),&format!("Cancellation of {}",purchase.purchase_number),Some(&reason))?;
                    ProductRepository::set_special_inventory(transaction,item.product_id,new_stock,new_cost)?;
                } else {
                    StockMovementRepository::insert(transaction,item.product_id,"manual_decrease",base_quantity,Some(item.unit_purchase_price),Some(cancellation_id),Some("purchase_cancellation"),&format!("Cancellation of {}",purchase.purchase_number),Some(&reason))?;
                    ProductRepository::set_inventory_balance(transaction,item.product_id,new_stock,new_average_cost)?;
                }
            }
            let after=PurchaseRepository::get(transaction,id)?.ok_or_else(||AppError::not_found("Purchase"))?;
            insert_management_audit(transaction,"cancel_purchase","purchase",Some(id),Some(serde_json::to_value(&purchase).map_err(|e|AppError::invalid_state(e.to_string()))?),Some(serde_json::to_value(after).map_err(|e|AppError::invalid_state(e.to_string()))?),Some(&reason))?;
            Ok(())
        })?;
        Self::get(database, id)
    }
}

pub struct SupplierPaymentService;

impl SupplierPaymentService {
    pub fn list_for_supplier(
        database: &Database,
        supplier_id: i64,
    ) -> Result<Vec<SupplierPayment>, AppError> {
        validate_id(supplier_id, "Supplier")?;
        SupplierPaymentRepository::list_by_supplier(&database.connection, supplier_id)
    }

    pub fn outstanding_for_supplier(
        database: &Database,
        supplier_id: i64,
    ) -> Result<Vec<OutstandingPurchase>, AppError> {
        validate_id(supplier_id, "Supplier")?;
        PurchaseRepository::list_outstanding_for_supplier(&database.connection, supplier_id)
    }

    pub fn record_payment(
        database: &mut Database,
        input: SupplierPaymentInput,
    ) -> Result<SupplierPayment, AppError> {
        let payment_id = database.transaction(|transaction| {
            validate_id(input.supplier_id, "Supplier")?;
            validate_payment_method(&input.payment_method)?;
            if input.amount <= 0 {
                return Err(AppError::validation(
                    "Supplier payment must be a positive whole DZD amount.",
                ));
            }
            let supplier = SupplierRepository::get(transaction, input.supplier_id)?
                .ok_or_else(|| AppError::not_found("Supplier"))?;
            if supplier.archived_at.is_some() {
                return Err(AppError::validation(
                    "Archived suppliers cannot receive payments.",
                ));
            }
            let outstanding =
                PurchaseRepository::list_outstanding_for_supplier(transaction, input.supplier_id)?;
            let allocations = if input.allocations.is_empty() {
                fifo_allocate(input.amount, &outstanding)
            } else {
                validate_payment_allocations(
                    transaction,
                    input.supplier_id,
                    input.amount,
                    &input.allocations,
                )?
            };
            let notes = clean_optional(input.notes);
            let payment_id = SupplierPaymentRepository::insert(
                transaction,
                input.supplier_id,
                input.amount,
                &input.payment_method,
                notes.as_deref(),
            )?;
            for allocation in &allocations {
                SupplierPaymentRepository::insert_allocation(
                    transaction,
                    payment_id,
                    allocation.purchase_id,
                    allocation.amount,
                )?;
            }
            insert_management_audit(transaction,"record_supplier_payment","supplier_payment",Some(payment_id),None,Some(serde_json::json!({"supplierId":input.supplier_id,"amountDzd":input.amount,"allocations":allocations})),None)?;
            Ok(payment_id)
        })?;
        SupplierPaymentRepository::get(&database.connection, payment_id)?
            .ok_or_else(|| AppError::not_found("Supplier payment"))
    }

    pub fn apply_credit(
        database: &mut Database,
        input: ApplySupplierCreditInput,
    ) -> Result<Vec<SupplierPaymentAllocationDetail>, AppError> {
        database.transaction(|transaction| {
            validate_id(input.supplier_id, "Supplier")?;
            let supplier = SupplierRepository::get(transaction, input.supplier_id)?
                .ok_or_else(|| AppError::not_found("Supplier"))?;
            if supplier.archived_at.is_some() {
                return Err(AppError::validation(
                    "Reactivate the supplier before applying credit.",
                ));
            }
            let mut payments = SupplierPaymentRepository::list_unallocated_for_supplier(
                transaction,
                input.supplier_id,
            )?;
            let available_credit = payments
                .iter()
                .try_fold(0_i64, |sum, payment| {
                    sum.checked_add(payment.unallocated_amount)
                })
                .ok_or_else(|| {
                    AppError::invalid_state("Supplier credit exceeds the supported range.")
                })?;
            let audit_credit_before=available_credit;
            let outstanding =
                PurchaseRepository::list_outstanding_for_supplier(transaction, input.supplier_id)?;
            let requested = if input.allocations.is_empty() {
                fifo_allocate(available_credit, &outstanding)
                    .into_iter()
                    .map(|allocation| SupplierPaymentAllocationInput {
                        purchase_id: allocation.purchase_id,
                        amount: allocation.amount,
                    })
                    .collect::<Vec<_>>()
            } else {
                input.allocations
            };
            let allocations =
                validate_credit_allocations(&outstanding, available_credit, &requested)?;
            if allocations.is_empty() {
                return Err(AppError::validation(
                    "There is no outstanding purchase and supplier credit to apply.",
                ));
            }

            payments.sort_by_key(|payment| payment.id);
            let mut results = Vec::new();
            for requested in allocations {
                let mut remaining = requested.amount;
                let purchase = outstanding
                    .iter()
                    .find(|item| item.id == requested.purchase_id)
                    .ok_or_else(|| {
                        AppError::invalid_state(
                            "Requested purchase disappeared during credit application.",
                        )
                    })?;
                for payment in &mut payments {
                    if remaining == 0 {
                        break;
                    }
                    if payment.unallocated_amount == 0 {
                        continue;
                    }
                    let amount = remaining.min(payment.unallocated_amount);
                    let allocation_id = SupplierPaymentRepository::insert_allocation(
                        transaction,
                        payment.id,
                        requested.purchase_id,
                        amount,
                    )?;
                    payment.unallocated_amount -= amount;
                    payment.allocated_amount += amount;
                    remaining -= amount;
                    results.push(SupplierPaymentAllocationDetail {
                        id: allocation_id,
                        purchase_id: purchase.id,
                        purchase_number: purchase.purchase_number.clone(),
                        amount,
                        reversed_amount: 0,
                    });
                }
                if remaining > 0 {
                    return Err(AppError::validation(
                        "Unable to allocate the requested supplier credit.",
                    ));
                }
            }
            insert_management_audit(transaction,"apply_supplier_credit","supplier_payment_allocation",None,Some(serde_json::json!({"supplierId":input.supplier_id,"unallocatedCreditDzd":audit_credit_before})),Some(serde_json::json!({"allocations":results})),None)?;
            Ok(results)
        })
    }
}

struct PreparedPurchaseItem {
    product_id: i64,
    product_name: String,
    quantity: i64,
    unit_purchase_price: i64,
    subtotal: i64,
    current_stock: i64,
    new_average_cost: i64,
}

fn prepare_item(
    connection: &rusqlite::Connection,
    item: PurchaseItemInput,
) -> Result<PreparedPurchaseItem, AppError> {
    validate_id(item.product_id, "Product")?;
    if item.quantity <= 0 {
        return Err(AppError::validation(
            "Purchase quantities must be positive whole units.",
        ));
    }
    if item.unit_purchase_price < 0 {
        return Err(AppError::validation(
            "Purchase unit price must be zero or a positive whole DZD amount.",
        ));
    }
    let product = ProductRepository::get(connection, item.product_id)?
        .ok_or_else(|| AppError::not_found("Product"))?;
    if !product.is_active {
        return Err(AppError::validation(
            "Archived products cannot be used for purchases.",
        ));
    }
    let subtotal = item
        .unit_purchase_price
        .checked_mul(item.quantity)
        .ok_or_else(|| {
            AppError::validation("Purchase item subtotal is outside the supported range.")
        })?;
    let new_average_cost = average_cost_after_increase(
        product.stock_quantity,
        product.purchase_price,
        item.quantity,
        item.unit_purchase_price,
    )?;
    Ok(PreparedPurchaseItem {
        product_id: product.id,
        product_name: product.name,
        quantity: item.quantity,
        unit_purchase_price: item.unit_purchase_price,
        subtotal,
        current_stock: product.stock_quantity,
        new_average_cost,
    })
}

fn fifo_allocate(
    amount: i64,
    outstanding: &[OutstandingPurchase],
) -> Vec<SupplierPaymentAllocationInput> {
    let mut remaining = amount;
    let mut allocations = Vec::new();
    for purchase in outstanding {
        if remaining <= 0 {
            break;
        }
        let allocated = remaining.min(purchase.remaining_amount);
        if allocated > 0 {
            allocations.push(SupplierPaymentAllocationInput {
                purchase_id: purchase.id,
                amount: allocated,
            });
            remaining -= allocated;
        }
    }
    allocations
}

fn validate_payment_allocations(
    connection: &rusqlite::Connection,
    supplier_id: i64,
    payment_amount: i64,
    allocations: &[SupplierPaymentAllocationInput],
) -> Result<Vec<SupplierPaymentAllocationInput>, AppError> {
    let outstanding = PurchaseRepository::list_outstanding_for_supplier(connection, supplier_id)?;
    validate_credit_allocations(&outstanding, payment_amount, allocations)
}

fn validate_credit_allocations(
    outstanding: &[OutstandingPurchase],
    available: i64,
    allocations: &[SupplierPaymentAllocationInput],
) -> Result<Vec<SupplierPaymentAllocationInput>, AppError> {
    let mut seen = HashSet::new();
    let mut total = 0_i64;
    let mut validated = Vec::with_capacity(allocations.len());
    let available_by_purchase: BTreeMap<i64, i64> = outstanding
        .iter()
        .map(|purchase| (purchase.id, purchase.remaining_amount))
        .collect();
    for allocation in allocations {
        if allocation.amount <= 0 {
            return Err(AppError::validation(
                "Allocation amounts must be positive whole DZD amounts.",
            ));
        }
        if !seen.insert(allocation.purchase_id) {
            return Err(AppError::validation(
                "Duplicate purchase allocation is not allowed.",
            ));
        }
        let remaining = available_by_purchase
            .get(&allocation.purchase_id)
            .ok_or_else(|| {
                AppError::validation("Purchase is not outstanding for this supplier.")
            })?;
        if allocation.amount > *remaining {
            return Err(AppError::validation(
                "Allocation exceeds the purchase's outstanding balance.",
            ));
        }
        total = total.checked_add(allocation.amount).ok_or_else(|| {
            AppError::validation("Supplier allocation total is outside the supported range.")
        })?;
        validated.push(SupplierPaymentAllocationInput {
            purchase_id: allocation.purchase_id,
            amount: allocation.amount,
        });
    }
    if total > available {
        return Err(AppError::validation(
            "Supplier allocations exceed the available payment or credit.",
        ));
    }
    Ok(validated)
}

fn validate_payment_method(method: &str) -> Result<(), AppError> {
    if matches!(method, "cash" | "bank_transfer" | "other") {
        Ok(())
    } else {
        Err(AppError::validation("Supplier payment method is invalid."))
    }
}

fn validate_purchase_status(status: &str) -> Result<(), AppError> {
    if matches!(
        status,
        "all" | "unpaid" | "partially_paid" | "fully_paid" | "cancelled"
    ) {
        Ok(())
    } else {
        Err(AppError::validation("Purchase status filter is invalid."))
    }
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value.and_then(|value| {
        let value = value.trim().to_owned();
        (!value.is_empty()).then_some(value)
    })
}

fn validate_id(id: i64, entity: &str) -> Result<(), AppError> {
    if id > 0 {
        Ok(())
    } else {
        Err(AppError::validation(format!(
            "{entity} ID must be positive."
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::{PurchaseService, SupplierPaymentService};
    use crate::{
        database::Database,
        models::{
            ProductClassificationInput, ProductCreateInput, PurchaseCancellationInput,
            PurchaseInput, PurchaseItemInput, SpecialPurchaseInput, SpecialPurchaseItemInput,
            SupplierPaymentInput,
        },
        services::ProductService,
    };

    fn setup() -> Database {
        let database = Database::in_memory().expect("database initializes");
        database.connection.execute(
            "INSERT INTO suppliers (name, created_at, updated_at) VALUES ('Supplier A', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        ).expect("supplier inserted");
        database.connection.execute(
            "INSERT INTO products (name, price, purchase_price, stock_quantity, min_stock_threshold, is_active, created_at, updated_at)
             VALUES ('Widget', 300, 100, 10, 1, 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        ).expect("product inserted");
        database.connection.execute(
            "INSERT INTO stock_movements (product_id, movement_type, quantity_change, unit_cost, reason, created_at)
             VALUES (1, 'initial_stock', 10, 100, 'Initial stock', '2026-01-01T00:00:00Z')",
            [],
        ).expect("initial stock movement inserted");
        database.connection.execute(
            "INSERT INTO products (name, price, purchase_price, stock_quantity, min_stock_threshold, is_active, created_at, updated_at)
             VALUES ('Gadget', 500, 200, 5, 1, 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        ).expect("second product inserted");
        database.connection.execute(
            "INSERT INTO stock_movements (product_id, movement_type, quantity_change, unit_cost, reason, created_at)
             VALUES (2, 'initial_stock', 5, 200, 'Initial stock', '2026-01-01T00:00:00Z')",
            [],
        ).expect("second initial stock movement inserted");
        database
    }

    fn purchase_input(quantity: i64, unit_price: i64, initial_payment: i64) -> PurchaseInput {
        PurchaseInput {
            supplier_id: 1,
            items: vec![PurchaseItemInput {
                product_id: 1,
                quantity,
                unit_purchase_price: unit_price,
            }],
            initial_payment,
            payment_method: "cash".into(),
            notes: None,
        }
    }

    fn create_special_product(database: &mut Database, name: &str, kind: &str) -> i64 {
        let product = ProductService::create(
            database,
            ProductCreateInput {
                name: name.into(),
                description: None,
                price: 100,
                purchase_price: 0,
                initial_stock: 0,
                min_stock_threshold: 0,
            },
        )
        .expect("special product created");
        let classification = match kind {
            "tobacco" => ProductClassificationInput {
                product_type: "tobacco".into(),
                origin: Some("local".into()),
                packs_per_carton: Some(10),
                cigarettes_per_pack: Some(20),
                pack_price: Some(100),
                cigarette_price: Some(10),
                nuts_purchase_price_per_kg: None,
                nuts_selling_price_per_kg: None,
            },
            "nuts" => ProductClassificationInput {
                product_type: "nuts".into(),
                origin: Some("imported".into()),
                packs_per_carton: None,
                cigarettes_per_pack: None,
                pack_price: None,
                cigarette_price: None,
                nuts_purchase_price_per_kg: Some(800),
                nuts_selling_price_per_kg: Some(1200),
            },
            _ => unreachable!(),
        };
        ProductService::set_classification(database, product.id, classification)
            .expect("special product classified");
        product.id
    }

    #[test]
    fn purchase_posts_cost_snapshot_stock_movement_payment_and_weighted_average_atomically() {
        let mut database = setup();
        let mut input = purchase_input(2, 150, 50);
        input.items.push(PurchaseItemInput {
            product_id: 2,
            quantity: 3,
            unit_purchase_price: 220,
        });
        let detail = PurchaseService::create(&mut database, input).expect("purchase posts");
        assert_eq!(detail.purchase.total_amount, 960);
        assert_eq!(detail.purchase.paid_amount, 50);
        assert_eq!(detail.purchase.remaining_amount, 910);
        assert_eq!(detail.items.len(), 2);
        assert_eq!(detail.items[0].unit_purchase_price, 150);
        assert_eq!(detail.payments.len(), 1);
        let (stock, average_cost, movement_count, reconcile): (i64, i64, i64, i64) = database.connection.query_row(
            "SELECT stock_quantity, purchase_price,
             (SELECT COUNT(*) FROM stock_movements WHERE reference_type = 'purchase' AND product_id = 1),
             (SELECT COALESCE(SUM(CASE movement_type WHEN 'initial_stock' THEN quantity_change WHEN 'manual_increase' THEN quantity_change WHEN 'manual_decrease' THEN -quantity_change WHEN 'sale' THEN -quantity_change END), 0) FROM stock_movements WHERE product_id = products.id)
             FROM products WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        ).expect("posted purchase state is queryable");
        assert_eq!(
            (stock, average_cost, movement_count, reconcile),
            (12, 108, 1, 12)
        );
        let second: (i64, i64, i64) = database.connection.query_row(
            "SELECT stock_quantity, purchase_price, (SELECT unit_purchase_price FROM purchase_items WHERE product_id = 2)
             FROM products WHERE id = 2",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).expect("second product cost and snapshot");
        assert_eq!(second, (8, 208, 220));
    }

    #[test]
    fn supports_unpaid_partial_and_fully_paid_purchase_statuses() {
        for (initial_payment, expected_status, expected_remaining) in [
            (0, "unpaid", 100),
            (40, "partially_paid", 60),
            (100, "fully_paid", 0),
        ] {
            let mut database = setup();
            let detail =
                PurchaseService::create(&mut database, purchase_input(1, 100, initial_payment))
                    .expect("purchase with initial payment posts");
            assert_eq!(detail.purchase.payment_status, expected_status);
            assert_eq!(detail.purchase.remaining_amount, expected_remaining);
            assert_eq!(detail.purchase.paid_amount, initial_payment);
            assert_eq!(
                detail.payments.len(),
                if initial_payment > 0 { 1 } else { 0 }
            );
        }
    }

    #[test]
    fn supplier_payment_can_allocate_across_multiple_purchases_and_credit_is_explicit() {
        let mut database = setup();
        let first = PurchaseService::create(&mut database, purchase_input(1, 100, 0))
            .expect("first purchase");
        let second = PurchaseService::create(&mut database, purchase_input(1, 100, 0))
            .expect("second purchase");
        let payment = SupplierPaymentService::record_payment(
            &mut database,
            SupplierPaymentInput {
                supplier_id: 1,
                amount: 250,
                payment_method: "bank_transfer".into(),
                notes: None,
                allocations: vec![],
            },
        )
        .expect("payment records");
        assert_eq!(payment.allocations.len(), 2);
        assert_eq!(payment.allocations[0].purchase_id, first.purchase.id);
        assert_eq!(payment.allocations[0].amount, 100);
        assert_eq!(payment.allocations[1].purchase_id, second.purchase.id);
        assert_eq!(payment.allocations[1].amount, 100);
        assert_eq!(payment.unallocated_amount, 50);
        let summary =
            crate::services::SupplierService::financial_summary(&database, 1).expect("summary");
        assert_eq!(summary.remaining_purchase_balance, 0);
        assert_eq!(summary.available_credit, 50);
        assert_eq!(summary.unallocated_amount, 50);
        let third = PurchaseService::create(&mut database, purchase_input(1, 100, 0))
            .expect("new purchase");
        assert_eq!(
            third.purchase.paid_amount, 0,
            "existing credit must not be auto-applied"
        );
        let allocations = SupplierPaymentService::apply_credit(
            &mut database,
            crate::models::ApplySupplierCreditInput {
                supplier_id: 1,
                allocations: vec![],
            },
        )
        .expect("explicit credit application");
        assert_eq!(allocations.len(), 1);
        assert_eq!(allocations[0].purchase_id, third.purchase.id);
        assert_eq!(allocations[0].amount, 50);
    }

    #[test]
    fn cancelled_purchase_reverses_payment_allocation_and_stock_without_deleting_history() {
        let mut database = setup();
        let detail = PurchaseService::create(&mut database, purchase_input(2, 150, 50))
            .expect("purchase posts");
        let cancelled = PurchaseService::cancel(
            &mut database,
            detail.purchase.id,
            PurchaseCancellationInput {
                reason: "Duplicate receipt".into(),
            },
        )
        .expect("purchase cancellation posts");
        assert_eq!(cancelled.purchase.payment_status, "cancelled");
        assert!(cancelled.cancellation.is_some());
        assert_eq!(cancelled.items.len(), 1);
        let (stock, movement_count, reversal_count): (i64, i64, i64) = database.connection.query_row(
            "SELECT stock_quantity, (SELECT COUNT(*) FROM stock_movements WHERE reference_type IN ('purchase', 'purchase_cancellation')),
             (SELECT COUNT(*) FROM purchase_payment_allocation_reversals) FROM products WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).expect("cancellation effects queryable");
        assert_eq!((stock, movement_count, reversal_count), (10, 2, 1));
        let payment = SupplierPaymentService::list_for_supplier(&database, 1)
            .expect("payment history")
            .remove(0);
        assert_eq!(
            payment.unallocated_amount, 50,
            "reversed cash allocation becomes supplier credit"
        );
        assert_eq!(cancelled.purchase.remaining_amount, 0);
    }

    #[test]
    fn failure_after_purchase_rows_rolls_back_purchase_items_stock_and_movements() {
        let mut database = setup();
        database
            .connection
            .execute_batch(
                "CREATE TRIGGER force_purchase_stock_failure BEFORE INSERT ON stock_movements
             WHEN NEW.reference_type = 'purchase'
             BEGIN SELECT RAISE(ABORT, 'forced stock movement failure'); END;",
            )
            .expect("failure trigger installed");
        assert!(PurchaseService::create(&mut database, purchase_input(3, 175, 50)).is_err());
        let (purchases, items, supplier_payments, stock, movements): (i64, i64, i64, i64, i64) = database.connection.query_row(
            "SELECT (SELECT COUNT(*) FROM purchases), (SELECT COUNT(*) FROM purchase_items),
             (SELECT COUNT(*) FROM supplier_payments), (SELECT stock_quantity FROM products WHERE id = 1),
             (SELECT COUNT(*) FROM stock_movements WHERE reference_type = 'purchase')",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        ).expect("rollback state queryable");
        assert_eq!(
            (purchases, items, supplier_payments, stock, movements),
            (0, 0, 0, 10, 0)
        );
    }

    #[test]
    fn failed_supplier_payment_allocation_rolls_back_payment_and_allocation_rows() {
        let mut database = setup();
        let purchase = PurchaseService::create(&mut database, purchase_input(1, 100, 0))
            .expect("unpaid purchase");
        database
            .connection
            .execute_batch(
                "CREATE TRIGGER force_supplier_allocation_failure BEFORE INSERT ON purchase_payment_allocations
                 BEGIN SELECT RAISE(ABORT, 'forced allocation failure'); END;",
            )
            .expect("failure trigger installed");
        let result = SupplierPaymentService::record_payment(
            &mut database,
            SupplierPaymentInput {
                supplier_id: 1,
                amount: 40,
                payment_method: "cash".into(),
                notes: None,
                allocations: vec![],
            },
        );
        assert!(result.is_err());
        let (payments, allocations, paid): (i64, i64, i64) = database.connection.query_row(
            "SELECT (SELECT COUNT(*) FROM supplier_payments),
             (SELECT COUNT(*) FROM purchase_payment_allocations),
             (SELECT COALESCE(SUM(amount),0) FROM purchase_payment_allocations WHERE purchase_id = ?1)",
            [purchase.purchase.id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).expect("payment rollback state");
        assert_eq!((payments, allocations, paid), (0, 0, 0));
    }

    #[test]
    fn repeated_purchase_cancellation_is_rejected_without_second_reversal() {
        let mut database = setup();
        let purchase = PurchaseService::create(&mut database, purchase_input(2, 150, 50))
            .expect("purchase posts");
        let request = PurchaseCancellationInput {
            reason: "Duplicate receipt".into(),
        };
        PurchaseService::cancel(&mut database, purchase.purchase.id, request.clone())
            .expect("first cancellation succeeds");
        assert!(PurchaseService::cancel(&mut database, purchase.purchase.id, request).is_err());
        let (cancellations, reversals, movements, stock): (i64, i64, i64, i64) =
            database.connection.query_row(
                "SELECT (SELECT COUNT(*) FROM purchase_cancellations WHERE purchase_id = 1),
                 (SELECT COUNT(*) FROM purchase_payment_allocation_reversals),
                 (SELECT COUNT(*) FROM stock_movements WHERE reference_type IN ('purchase','purchase_cancellation') AND product_id = 1),
                 (SELECT stock_quantity FROM products WHERE id = 1)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            ).expect("double-cancel state");
        assert_eq!((cancellations, reversals, movements, stock), (1, 1, 2, 10));
    }

    #[test]
    fn tobacco_carton_purchase_snapshots_conversion_cost_and_reverses_exact_stock() {
        let mut database = setup();
        let tobacco = create_special_product(&mut database, "Tobacco model", "tobacco");
        let purchase = PurchaseService::create_special(
            &mut database,
            SpecialPurchaseInput {
                supplier_id: 1,
                items: vec![SpecialPurchaseItemInput {
                    product_id: tobacco,
                    quantity: "2".into(),
                    purchase_unit: Some("carton".into()),
                    unit_purchase_price: 1000,
                }],
                initial_payment: 0,
                payment_method: "cash".into(),
                notes: None,
            },
        )
        .expect("carton purchase");
        assert_eq!(purchase.purchase.total_amount, 2000);
        let item = &purchase.items[0];
        assert_eq!(
            (
                item.purchase_unit.as_str(),
                item.quantity,
                item.base_quantity,
                item.conversion_factor,
                item.cost_milli_dzd
            ),
            ("carton", 2, 400, 200, Some(2_000_000))
        );
        let (stock, cost): (i64, i64) = database
            .connection
            .query_row(
                "SELECT stock_quantity,inventory_cost_milli_dzd FROM products WHERE id=?1",
                [tobacco],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .expect("carton stock and cost");
        assert_eq!((stock, cost), (400, 2_000_000));
        PurchaseService::cancel(
            &mut database,
            purchase.purchase.id,
            PurchaseCancellationInput {
                reason: "Duplicate carton receipt".into(),
            },
        )
        .expect("purchase reverses");
        let reversed: (i64, i64) = database
            .connection
            .query_row(
                "SELECT stock_quantity,inventory_cost_milli_dzd FROM products WHERE id=?1",
                [tobacco],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .expect("reversed stock and cost");
        assert_eq!(reversed, (0, 0));
    }

    #[test]
    fn tobacco_purchase_accepts_one_and_ten_cartons_and_converts_saved_configuration_once() {
        let mut database = setup();
        let tobacco = create_special_product(&mut database, "Carton quantity model", "tobacco");
        let create = |database: &mut Database, quantity: &str, price: i64| {
            PurchaseService::create_special(
                database,
                SpecialPurchaseInput {
                    supplier_id: 1,
                    items: vec![SpecialPurchaseItemInput {
                        product_id: tobacco,
                        quantity: quantity.into(),
                        purchase_unit: Some("carton".into()),
                        unit_purchase_price: price,
                    }],
                    initial_payment: 0,
                    payment_method: "cash".into(),
                    notes: None,
                },
            )
        };

        let one_carton = create(&mut database, "1", 1_000).expect("one carton is valid");
        let one_item = &one_carton.items[0];
        assert_eq!(
            (
                one_carton.purchase.total_amount,
                one_item.quantity,
                one_item.base_quantity,
                one_item.conversion_factor,
                one_item.cost_milli_dzd,
            ),
            (1_000, 1, 200, 200, Some(1_000_000))
        );

        let ten_cartons = create(&mut database, "10", 900).expect("ten cartons are valid");
        let ten_item = &ten_cartons.items[0];
        assert_eq!(
            (
                ten_cartons.purchase.total_amount,
                ten_item.quantity,
                ten_item.base_quantity,
                ten_item.conversion_factor,
                ten_item.cost_milli_dzd,
            ),
            (9_000, 10, 2_000, 200, Some(9_000_000))
        );

        let (stock, inventory_cost, movement_quantity): (i64, i64, i64) = database
            .connection
            .query_row(
                "SELECT stock_quantity, inventory_cost_milli_dzd,
                    (SELECT SUM(quantity_change) FROM stock_movements WHERE product_id=?1 AND reference_type='purchase')
                 FROM products WHERE id=?1",
                [tobacco],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("tobacco stock valuation is queryable");
        assert_eq!(
            (stock, inventory_cost, movement_quantity),
            (2_200, 10_000_000, 2_200)
        );
    }

    #[test]
    fn tobacco_purchase_rejects_zero_negative_and_fractional_cartons_without_writes() {
        let mut database = setup();
        let tobacco = create_special_product(&mut database, "Invalid carton model", "tobacco");
        for quantity in ["0", "-1", "1.001"] {
            let result = PurchaseService::create_special(
                &mut database,
                SpecialPurchaseInput {
                    supplier_id: 1,
                    items: vec![SpecialPurchaseItemInput {
                        product_id: tobacco,
                        quantity: quantity.into(),
                        purchase_unit: Some("carton".into()),
                        unit_purchase_price: 1_000,
                    }],
                    initial_payment: 0,
                    payment_method: "cash".into(),
                    notes: None,
                },
            );
            assert!(result.is_err(), "quantity {quantity} must be rejected");
            assert_eq!(result.unwrap_err().code, "INVALID_INPUT");
        }
        let (purchases, stock): (i64, i64) = database
            .connection
            .query_row(
                "SELECT (SELECT COUNT(*) FROM purchases), stock_quantity FROM products WHERE id=?1",
                [tobacco],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("rejected requests leave database unchanged");
        assert_eq!((purchases, stock), (0, 0));
    }

    #[test]
    fn tobacco_carton_conversion_uses_the_products_saved_pack_configuration() {
        let mut database = setup();
        let tobacco = create_special_product(&mut database, "Configured carton model", "tobacco");
        ProductService::set_classification(
            &mut database,
            tobacco,
            ProductClassificationInput {
                product_type: "tobacco".into(),
                origin: Some("local".into()),
                packs_per_carton: Some(12),
                cigarettes_per_pack: Some(25),
                pack_price: Some(100),
                cigarette_price: Some(10),
                nuts_purchase_price_per_kg: None,
                nuts_selling_price_per_kg: None,
            },
        )
        .expect("custom tobacco configuration is saved");

        let purchase = PurchaseService::create_special(
            &mut database,
            SpecialPurchaseInput {
                supplier_id: 1,
                items: vec![SpecialPurchaseItemInput {
                    product_id: tobacco,
                    quantity: "1".into(),
                    purchase_unit: Some("carton".into()),
                    unit_purchase_price: 1_500,
                }],
                initial_payment: 0,
                payment_method: "cash".into(),
                notes: None,
            },
        )
        .expect("one configured carton posts");

        assert_eq!(
            (
                purchase.purchase.total_amount,
                purchase.items[0].base_quantity,
                purchase.items[0].conversion_factor,
                purchase.items[0].cost_milli_dzd,
            ),
            (1_500, 300, 300, Some(1_500_000))
        );
    }

    #[test]
    fn fractional_nuts_purchase_keeps_milli_dzd_inventory_cost_and_invoice_rounding_explicit() {
        let mut database = setup();
        let nuts = create_special_product(&mut database, "Nuts model", "nuts");
        let purchase = PurchaseService::create_special(
            &mut database,
            SpecialPurchaseInput {
                supplier_id: 1,
                items: vec![SpecialPurchaseItemInput {
                    product_id: nuts,
                    quantity: "0.125".into(),
                    purchase_unit: Some("kg".into()),
                    unit_purchase_price: 801,
                }],
                initial_payment: 0,
                payment_method: "cash".into(),
                notes: None,
            },
        )
        .expect("fractional kilogram purchase");
        let item = &purchase.items[0];
        assert_eq!(
            (
                purchase.purchase.total_amount,
                item.base_quantity,
                item.subtotal,
                item.cost_milli_dzd,
                item.rounding_adjustment_milli_dzd
            ),
            (100, 125, 100, Some(100_125), Some(-125))
        );
        let (stock, inventory_cost): (i64, i64) = database
            .connection
            .query_row(
                "SELECT stock_quantity,inventory_cost_milli_dzd FROM products WHERE id=?1",
                [nuts],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .expect("fractional inventory cost");
        assert_eq!((stock, inventory_cost), (125, 100_125));
    }
}
