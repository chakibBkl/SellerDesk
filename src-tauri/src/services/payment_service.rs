use std::collections::BTreeMap;

use crate::{
    database::Database,
    error::AppError,
    models::{
        AllocationInput, ApplyCreditInput, CustomerPayment, OutstandingSale,
        PaymentAllocationDetail, RecordPaymentInput,
    },
    repositories::{CustomerRepository, PaymentRepository, SaleRepository},
    services::management_security_service::insert_management_audit,
};

pub struct PaymentService;

impl PaymentService {
    pub fn record_payment(
        database: &mut Database,
        input: RecordPaymentInput,
    ) -> Result<CustomerPayment, AppError> {
        Self::record_payment_with_policy(database, input, false)
    }

    pub fn record_debt_payment(
        database: &mut Database,
        input: RecordPaymentInput,
    ) -> Result<CustomerPayment, AppError> {
        if !input.allocations.is_empty() {
            return Err(AppError::validation(
                "Debt collection payments must use FIFO allocation.",
            ));
        }
        Self::record_payment_with_policy(database, input, true)
    }

    fn record_payment_with_policy(
        database: &mut Database,
        input: RecordPaymentInput,
        reject_excess: bool,
    ) -> Result<CustomerPayment, AppError> {
        let payment_id = database.transaction(|transaction| {
            let customer = CustomerRepository::get(transaction, input.customer_id)?
                .ok_or_else(|| AppError::not_found("Customer"))?;
            if customer.archived_at.is_some() {
                return Err(AppError::validation(
                    "Archived customers cannot receive payments.",
                ));
            }
            if input.amount <= 0 {
                return Err(AppError::validation(
                    "Payment amount must be a positive whole DZD amount.",
                ));
            }

            let outstanding = if input.allocations.is_empty() || reject_excess {
                Some(SaleRepository::list_outstanding_for_customer(
                    transaction,
                    input.customer_id,
                )?)
            } else {
                None
            };

            if reject_excess {
                let summary =
                    CustomerRepository::financial_summary(transaction, input.customer_id)?;
                if input.amount > summary.amount_due {
                    return Err(AppError::validation(
                        "Payment amount cannot exceed the customer's outstanding debt.",
                    ));
                }
            }

            let allocations = if input.allocations.is_empty() {
                fifo_allocate(
                    input.amount,
                    outstanding.as_ref().expect("outstanding sales were loaded"),
                )?
            } else {
                validate_manual_allocations(
                    transaction,
                    input.customer_id,
                    input.amount,
                    &input.allocations,
                )?
            };

            let payment_id = PaymentRepository::insert(
                transaction,
                Some(input.customer_id),
                input.amount,
                "cash",
                input.notes.as_deref(),
            )?;

            for alloc in &allocations {
                PaymentRepository::insert_allocation(
                    transaction,
                    payment_id,
                    alloc.sale_id,
                    alloc.amount,
                )?;
            }
            insert_management_audit(transaction,"record_customer_payment","payment",Some(payment_id),None,Some(serde_json::json!({"customerId":input.customer_id,"amountDzd":input.amount,"allocations":allocations})),None)?;

            Ok(payment_id)
        })?;

        PaymentRepository::get_with_allocations(&database.connection, payment_id)?
            .ok_or_else(|| AppError::not_found("Payment"))
    }

    pub fn apply_credit(
        database: &mut Database,
        input: ApplyCreditInput,
    ) -> Result<Vec<PaymentAllocationDetail>, AppError> {
        let results = database.transaction(|transaction| {
            let customer = CustomerRepository::get(transaction, input.customer_id)?
                .ok_or_else(|| AppError::not_found("Customer"))?;
            if customer.archived_at.is_some() {
                return Err(AppError::validation(
                    "Archived customers cannot have credit applied.",
                ));
            }

            let summary = CustomerRepository::financial_summary(transaction, input.customer_id)?;
            let available_credit = summary.unallocated_amount;
            let audit_credit_before=available_credit;

            let outstanding =
                SaleRepository::list_outstanding_for_customer(transaction, input.customer_id)?;

            let requested_allocations = if input.allocations.is_empty() {
                fifo_allocate(available_credit, &outstanding)?
            } else {
                input.allocations.clone()
            };

            if requested_allocations.is_empty() {
                return Err(AppError::validation(
                    "There is no outstanding balance or available credit to apply.",
                ));
            }

            let total_requested: i64 = requested_allocations
                .iter()
                .try_fold(0i64, |acc, a| acc.checked_add(a.amount))
                .ok_or_else(|| {
                    AppError::validation(
                        "The requested credit allocation is outside the supported range.",
                    )
                })?;
            if total_requested <= 0 {
                return Err(AppError::validation(
                    "Allocation amounts must be positive whole DZD amounts.",
                ));
            }
            if total_requested > available_credit {
                return Err(AppError::validation(
                    "Insufficient available credit for the requested allocations.",
                ));
            }

            let mut seen_sales = std::collections::HashSet::new();
            let mut remaining: BTreeMap<i64, i64> = BTreeMap::new();
            for alloc in &requested_allocations {
                if alloc.amount <= 0 {
                    return Err(AppError::validation(
                        "Allocation amount must be a positive whole DZD amount.",
                    ));
                }
                if !seen_sales.insert(alloc.sale_id) {
                    return Err(AppError::validation(
                        "Duplicate sale allocation is not allowed.",
                    ));
                }
                remaining.insert(alloc.sale_id, alloc.amount);
            }

            for (sale_id, amount) in &remaining {
                let sale = outstanding
                    .iter()
                    .find(|s| s.id == *sale_id)
                    .ok_or_else(|| {
                        AppError::validation("Sale is not outstanding for this customer.")
                    })?;
                if *amount > sale.remaining_amount {
                    return Err(AppError::validation(
                        "Allocation exceeds the sale's outstanding balance.",
                    ));
                }
            }

            let payments = PaymentRepository::list_by_customer(transaction, input.customer_id)?;
            let mut results: Vec<PaymentAllocationDetail> = Vec::new();

            for payment in &payments {
                let mut unallocated = payment.unallocated_amount;
                if unallocated <= 0 {
                    continue;
                }

                let mut sale_ids: Vec<i64> = remaining.keys().cloned().collect();
                sale_ids.sort();

                for sale_id in &sale_ids {
                    if unallocated <= 0 {
                        break;
                    }
                    let need = *remaining.get(sale_id).unwrap_or(&0);
                    if need <= 0 {
                        continue;
                    }
                    if payment.allocations.iter().any(|a| a.sale_id == *sale_id) {
                        continue;
                    }

                    let allocate = unallocated.min(need);
                    let alloc_id = PaymentRepository::insert_allocation(
                        transaction,
                        payment.id,
                        *sale_id,
                        allocate,
                    )?;

                    // Get sale number for the result
                    let sale = outstanding
                        .iter()
                        .find(|s| s.id == *sale_id)
                        .cloned()
                        .unwrap_or(OutstandingSale {
                            id: *sale_id,
                            sale_number: String::new(),
                            total_amount: 0,
                            paid_amount: 0,
                            remaining_amount: 0,
                            created_at: String::new(),
                        });

                    remaining.insert(*sale_id, need - allocate);
                    unallocated -= allocate;

                    results.push(PaymentAllocationDetail {
                        id: alloc_id,
                        sale_id: *sale_id,
                        sale_number: sale.sale_number,
                        amount: allocate,
                    });
                }
            }

            let remaining_total: i64 = remaining.values().sum();
            if remaining_total > 0 {
                return Err(AppError::validation(
                    "Unable to allocate the full requested credit amount.",
                ));
            }

            insert_management_audit(transaction,"apply_customer_credit","payment_allocation",None,Some(serde_json::json!({"customerId":input.customer_id,"unallocatedCreditDzd":audit_credit_before})),Some(serde_json::json!({"allocations":results})),None)?;
            Ok(results)
        })?;

        Ok(results)
    }

    pub fn get_payment_detail(
        database: &Database,
        payment_id: i64,
    ) -> Result<CustomerPayment, AppError> {
        PaymentRepository::get_with_allocations(&database.connection, payment_id)?
            .ok_or_else(|| AppError::not_found("Payment"))
    }
}

fn fifo_allocate(
    mut amount: i64,
    outstanding: &[OutstandingSale],
) -> Result<Vec<AllocationInput>, AppError> {
    let mut allocations = Vec::new();
    for sale in outstanding {
        if amount <= 0 {
            break;
        }
        let allocate = amount.min(sale.remaining_amount);
        if allocate > 0 {
            allocations.push(AllocationInput {
                sale_id: sale.id,
                amount: allocate,
            });
            amount = amount.checked_sub(allocate).ok_or_else(|| {
                AppError::validation("The payment allocation is outside the supported range.")
            })?;
        }
    }
    // Excess amount becomes unallocated customer credit; no allocation needed for remainder.
    Ok(allocations)
}

fn validate_manual_allocations(
    connection: &rusqlite::Connection,
    customer_id: i64,
    payment_amount: i64,
    allocations: &[AllocationInput],
) -> Result<Vec<AllocationInput>, AppError> {
    if allocations.is_empty() {
        return Err(AppError::validation("At least one allocation is required."));
    }

    let mut seen_sales = std::collections::HashSet::new();
    let mut total: i64 = 0;
    let outstanding = SaleRepository::list_outstanding_for_customer(connection, customer_id)?;

    for alloc in allocations {
        if alloc.amount <= 0 {
            return Err(AppError::validation(
                "Allocation amount must be a positive whole DZD amount.",
            ));
        }
        if !seen_sales.insert(alloc.sale_id) {
            return Err(AppError::validation(
                "Duplicate sale allocation is not allowed.",
            ));
        }
        let sale = outstanding
            .iter()
            .find(|s| s.id == alloc.sale_id)
            .ok_or_else(|| AppError::validation("Sale is not outstanding for this customer."))?;
        if alloc.amount > sale.remaining_amount {
            return Err(AppError::validation(
                "Allocation exceeds the sale's outstanding balance.",
            ));
        }
        total = total.checked_add(alloc.amount).ok_or_else(|| {
            AppError::validation("The total allocation is outside the supported range.")
        })?;
    }

    if total > payment_amount {
        return Err(AppError::validation(
            "Total allocation cannot exceed the payment amount.",
        ));
    }

    Ok(allocations.to_vec())
}

#[cfg(test)]
mod tests {
    use crate::{
        database::Database,
        models::{
            AllocationInput, ApplyCreditInput, CustomerInput, ProductCreateInput,
            RecordPaymentInput, SaleInput, SaleItemInput,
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

    #[test]
    fn customer_financial_summary_derives_totals_and_status() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);
        let customer = create_customer(&mut database, "Ahmed");

        // Two sales: 2000 and 3000
        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 2)], 0),
        )
        .expect("sale 1");
        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 3)], 0),
        )
        .expect("sale 2");

        // No payments yet: unpaid
        let summary = CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(summary.total_purchases, 5000);
        assert_eq!(summary.total_payments, 0);
        assert_eq!(summary.amount_due, 5000);
        assert_eq!(summary.available_credit, 0);
        assert_eq!(summary.payment_status, "unpaid");

        // Record a payment of 4000 with manual allocation: 2000 to sale 1, 2000 to sale 2
        let sales = SaleService::list(&database, String::new(), "all".into()).expect("list sales");
        let sale_ids: Vec<i64> = sales.iter().map(|s| s.id).collect();

        let payment = PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 4000,
                notes: None,
                allocations: vec![
                    AllocationInput {
                        sale_id: sale_ids[0],
                        amount: 2000,
                    },
                    AllocationInput {
                        sale_id: sale_ids[1],
                        amount: 2000,
                    },
                ],
            },
        )
        .expect("payment records");

        assert_eq!(payment.allocated_amount, 4000);
        assert_eq!(payment.unallocated_amount, 0);

        let summary = CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(summary.total_purchases, 5000);
        assert_eq!(summary.total_payments, 4000);
        assert_eq!(summary.amount_due, 1000);
        assert_eq!(summary.available_credit, 0);
        assert_eq!(summary.payment_status, "partially_paid");
    }

    #[test]
    fn debt_collection_allocates_across_multiple_outstanding_sales_oldest_first() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);
        let customer = create_customer(&mut database, "FIFO customer");

        // Create three sales with no initial payment
        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 2)], 0),
        )
        .expect("sale 1");
        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 3)], 0),
        )
        .expect("sale 2");
        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 0),
        )
        .expect("sale 3");

        // Pay 4000 with FIFO (empty allocations)
        let sales_before =
            SaleService::list(&database, String::new(), "all".into()).expect("list sales");
        let mut sale_ids: Vec<i64> = sales_before.iter().map(|s| s.id).collect();
        sale_ids.sort();

        let payment = PaymentService::record_debt_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 4000,
                notes: None,
                allocations: vec![],
            },
        )
        .expect("FIFO payment records");

        // Sale 1: 2000 fully paid, Sale 2: 2000 of 3000 paid, Sale 3: 0 paid
        assert_eq!(payment.allocations.len(), 2);
        assert_eq!(payment.allocations[0].sale_id, sale_ids[0]);
        assert_eq!(payment.allocations[0].amount, 2000);
        assert_eq!(payment.allocations[1].sale_id, sale_ids[1]);
        assert_eq!(payment.allocations[1].amount, 2000);
        assert_eq!(payment.unallocated_amount, 0);

        let summary = CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(summary.payment_status, "partially_paid");
        assert_eq!(summary.amount_due, 2000);
    }

    #[test]
    fn debt_collection_full_payment_clears_existing_customer_debt() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Debt item", 3900, 2000, 2);
        let customer = create_customer(&mut database, "Full payment customer");
        let sale = SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 2)], 0),
        )
        .expect("debt sale creates");

        let payment = PaymentService::record_debt_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 7800,
                notes: None,
                allocations: vec![],
            },
        )
        .expect("full debt payment records");

        let summary = CustomerService::financial_summary(&database, customer.id).expect("summary");
        let sales = SaleService::list(&database, String::new(), "all".into()).expect("sales list");
        assert_eq!(payment.amount, 7800);
        assert_eq!(payment.allocated_amount, 7800);
        assert_eq!(payment.unallocated_amount, 0);
        assert_eq!(payment.allocations.len(), 1);
        assert_eq!(payment.allocations[0].sale_id, sale.sale.id);
        assert_eq!(summary.amount_due, 0);
        assert_eq!(summary.payment_status, "fully_paid");
        assert_eq!(sales[0].total_amount, 7800);
        assert_eq!(sales[0].paid_amount, 7800);
    }

    #[test]
    fn debt_collection_partial_payment_recalculates_remaining_balance() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Debt item", 3900, 2000, 2);
        let customer = create_customer(&mut database, "Partial payment customer");
        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 2)], 0),
        )
        .expect("debt sale creates");

        let payment = PaymentService::record_debt_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 3000,
                notes: None,
                allocations: vec![],
            },
        )
        .expect("partial debt payment records");

        let summary = CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(payment.allocated_amount, 3000);
        assert_eq!(payment.unallocated_amount, 0);
        assert_eq!(summary.amount_due, 4800);
        assert_eq!(summary.payment_status, "partially_paid");
    }

    #[test]
    fn debt_collection_rejects_stale_overpayment_without_creating_a_payment() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Debt item", 3900, 2000, 2);
        let customer = create_customer(&mut database, "Overpayment customer");
        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 2)], 0),
        )
        .expect("debt sale creates");

        let result = PaymentService::record_debt_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 7801,
                notes: None,
                allocations: vec![],
            },
        );

        assert!(result.is_err());
        let summary = CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(summary.total_payments, 0);
        assert_eq!(summary.amount_due, 7800);
    }

    #[test]
    fn excess_payment_becomes_unallocated_credit() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);
        let customer = create_customer(&mut database, "Credit customer");

        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 0),
        )
        .expect("sale");

        let sales = SaleService::list(&database, String::new(), "all".into()).expect("list sales");
        let sale_id = sales[0].id;

        // Pay 5000 on a 1000 sale
        let payment = PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 5000,
                notes: None,
                allocations: vec![AllocationInput {
                    sale_id,
                    amount: 1000,
                }],
            },
        )
        .expect("payment records");

        assert_eq!(payment.allocated_amount, 1000);
        assert_eq!(payment.unallocated_amount, 4000);

        let summary = CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(summary.total_purchases, 1000);
        assert_eq!(summary.total_payments, 5000);
        assert_eq!(summary.amount_due, 0);
        assert_eq!(summary.available_credit, 4000);
        assert_eq!(summary.payment_status, "fully_paid");
    }

    #[test]
    fn apply_credit_uses_existing_unallocated_amounts() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);
        let customer = create_customer(&mut database, "Credit apply customer");

        // Record a payment of 5000 before any sale exists; it becomes unallocated credit.
        let payment = PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 5000,
                notes: None,
                allocations: vec![],
            },
        )
        .expect("credit payment");

        assert_eq!(payment.unallocated_amount, 5000);

        // Create two outstanding sales; existing credit is not auto-applied.
        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 0),
        )
        .expect("sale 1");
        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 2)], 0),
        )
        .expect("sale 2");

        let summary_before =
            CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(summary_before.available_credit, 5000);

        // Apply credit: 1000 to sale 1, 2000 to sale 2
        let sales_before =
            SaleService::list(&database, String::new(), "all".into()).expect("list sales");
        let mut sale_ids: Vec<i64> = sales_before.iter().map(|s| s.id).collect();
        sale_ids.sort();

        let allocations = PaymentService::apply_credit(
            &mut database,
            ApplyCreditInput {
                customer_id: customer.id,
                allocations: vec![
                    AllocationInput {
                        sale_id: sale_ids[0],
                        amount: 1000,
                    },
                    AllocationInput {
                        sale_id: sale_ids[1],
                        amount: 2000,
                    },
                ],
            },
        )
        .expect("credit applies");

        assert_eq!(allocations.len(), 2);
        assert_eq!(allocations[0].amount, 1000);
        assert_eq!(allocations[1].amount, 2000);

        // No new payment record was created
        let summary = CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(summary.total_payments, 5000);
        assert_eq!(summary.available_credit, 2000);
        assert_eq!(summary.unallocated_amount, 2000);
        assert_eq!(summary.payment_status, "fully_paid");

        // Original payment amount unchanged
        let detail =
            PaymentService::get_payment_detail(&database, payment.id).expect("payment detail");
        assert_eq!(detail.amount, 5000);
    }

    #[test]
    fn apply_credit_to_sale_created_after_overpayment() {
        let mut database = Database::in_memory().expect("database initializes");
        let big = create_product(&mut database, "Big", 1000, 600, 10);
        let small = create_product(&mut database, "Small", 500, 300, 10);
        let customer = create_customer(&mut database, "Advance credit customer");

        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(big.id, 1)], 0),
        )
        .expect("sale 1");
        let sales = SaleService::list(&database, String::new(), "all".into()).expect("list sales");
        let sale1_id = sales[0].id;

        // Overpay sale 1 by 500; the excess becomes unallocated credit.
        let payment = PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 1500,
                notes: None,
                allocations: vec![AllocationInput {
                    sale_id: sale1_id,
                    amount: 1000,
                }],
            },
        )
        .expect("overpayment");
        assert_eq!(payment.unallocated_amount, 500);

        // A newer sale appears; existing credit is not auto-applied to it.
        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(small.id, 1)], 0),
        )
        .expect("sale 2");

        let before = CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(before.unallocated_amount, 500);
        assert_eq!(before.remaining_debt, 500);
        assert_eq!(before.available_credit, 0);

        // Explicitly apply the unallocated credit to the newer sale.
        let applied = PaymentService::apply_credit(
            &mut database,
            ApplyCreditInput {
                customer_id: customer.id,
                allocations: vec![],
            },
        )
        .expect("credit applies");
        assert_eq!(applied.len(), 1);
        assert_eq!(applied[0].amount, 500);

        let after = CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(after.unallocated_amount, 0);
        assert_eq!(after.remaining_debt, 0);
        assert_eq!(after.payment_status, "fully_paid");
    }

    #[test]
    fn reject_cross_customer_allocation() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);
        let customer_a = create_customer(&mut database, "Customer A");
        let customer_b = create_customer(&mut database, "Customer B");

        SaleService::create(
            &mut database,
            sale_input(Some(customer_a.id), vec![item(product.id, 1)], 0),
        )
        .expect("sale A");

        let sales = SaleService::list(&database, String::new(), "all".into()).expect("list sales");
        let sale_id = sales[0].id;

        // Customer B tries to pay for Customer A's sale
        let error = PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer_b.id,
                amount: 1000,
                notes: None,
                allocations: vec![AllocationInput {
                    sale_id,
                    amount: 1000,
                }],
            },
        )
        .unwrap_err();
        assert_eq!(error.code, "INVALID_INPUT");
    }

    #[test]
    fn payment_and_allocation_are_immutable() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);
        let customer = create_customer(&mut database, "Immutable customer");

        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 0),
        )
        .expect("sale");

        let sales = SaleService::list(&database, String::new(), "all".into()).expect("list sales");
        let sale_id = sales[0].id;

        let payment = PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 1000,
                notes: None,
                allocations: vec![AllocationInput {
                    sale_id,
                    amount: 1000,
                }],
            },
        )
        .expect("payment");

        let alloc_id = payment.allocations[0].id;

        assert!(
            database
                .connection
                .execute("UPDATE payments SET amount = 1 WHERE id = ?1", [payment.id])
                .is_err()
        );
        assert!(
            database
                .connection
                .execute("DELETE FROM payments WHERE id = ?1", [payment.id])
                .is_err()
        );
        assert!(
            database
                .connection
                .execute(
                    "UPDATE payment_allocations SET amount = 1 WHERE id = ?1",
                    [alloc_id],
                )
                .is_err()
        );
        assert!(
            database
                .connection
                .execute("DELETE FROM payment_allocations WHERE id = ?1", [alloc_id])
                .is_err()
        );
    }

    #[test]
    fn archived_customer_history_preserved() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);
        let customer = create_customer(&mut database, "Archived customer");

        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 0),
        )
        .expect("sale");

        let sales = SaleService::list(&database, String::new(), "all".into()).expect("list sales");
        let sale_id = sales[0].id;

        PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 500,
                notes: None,
                allocations: vec![AllocationInput {
                    sale_id,
                    amount: 500,
                }],
            },
        )
        .expect("payment");

        CustomerService::set_archived(&mut database, customer.id, true).expect("archive");

        // History still accessible
        let summary = CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(summary.total_purchases, 1000);
        assert_eq!(summary.total_payments, 500);

        let detail = PaymentService::get_payment_detail(&database, 1).expect("payment detail");
        assert_eq!(detail.allocations.len(), 1);
    }

    #[test]
    fn record_payment_rejects_insufficient_allocation() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);
        let customer = create_customer(&mut database, "Validation customer");

        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 0),
        )
        .expect("sale");

        let sales = SaleService::list(&database, String::new(), "all".into()).expect("list sales");
        let sale_id = sales[0].id;

        // Allocate more than the sale's balance
        let error = PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 2000,
                notes: None,
                allocations: vec![AllocationInput {
                    sale_id,
                    amount: 1500,
                }],
            },
        )
        .unwrap_err();
        assert_eq!(error.code, "INVALID_INPUT");
    }

    #[test]
    fn record_payment_transaction_rolls_back_on_failure() {
        let mut database = Database::in_memory().expect("database initializes");
        let product = create_product(&mut database, "Widget", 1000, 600, 10);
        let customer = create_customer(&mut database, "Rollback customer");

        SaleService::create(
            &mut database,
            sale_input(Some(customer.id), vec![item(product.id, 1)], 0),
        )
        .expect("sale");

        let sales = SaleService::list(&database, String::new(), "all".into()).expect("list sales");
        let sale_id = sales[0].id;

        // Force a trigger failure on payment_allocations insert
        database
            .connection
            .execute_batch(
                "CREATE TRIGGER test_fail_allocation
                 BEFORE INSERT ON payment_allocations
                 BEGIN
                     SELECT RAISE(ABORT, 'forced allocation failure');
                 END;",
            )
            .expect("trigger");

        let error = PaymentService::record_payment(
            &mut database,
            RecordPaymentInput {
                customer_id: customer.id,
                amount: 1000,
                notes: None,
                allocations: vec![AllocationInput {
                    sale_id,
                    amount: 1000,
                }],
            },
        )
        .unwrap_err();
        assert_eq!(error.code, "DATABASE_ERROR");

        // Payment and sale should be unchanged
        let count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM payments", [], |row| row.get(0))
            .expect("payment count");
        assert_eq!(count, 0);
        let alloc_count: i64 = database
            .connection
            .query_row("SELECT COUNT(*) FROM payment_allocations", [], |row| {
                row.get(0)
            })
            .expect("allocation count");
        assert_eq!(alloc_count, 0);
    }

    #[test]
    fn customer_with_no_purchases_shows_empty_state() {
        let mut database = Database::in_memory().expect("database initializes");
        let customer = create_customer(&mut database, "No purchases");

        let summary = CustomerService::financial_summary(&database, customer.id).expect("summary");
        assert_eq!(summary.total_purchases, 0);
        assert_eq!(summary.total_payments, 0);
        assert_eq!(summary.amount_due, 0);
        assert_eq!(summary.available_credit, 0);
        assert_eq!(summary.payment_status, "no_purchases");
    }
}
