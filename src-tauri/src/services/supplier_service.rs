use crate::{
    database::Database,
    error::AppError,
    models::{Supplier, SupplierFinancialSummary, SupplierInput, SupplierListItem},
    repositories::SupplierRepository,
    services::management_security_service::insert_management_audit,
};

pub struct SupplierService;

impl SupplierService {
    pub fn list(
        database: &Database,
        search: String,
        status: String,
    ) -> Result<Vec<Supplier>, AppError> {
        validate_status(&status)?;
        SupplierRepository::list(&database.connection, search.trim(), &status)
    }

    pub fn list_with_summary(
        database: &Database,
        search: String,
        status: String,
    ) -> Result<Vec<SupplierListItem>, AppError> {
        validate_status(&status)?;
        SupplierRepository::list_with_summary(&database.connection, search.trim(), &status)
    }

    pub fn get(database: &Database, id: i64) -> Result<Supplier, AppError> {
        validate_id(id)?;
        SupplierRepository::get(&database.connection, id)?
            .ok_or_else(|| AppError::not_found("Supplier"))
    }

    pub fn financial_summary(
        database: &Database,
        id: i64,
    ) -> Result<SupplierFinancialSummary, AppError> {
        validate_id(id)?;
        SupplierRepository::financial_summary(&database.connection, id)?
            .ok_or_else(|| AppError::not_found("Supplier"))
    }

    pub fn create(database: &mut Database, input: SupplierInput) -> Result<Supplier, AppError> {
        let input = validate_input(input)?;
        let id = database.transaction(|transaction| {
            let id = SupplierRepository::insert(
                transaction,
                &input.name,
                input.phone.as_deref(),
                input.address.as_deref(),
                input.notes.as_deref(),
            )?;
            let after = SupplierRepository::get(transaction, id)?
                .ok_or_else(|| AppError::not_found("Supplier"))?;
            insert_management_audit(
                transaction,
                "create_supplier",
                "supplier",
                Some(id),
                None,
                Some(
                    serde_json::to_value(after)
                        .map_err(|e| AppError::invalid_state(e.to_string()))?,
                ),
                None,
            )?;
            Ok(id)
        })?;
        Self::get(database, id)
    }

    pub fn update(
        database: &mut Database,
        id: i64,
        input: SupplierInput,
    ) -> Result<Supplier, AppError> {
        validate_id(id)?;
        let input = validate_input(input)?;
        let changed = database.transaction(|transaction| {
            let before = SupplierRepository::get(transaction, id)?
                .ok_or_else(|| AppError::not_found("Supplier"))?;
            let changed = SupplierRepository::update(
                transaction,
                id,
                &input.name,
                input.phone.as_deref(),
                input.address.as_deref(),
                input.notes.as_deref(),
            )?;
            let after = SupplierRepository::get(transaction, id)?
                .ok_or_else(|| AppError::not_found("Supplier"))?;
            insert_management_audit(
                transaction,
                "update_supplier",
                "supplier",
                Some(id),
                Some(
                    serde_json::to_value(before)
                        .map_err(|e| AppError::invalid_state(e.to_string()))?,
                ),
                Some(
                    serde_json::to_value(after)
                        .map_err(|e| AppError::invalid_state(e.to_string()))?,
                ),
                None,
            )?;
            Ok(changed)
        })?;
        if !changed {
            return Err(AppError::not_found("Supplier"));
        }
        Self::get(database, id)
    }

    pub fn set_archived(
        database: &mut Database,
        id: i64,
        archived: bool,
    ) -> Result<Supplier, AppError> {
        validate_id(id)?;
        let changed = database.transaction(|transaction| {
            let before = SupplierRepository::get(transaction, id)?
                .ok_or_else(|| AppError::not_found("Supplier"))?;
            let changed = SupplierRepository::set_archived(transaction, id, archived)?;
            let after = SupplierRepository::get(transaction, id)?
                .ok_or_else(|| AppError::not_found("Supplier"))?;
            insert_management_audit(
                transaction,
                if archived {
                    "archive_supplier"
                } else {
                    "reactivate_supplier"
                },
                "supplier",
                Some(id),
                Some(
                    serde_json::to_value(before)
                        .map_err(|e| AppError::invalid_state(e.to_string()))?,
                ),
                Some(
                    serde_json::to_value(after)
                        .map_err(|e| AppError::invalid_state(e.to_string()))?,
                ),
                None,
            )?;
            Ok(changed)
        })?;
        if !changed {
            return Err(AppError::not_found("Supplier"));
        }
        Self::get(database, id)
    }
}

struct ValidatedSupplier {
    name: String,
    phone: Option<String>,
    address: Option<String>,
    notes: Option<String>,
}

fn validate_input(input: SupplierInput) -> Result<ValidatedSupplier, AppError> {
    let name = input.name.trim().to_owned();
    if name.is_empty() {
        return Err(AppError::validation("Supplier name is required."));
    }
    Ok(ValidatedSupplier {
        name,
        phone: clean_optional(input.phone),
        address: clean_optional(input.address),
        notes: clean_optional(input.notes),
    })
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value.and_then(|value| {
        let value = value.trim().to_owned();
        (!value.is_empty()).then_some(value)
    })
}

fn validate_status(status: &str) -> Result<(), AppError> {
    if matches!(status, "all" | "active" | "archived") {
        Ok(())
    } else {
        Err(AppError::validation("Supplier status filter is invalid."))
    }
}

fn validate_id(id: i64) -> Result<(), AppError> {
    if id > 0 {
        Ok(())
    } else {
        Err(AppError::validation("Supplier ID must be positive."))
    }
}

#[cfg(test)]
mod tests {
    use super::SupplierService;
    use crate::{
        database::Database,
        models::{
            ProductCreateInput, PurchaseInput, PurchaseItemInput, SupplierInput,
            SupplierPaymentInput,
        },
        services::{ProductService, PurchaseService, SupplierPaymentService},
    };

    #[test]
    fn supplier_profiles_can_be_created_edited_archived_and_reactivated() {
        let mut database = Database::in_memory().expect("database initializes");
        let supplier = SupplierService::create(
            &mut database,
            SupplierInput {
                name: "  North Supply  ".into(),
                phone: Some(" 555 ".into()),
                address: None,
                notes: None,
            },
        )
        .expect("supplier created");
        assert_eq!(supplier.name, "North Supply");
        assert_eq!(supplier.phone.as_deref(), Some("555"));

        let edited = SupplierService::update(
            &mut database,
            supplier.id,
            SupplierInput {
                name: "North Supply SARL".into(),
                phone: None,
                address: Some("Algiers".into()),
                notes: None,
            },
        )
        .expect("supplier edited");
        assert_eq!(edited.name, "North Supply SARL");
        assert_eq!(edited.address.as_deref(), Some("Algiers"));

        let archived = SupplierService::set_archived(&mut database, supplier.id, true)
            .expect("supplier archived");
        assert!(archived.archived_at.is_some());
        assert!(
            SupplierService::list(&database, String::new(), "active".into())
                .expect("active list")
                .is_empty()
        );
        assert_eq!(
            SupplierService::list(&database, String::new(), "archived".into())
                .expect("archived list")
                .len(),
            1
        );

        let reactivated = SupplierService::set_archived(&mut database, supplier.id, false)
            .expect("supplier reactivated");
        assert!(reactivated.archived_at.is_none());
        assert_eq!(
            SupplierService::list(&database, "North".into(), "active".into())
                .expect("search")
                .len(),
            1
        );
    }

    #[test]
    fn supplier_account_and_purchase_history_queries_load_existing_transactions() {
        let mut database = Database::in_memory().expect("database initializes");
        let supplier = SupplierService::create(
            &mut database,
            SupplierInput {
                name: "History supplier".into(),
                phone: None,
                address: None,
                notes: None,
            },
        )
        .expect("supplier");
        let product = ProductService::create(
            &mut database,
            ProductCreateInput {
                name: "History product".into(),
                description: None,
                price: 100,
                purchase_price: 40,
                initial_stock: 0,
                min_stock_threshold: 0,
            },
        )
        .expect("product");
        let purchase = PurchaseService::create(
            &mut database,
            PurchaseInput {
                supplier_id: supplier.id,
                items: vec![PurchaseItemInput {
                    product_id: product.id,
                    quantity: 2,
                    unit_purchase_price: 40,
                }],
                initial_payment: 0,
                payment_method: "cash".into(),
                notes: None,
            },
        )
        .expect("purchase");
        SupplierPaymentService::record_payment(
            &mut database,
            SupplierPaymentInput {
                supplier_id: supplier.id,
                amount: 30,
                payment_method: "cash".into(),
                notes: None,
                allocations: Vec::new(),
            },
        )
        .expect("supplier payment");

        let suppliers =
            SupplierService::list_with_summary(&database, "History".into(), "active".into())
                .expect("supplier list with summary");
        assert_eq!(suppliers.len(), 1);
        assert_eq!(
            (
                suppliers[0].total_purchases,
                suppliers[0].total_payments,
                suppliers[0].amount_due
            ),
            (80, 30, 50)
        );
        let purchases =
            PurchaseService::list(&database, String::new(), "all".into(), Some(supplier.id))
                .expect("filtered purchase history");
        assert_eq!(purchases.len(), 1);
        assert_eq!(purchases[0].id, purchase.purchase.id);
        let payments = SupplierPaymentService::list_for_supplier(&database, supplier.id)
            .expect("payment history");
        assert_eq!(payments.len(), 1);
        assert_eq!(
            (
                payments[0].amount,
                payments[0].allocated_amount,
                payments[0].unallocated_amount
            ),
            (30, 30, 0)
        );
    }
}
