use rusqlite::{Connection, OptionalExtension, Transaction};

use crate::{
    database::Database,
    error::AppError,
    models::{
        ConfigureFlexyWalletInput, FlexyCancellationInput, FlexyManualTransaction,
        FlexyManualTransactionInput, FlexyRecharge, FlexyRechargeInput, FlexyReplenishment,
        FlexyReplenishmentInput, FlexySettingsInput, FlexySummary,
    },
    repositories::FlexyRepository,
    services::{management_security_service::insert_management_audit, phase3_math::flexy_margin},
};

pub struct FlexyService;

impl FlexyService {
    pub fn create_manual_transaction(
        db: &mut Database,
        input: FlexyManualTransactionInput,
    ) -> Result<FlexyManualTransaction, AppError> {
        if input.amount_dzd < 0 || input.profit_dzd < 0 {
            return Err(AppError::validation(
                "Flexy amount and profit must be non-negative whole DZD values.",
            ));
        }
        let total = input
            .amount_dzd
            .checked_add(input.profit_dzd)
            .ok_or_else(|| {
                AppError::validation("The Flexy collected total exceeds the supported range.")
            })?;
        db.transaction(|tx| {
            let transaction =
                FlexyRepository::insert(tx, input.amount_dzd, input.profit_dzd, total)?;
            insert_management_audit(
                tx,
                "create_flexy_manual_transaction",
                "flexy_manual_transaction",
                Some(transaction.id),
                None,
                Some(
                    serde_json::to_value(&transaction)
                        .map_err(|e| AppError::invalid_state(e.to_string()))?,
                ),
                None,
            )?;
            Ok(transaction)
        })
    }

    pub fn list_manual_transactions(
        db: &Database,
        start: &str,
        end: &str,
    ) -> Result<Vec<FlexyManualTransaction>, AppError> {
        super::super::repositories::date_range::validate_range(start, end)?;
        FlexyRepository::list(&db.connection, start, end)
    }

    pub fn settings(db: &Database) -> Result<crate::models::FlexySettings, AppError> {
        db.connection.query_row("SELECT default_margin_mode,fixed_margin_dzd,percentage_margin_basis_points FROM flexy_settings WHERE id=1",[],|r|Ok(crate::models::FlexySettings{default_margin_mode:r.get(0)?,fixed_margin_dzd:r.get(1)?,percentage_margin_basis_points:r.get(2)?})).map_err(Into::into)
    }
    pub fn summary(db: &Database) -> Result<FlexySummary, AppError> {
        db.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM flexy_wallet), COALESCE((SELECT opening_balance_dzd FROM flexy_wallet WHERE id=1),0),
             COALESCE((SELECT opening_balance_dzd FROM flexy_wallet WHERE id=1),0)
             + COALESCE((SELECT SUM(amount_dzd) FROM flexy_replenishments),0)
             - COALESCE((SELECT SUM(face_value_dzd) FROM flexy_recharges),0)
             + COALESCE((SELECT SUM(restored_credit_dzd) FROM flexy_recharge_reversals),0),
             COALESCE((SELECT SUM(amount_dzd) FROM flexy_replenishments),0),
             COALESCE((SELECT SUM(face_value_dzd) FROM flexy_recharges),0),
             COALESCE((SELECT SUM(cash_collected_dzd) FROM flexy_recharges),0)-COALESCE((SELECT SUM(cash_refunded_dzd) FROM flexy_recharge_reversals),0),
             COALESCE((SELECT SUM(margin_dzd) FROM flexy_recharges),0)-COALESCE((SELECT SUM(reversed_margin_dzd) FROM flexy_recharge_reversals),0),
             COALESCE((SELECT SUM(cash_refunded_dzd) FROM flexy_recharge_reversals),0)", [], |r| Ok(FlexySummary {
                wallet_configured: r.get::<_,i64>(0)? == 1,
                opening_balance_dzd:r.get(1)?, current_balance_dzd:r.get(2)?, replenished_dzd:r.get(3)?,
                recharge_face_value_dzd:r.get(4)?, cash_collected_dzd:r.get(5)?, total_margin_dzd:r.get(6)?, cash_refunded_dzd:r.get(7)?,
            })).map_err(Into::into)
    }

    pub fn configure_wallet(
        db: &mut Database,
        input: ConfigureFlexyWalletInput,
    ) -> Result<(), AppError> {
        if input.opening_balance_dzd < 0 {
            return Err(AppError::validation(
                "Opening balance must be zero or positive.",
            ));
        }
        db.transaction(|tx| {
            let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM flexy_wallet WHERE id=1)", [], |r| r.get(0))?;
            if exists { return Err(AppError::validation("The Flexy wallet is already configured.")); }
            tx.execute("INSERT INTO flexy_wallet(id,opening_balance_dzd,opening_balance_set_at,created_at) VALUES(1,?1,strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now'))", [input.opening_balance_dzd])?;
            insert_management_audit(tx,"configure_flexy_wallet","flexy_wallet",Some(1),None,Some(serde_json::json!({"openingBalanceDzd":input.opening_balance_dzd})),None)?;
            Ok(())
        })
    }

    pub fn update_settings(db: &mut Database, input: FlexySettingsInput) -> Result<(), AppError> {
        if !matches!(input.default_margin_mode.as_str(), "fixed" | "percentage")
            || input.fixed_margin_dzd < 0
            || input.percentage_margin_basis_points < 0
        {
            return Err(AppError::validation("Flexy margin settings are invalid."));
        }
        db.transaction(|tx| {
            let before = tx.query_row("SELECT default_margin_mode,fixed_margin_dzd,percentage_margin_basis_points FROM flexy_settings WHERE id=1", [], |r| Ok(serde_json::json!({"mode":r.get::<_,String>(0)?,"fixedDzd":r.get::<_,i64>(1)?,"percentageBasisPoints":r.get::<_,i64>(2)?})))?;
            tx.execute("UPDATE flexy_settings SET default_margin_mode=?1,fixed_margin_dzd=?2,percentage_margin_basis_points=?3,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=1", rusqlite::params![input.default_margin_mode,input.fixed_margin_dzd,input.percentage_margin_basis_points])?;
            let after = serde_json::json!({"mode":input.default_margin_mode,"fixedDzd":input.fixed_margin_dzd,"percentageBasisPoints":input.percentage_margin_basis_points});
            insert_management_audit(tx,"update_flexy_settings","flexy_settings",Some(1),Some(before),Some(after),None)?;
            Ok(())
        })
    }

    pub fn add_replenishment(
        db: &mut Database,
        input: FlexyReplenishmentInput,
    ) -> Result<FlexyReplenishment, AppError> {
        if input.amount_dzd <= 0 {
            return Err(AppError::validation(
                "Replenishment must be a positive whole DZD amount.",
            ));
        }
        db.transaction(|tx| {
            ensure_wallet(tx)?;
            tx.execute("INSERT INTO flexy_replenishments(amount_dzd,payment_date,notes,created_at) VALUES(?1,COALESCE(?2,strftime('%Y-%m-%d','now','localtime')),?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'))", rusqlite::params![input.amount_dzd,clean(input.payment_date),clean(input.notes)])?;
            let id=tx.last_insert_rowid();
            let row=read_replenishment(tx,id)?;
            insert_management_audit(tx,"add_flexy_replenishment","flexy_replenishment",Some(id),None,Some(serde_json::to_value(&row).map_err(|e|AppError::invalid_state(e.to_string()))?),None)?;
            Ok(row)
        })
    }

    pub fn create_recharge(
        db: &mut Database,
        input: FlexyRechargeInput,
    ) -> Result<FlexyRecharge, AppError> {
        if input.face_value_dzd <= 0 {
            return Err(AppError::validation(
                "Recharge face value must be positive.",
            ));
        }
        db.transaction(|tx| {
            ensure_wallet(tx)?;
            if let Some(customer_id)=input.customer_id { let active:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM customers WHERE id=?1 AND archived_at IS NULL)",[customer_id],|r|r.get(0))?; if !active{return Err(AppError::validation("Select an active customer or leave the recharge unassigned."));} }
            let (default_mode,fixed,bps):(String,i64,i64)=tx.query_row("SELECT default_margin_mode,fixed_margin_dzd,percentage_margin_basis_points FROM flexy_settings WHERE id=1",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
            let mode=input.margin_mode.unwrap_or(default_mode);
            let configured=input.margin_configured_value.unwrap_or(if mode=="fixed"{fixed}else{bps});
            let margin=flexy_margin(input.face_value_dzd,&mode,configured)?;
            let cash=input.face_value_dzd.checked_add(margin).ok_or_else(||AppError::validation("Recharge cash total exceeds the supported range."))?;
            let balance=current_balance(tx)?;
            if balance < input.face_value_dzd{return Err(AppError::validation("The Flexy wallet does not have enough recorded credit."));}
            tx.execute("INSERT INTO flexy_recharges(customer_id,face_value_dzd,margin_mode,margin_configured_value,margin_dzd,cash_collected_dzd,created_at,notes) VALUES(?1,?2,?3,?4,?5,?6,strftime('%Y-%m-%dT%H:%M:%fZ','now'),?7)",rusqlite::params![input.customer_id,input.face_value_dzd,mode,configured,margin,cash,clean(input.notes)])?;
            let id=tx.last_insert_rowid(); let row=read_recharge(tx,id)?;
            insert_management_audit(tx,"create_flexy_recharge","flexy_recharge",Some(id),Some(serde_json::json!({"walletBalanceDzd":balance})),Some(serde_json::json!({"recharge":row,"walletBalanceDzd":balance-input.face_value_dzd})),None)?;
            Ok(row)
        })
    }

    pub fn cancel_recharge(
        db: &mut Database,
        id: i64,
        input: FlexyCancellationInput,
    ) -> Result<FlexyRecharge, AppError> {
        if id <= 0 {
            return Err(AppError::validation("Recharge ID must be positive."));
        }
        let reason = input.reason.trim().to_owned();
        if reason.is_empty() {
            return Err(AppError::validation("A cancellation reason is required."));
        }
        if input.cash_refunded_dzd < 0 {
            return Err(AppError::validation("Cash refund cannot be negative."));
        }
        db.transaction(|tx| {
            let before=read_recharge(tx,id)?;
            let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM flexy_recharge_reversals WHERE recharge_id=?1)",[id],|r|r.get(0))?;
            if exists{return Err(AppError::validation("This recharge has already been cancelled."));}
            let balance=current_balance(tx)?;
            tx.execute("INSERT INTO flexy_recharge_reversals(recharge_id,reason,restored_credit_dzd,cash_refunded_dzd,reversed_margin_dzd,created_at) VALUES(?1,?2,?3,?4,?5,strftime('%Y-%m-%dT%H:%M:%fZ','now'))",rusqlite::params![id,reason,before.face_value_dzd,input.cash_refunded_dzd,before.margin_dzd])?;
            let reversal_id=tx.last_insert_rowid(); let after_balance=balance.checked_add(before.face_value_dzd).ok_or_else(||AppError::validation("Wallet balance exceeds the supported range."))?;
            insert_management_audit(tx,"cancel_flexy_recharge","flexy_recharge",Some(id),Some(serde_json::json!({"recharge":before,"walletBalanceDzd":balance})),Some(serde_json::json!({"reversalId":reversal_id,"restoredCreditDzd":before.face_value_dzd,"actualCashRefundedDzd":input.cash_refunded_dzd,"walletBalanceDzd":after_balance})),Some(&reason))?;
            read_recharge(tx,id)
        })
    }

    pub fn list_recharges(db: &Database) -> Result<Vec<FlexyRecharge>, AppError> {
        let mut s = db
            .connection
            .prepare("SELECT id FROM flexy_recharges ORDER BY created_at DESC,id DESC")?;
        let ids = s
            .query_map([], |r| r.get::<_, i64>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        ids.into_iter()
            .map(|id| read_recharge(&db.connection, id))
            .collect()
    }
    pub fn list_replenishments(db: &Database) -> Result<Vec<FlexyReplenishment>, AppError> {
        let mut s = db
            .connection
            .prepare("SELECT id FROM flexy_replenishments ORDER BY payment_date DESC,id DESC")?;
        let ids = s
            .query_map([], |r| r.get::<_, i64>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        ids.into_iter()
            .map(|id| read_replenishment(&db.connection, id))
            .collect()
    }
}

fn ensure_wallet(tx: &Transaction<'_>) -> Result<(), AppError> {
    let configured: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM flexy_wallet WHERE id=1)",
        [],
        |r| r.get(0),
    )?;
    if configured {
        Ok(())
    } else {
        Err(AppError::validation(
            "Configure the Flexy opening balance before recording transactions.",
        ))
    }
}
fn current_balance(tx: &Transaction<'_>) -> Result<i64, AppError> {
    tx.query_row("SELECT opening_balance_dzd+COALESCE((SELECT SUM(amount_dzd) FROM flexy_replenishments),0)-COALESCE((SELECT SUM(face_value_dzd) FROM flexy_recharges),0)+COALESCE((SELECT SUM(restored_credit_dzd) FROM flexy_recharge_reversals),0) FROM flexy_wallet WHERE id=1",[],|r|r.get(0)).map_err(Into::into)
}
fn clean(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let v = v.trim().to_owned();
        (!v.is_empty()).then_some(v)
    })
}
fn read_replenishment(c: &Connection, id: i64) -> Result<FlexyReplenishment, AppError> {
    c.query_row(
        "SELECT id,amount_dzd,payment_date,notes,created_at FROM flexy_replenishments WHERE id=?1",
        [id],
        |r| {
            Ok(FlexyReplenishment {
                id: r.get(0)?,
                amount_dzd: r.get(1)?,
                payment_date: r.get(2)?,
                notes: r.get(3)?,
                created_at: r.get(4)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("Flexy replenishment"))
}
fn read_recharge(c: &Connection, id: i64) -> Result<FlexyRecharge, AppError> {
    c.query_row("SELECT r.id,r.customer_id,c.name,r.face_value_dzd,r.margin_mode,r.margin_configured_value,r.margin_dzd,r.cash_collected_dzd,r.created_at,r.notes,v.created_at,v.reason,v.cash_refunded_dzd FROM flexy_recharges r LEFT JOIN customers c ON c.id=r.customer_id LEFT JOIN flexy_recharge_reversals v ON v.recharge_id=r.id WHERE r.id=?1",[id],|r|Ok(FlexyRecharge{id:r.get(0)?,customer_id:r.get(1)?,customer_name:r.get(2)?,face_value_dzd:r.get(3)?,margin_mode:r.get(4)?,margin_configured_value:r.get(5)?,margin_dzd:r.get(6)?,cash_collected_dzd:r.get(7)?,created_at:r.get(8)?,notes:r.get(9)?,cancelled_at:r.get(10)?,cancellation_reason:r.get(11)?,cash_refunded_dzd:r.get(12)?})).optional()?.ok_or_else(||AppError::not_found("Flexy recharge"))
}

#[cfg(test)]
mod tests {
    use super::FlexyService;
    use crate::{
        database::Database,
        models::{
            ConfigureFlexyWalletInput, FlexyCancellationInput, FlexyManualTransactionInput,
            FlexyRechargeInput, FlexyReplenishmentInput, FlexySettingsInput,
        },
    };

    #[test]
    fn wallet_recharge_and_cancellation_reconcile_with_actual_refund_and_margin_reversal() {
        let mut db = Database::in_memory().expect("fresh db");
        FlexyService::configure_wallet(
            &mut db,
            ConfigureFlexyWalletInput {
                opening_balance_dzd: 500,
            },
        )
        .expect("wallet configured");
        FlexyService::add_replenishment(
            &mut db,
            FlexyReplenishmentInput {
                amount_dzd: 100,
                payment_date: None,
                notes: Some("cash paid".into()),
            },
        )
        .expect("replenishment");
        let recharge = FlexyService::create_recharge(
            &mut db,
            FlexyRechargeInput {
                customer_id: None,
                face_value_dzd: 100,
                margin_mode: None,
                margin_configured_value: None,
                notes: None,
            },
        )
        .expect("recharge");
        assert_eq!(
            (recharge.margin_dzd, recharge.cash_collected_dzd),
            (20, 120)
        );
        let before = FlexyService::summary(&db).expect("summary");
        assert_eq!(
            (
                before.current_balance_dzd,
                before.total_margin_dzd,
                before.cash_collected_dzd
            ),
            (500, 20, 120)
        );
        let cancelled = FlexyService::cancel_recharge(
            &mut db,
            recharge.id,
            FlexyCancellationInput {
                reason: "customer refund".into(),
                cash_refunded_dzd: 80,
            },
        )
        .expect("cancelled");
        assert!(cancelled.cancelled_at.is_some());
        assert_eq!(cancelled.cash_refunded_dzd, Some(80));
        let after = FlexyService::summary(&db).expect("post reversal summary");
        assert_eq!(
            (
                after.current_balance_dzd,
                after.total_margin_dzd,
                after.cash_collected_dzd
            ),
            (600, 0, 40)
        );
        assert!(
            FlexyService::cancel_recharge(
                &mut db,
                recharge.id,
                FlexyCancellationInput {
                    reason: "duplicate".into(),
                    cash_refunded_dzd: 0
                }
            )
            .is_err()
        );
        assert_eq!(FlexyService::list_recharges(&db).expect("history").len(), 1);
        let audit:i64=db.connection.query_row("SELECT COUNT(*) FROM management_audit_log WHERE action_type='cancel_flexy_recharge' AND reason='customer refund' AND actor_description='PIN-authorized operator'",[],|r|r.get(0)).expect("audit record");
        assert_eq!(audit, 1);
    }

    #[test]
    fn percentage_margin_is_snapshotted_and_wallet_is_a_singleton() {
        let mut db = Database::in_memory().expect("fresh db");
        FlexyService::configure_wallet(
            &mut db,
            ConfigureFlexyWalletInput {
                opening_balance_dzd: 2000,
            },
        )
        .expect("wallet");
        assert!(
            FlexyService::configure_wallet(
                &mut db,
                ConfigureFlexyWalletInput {
                    opening_balance_dzd: 10
                }
            )
            .is_err()
        );
        FlexyService::update_settings(
            &mut db,
            FlexySettingsInput {
                default_margin_mode: "percentage".into(),
                fixed_margin_dzd: 20,
                percentage_margin_basis_points: 250,
            },
        )
        .expect("settings");
        let recharge = FlexyService::create_recharge(
            &mut db,
            FlexyRechargeInput {
                customer_id: None,
                face_value_dzd: 1000,
                margin_mode: None,
                margin_configured_value: None,
                notes: None,
            },
        )
        .expect("recharge");
        assert_eq!(
            (
                recharge.margin_mode.as_str(),
                recharge.margin_configured_value,
                recharge.margin_dzd,
                recharge.cash_collected_dzd
            ),
            ("percentage", 250, 25, 1025)
        );
    }

    #[test]
    fn manual_flexy_transaction_uses_integer_inputs_without_customer_or_wallet() {
        let mut db = Database::in_memory().expect("fresh db");
        let row = FlexyService::create_manual_transaction(
            &mut db,
            FlexyManualTransactionInput {
                amount_dzd: 1_000,
                profit_dzd: 50,
            },
        )
        .expect("manual transaction saves without wallet configuration");
        assert_eq!(
            (row.amount_dzd, row.profit_dzd, row.total_collected_dzd),
            (1_000, 50, 1_050)
        );
        assert!(row.id > 0);
        let history = FlexyService::list_manual_transactions(&db, "2020-01-01", "2029-12-31")
            .expect("history");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].id, row.id);
        assert_eq!(history[0].total_collected_dzd, 1_050);
        assert!(
            FlexyService::list_manual_transactions(&db, "2020-01-01", "2020-01-02")
                .expect("out of range")
                .is_empty()
        );
        assert!(
            FlexyService::create_manual_transaction(
                &mut db,
                FlexyManualTransactionInput {
                    amount_dzd: -1,
                    profit_dzd: 0
                }
            )
            .is_err()
        );
        assert!(
            FlexyService::create_manual_transaction(
                &mut db,
                FlexyManualTransactionInput {
                    amount_dzd: i64::MAX,
                    profit_dzd: 1
                }
            )
            .is_err()
        );
        let audit_count: i64 = db.connection.query_row(
            "SELECT COUNT(*) FROM management_audit_log WHERE action_type='create_flexy_manual_transaction' AND actor_description='PIN-authorized operator'",
            [], |row| row.get(0),
        ).expect("audit exists");
        assert_eq!(audit_count, 1);
    }
}
