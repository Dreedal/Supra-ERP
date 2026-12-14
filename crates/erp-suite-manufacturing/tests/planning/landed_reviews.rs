// SPDX-License-Identifier: MIT OR Apache-2.0
use super::*;
use erp_addon_account::fiscal::{
    calendar::FiscalYearEnd, ensure_periods_with, settings::FiscalCalendar,
};
use erp_orm::{BeginOptions, Context};

async fn product(tx: &mut Transaction, name: &str, stock: bool) -> i64 {
    create(
        tx,
        "product.product",
        RawVals::new()
            .set_cell("name", Cell::Str(name.into()))
            .set_cell(
                "type",
                Cell::Str(if stock { "consu" } else { "service" }.into()),
            )
            .set_cell("is_storable", Cell::Bool(stock)),
    )
    .await
    .int()
    .unwrap()
}

async fn inbox(tx: &mut Transaction, model: &str, source: i64) -> Records {
    let requests = tx
        .query(
            "SELECT id,payload FROM ir_approval_request
         WHERE target_model=$1 AND document_id=$2 AND state='pending'",
            &[&model, &source],
        )
        .await
        .unwrap();
    assert_eq!(requests.len(), 1);
    let id: i64 = requests[0].get(0);
    let digest: String = requests[0].get(1);
    tx.env()
        .records("approval.request.view")
        .unwrap()
        .browse([id])
        .unwrap()
        .with_context([
            ("approval_step", Value::Int(1)),
            ("approval_digest", Value::str(&digest)),
        ])
}

#[test]
fn method_change_keeps_the_opening_balance_and_requires_a_fresh_decision_after_denial() {
    run(|| async {
        let (db, initial) = installed(&["valuation", "approvals"], false).await;
        let mut tx = erp_testkit::begin_audited_fixture(&initial, SUPERUSER_ID)
            .await
            .unwrap();
        let company = xid(&mut tx, "base", "main_company").await;
        ensure_admin(&mut tx, company).await;
        let managers = xid(&mut tx, "account", "group_account_manager").await;
        let preparer = staff(&mut tx, company, managers, "transition-preparer").await;
        let manager = staff(&mut tx, company, managers, "transition-reviewer").await;
        let item = product(&mut tx, "Inventory opening", true).await;
        let previous = Date::from_ymd(2024, 1, 31).unwrap();
        let boundary = Date::from_ymd(2024, 2, 1).unwrap();
        book(&mut tx, company, previous, "average").await;
        let ledger: i64 = tx
            .query(
                "SELECT id FROM stock_posting_book WHERE company_id=$1 AND published",
                &[&company],
            )
            .await
            .unwrap()[0]
            .get(0);
        create(
            &mut tx,
            "stock.posting.rule",
            RawVals::new()
                .set_cell("name", Cell::Str("Periodic valuation".into()))
                .set_cell("company_id", Cell::Id(company))
                .set_cell("book_id", Cell::Id(ledger))
                .set_cell("variant_id", Cell::Id(item))
                .set_cell("effective_from", Cell::Date(boundary))
                .set_cell("method", Cell::Str("periodic_average".into()))
                .set_cell(
                    "reason",
                    Cell::Str("Use monthly averaging for this component".into()),
                ),
        )
        .await
        .call::<_, ()>(&mut tx, "action_publish", ())
        .await
        .unwrap();
        enable(&mut tx, company, "approvals.cost_transitions").await;
        tx.commit().await.unwrap();
        drop(tx);
        ensure_periods_with(
            &initial,
            BeginOptions::new(SUPERUSER_ID),
            &FiscalCalendar::new(FiscalYearEnd::new(31, 12).unwrap(), 12).unwrap(),
            company,
            previous,
            boundary,
        )
        .await
        .unwrap();

        // Fixture for a previously reconciled pool in a locked prior month.
        let mut tx = initial.begin(SUPERUSER_ID).await.unwrap();
        assert_eq!(
            tx.execute(
                "UPDATE account_fiscal_period SET stock_lock_status='stock_locked'
             WHERE company_id=$1 AND kind='regular' AND date_to=$2",
                &[&company, &previous],
            )
            .await
            .unwrap(),
            1
        );
        tx.execute(
            "INSERT INTO stock_cost_pool(company_id,book_id,product_id,asset_account_id,method,quantity,value,last_date)
             SELECT company_id,id,$2,asset_id,method,4,100,$3 FROM stock_posting_book WHERE id=$1",
            &[&ledger,&item,&previous],
        ).await.unwrap();
        tx.commit().await.unwrap();
        drop(tx);

        let orm = policy_orm(&db, &initial).await;
        let mut tx = orm.begin(UserId::new(preparer).unwrap()).await.unwrap();
        let change = create(
            &mut tx,
            "stock.posting.transition",
            RawVals::new()
                .set_cell("name", Cell::Str("February carry".into()))
                .set_cell("book_id", Cell::Id(ledger))
                .set_cell("product_id", Cell::Id(item))
                .set_cell("date", Cell::Date(boundary))
                .set_cell("reason", Cell::Str("Four units reconcile to 100".into())),
        )
        .await;
        let id = change.int().unwrap();
        change
            .call::<_, ()>(&mut tx, "action_submit", ())
            .await
            .unwrap();
        assert!(
            change
                .call::<_, ()>(&mut tx, "action_approve", ())
                .await
                .is_err()
        );
        tx.commit().await.unwrap();
        drop(tx);

        let mut tx = orm.begin(UserId::new(manager).unwrap()).await.unwrap();
        let denied = inbox(&mut tx, "stock.posting.transition", id).await;
        denied
            .call::<_, ()>(
                &mut tx,
                "action_deny_document",
                ("Confirm the closing balance".to_owned(),),
            )
            .await
            .unwrap();
        let source = tx
            .env()
            .records("stock.posting.transition")
            .unwrap()
            .browse([id])
            .unwrap();
        assert!(
            source
                .call::<_, ()>(&mut tx, "action_approve", ())
                .await
                .is_err()
        );
        tx.commit().await.unwrap();
        drop(tx);

        let mut tx = orm.begin(UserId::new(preparer).unwrap()).await.unwrap();
        let source = tx
            .env()
            .records("stock.posting.transition")
            .unwrap()
            .browse([id])
            .unwrap();
        source
            .call::<_, ()>(&mut tx, "action_withdraw", ())
            .await
            .unwrap();
        source
            .call::<_, ()>(&mut tx, "action_submit", ())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        drop(tx);
        let mut tx = orm.begin(UserId::new(manager).unwrap()).await.unwrap();
        let review = inbox(&mut tx, "stock.posting.transition", id).await;
        assert_ne!(review.int().unwrap(), denied.int().unwrap());
        review
            .call::<_, ()>(&mut tx, "action_approve", ())
            .await
            .unwrap();
        let result=tx.query(
            "SELECT r.state,d.approved FROM stock_posting_transition t
             JOIN stock_cost_pool p ON p.book_id=t.book_id AND p.product_id=t.product_id
             JOIN ir_approval_request r ON r.target_model='stock.posting.transition' AND r.document_id=t.id
             JOIN ir_approval_decision d ON d.request_id=r.id AND d.reviewer_id=t.approved_by
             WHERE t.id=$1 AND t.state='approved' AND t.submitted_by=$2 AND t.approved_by=$3
               AND t.old_method='average' AND p.method='periodic_average' AND p.last_date=t.date
               AND p.quantity=4 AND p.value=100 ORDER BY r.id",
            &[&id,&preparer,&manager],
        ).await.unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].get::<_, String>(0), "denied");
        assert!(!result[0].get::<_, bool>(1));
        assert_eq!(result[1].get::<_, String>(0), "approved");
        assert!(result[1].get::<_, bool>(1));
        tx.commit().await.unwrap();
    });
}

async fn receive(tx: &mut Transaction, company: i64, item: i64) -> i64 {
    let vendor = create(
        tx,
        "res.partner",
        RawVals::new().set_cell("name", Cell::Str("Components supplier".into())),
    )
    .await;
    let order = create(
        tx,
        "purchase.order",
        RawVals::new()
            .set_cell("company_id", Cell::Id(company))
            .set_cell("partner_id", Cell::Id(vendor.int().unwrap()))
            .set_commands(
                "order_line",
                [Command::Create(
                    RawVals::new()
                        .set_cell("product_id", Cell::Id(item))
                        .set_cell("product_qty", Cell::Decimal(4.into()))
                        .set_cell("price_unit", Cell::Decimal(25.into())),
                )],
            ),
    )
    .await;
    order.call::<_, ()>(tx, "button_confirm", ()).await.unwrap();
    let transfer = order.related(tx, "direct_receipt_id").await.unwrap();
    transfer
        .call::<_, ()>(tx, "button_validate", ())
        .await
        .unwrap();
    transfer.int().unwrap()
}

#[test]
fn landed_charges_close_only_after_shared_approval_and_withdrawal_retires_the_old_request() {
    run(|| async {
        let (db, initial) =
            installed(&["valuation", "stock_landed_costs", "approvals"], false).await;
        let mut tx = erp_testkit::begin_audited_fixture(&initial, SUPERUSER_ID)
            .await
            .unwrap();
        let company = xid(&mut tx, "base", "main_company").await;
        ensure_admin(&mut tx, company).await;
        let managers = xid(&mut tx, "account", "group_account_manager").await;
        let system = xid(&mut tx, "base", "group_system").await;
        let receiver = staff(&mut tx, company, system, "purchasing-officer").await;
        let warehouse = xid(&mut tx, "stock", "group_stock_manager").await;
        let preparer = staff(&mut tx, company, managers, "freight-preparer").await;
        let manager = staff(&mut tx, company, managers, "freight-reviewer").await;
        tx.env()
            .records("res.users")
            .unwrap()
            .browse([preparer])
            .unwrap()
            .write(
                &mut tx,
                RawVals::new().set_commands(
                    "group_ids",
                    [Command::link(RecId::from_real(warehouse).unwrap())],
                ),
            )
            .await
            .unwrap();
        let item = product(&mut tx, "Incoming component", true).await;
        let freight = product(&mut tx, "Shipping", false).await;
        let today = erp_addon_base::company_calendar::business_date(&mut tx, company)
            .await
            .unwrap();
        book(&mut tx, company, today, "average").await;
        enable(&mut tx, company, "approvals.cost_adjustments").await;
        let offset: i64 = tx
            .query(
                "SELECT adjustment_id FROM stock_posting_book WHERE company_id=$1 AND published",
                &[&company],
            )
            .await
            .unwrap()[0]
            .get(0);
        tx.commit().await.unwrap();
        drop(tx);
        let orm = policy_orm(&db, &initial).await;
        let mut tx = orm
            .begin_with(
                UserId::new(receiver).unwrap(),
                Context::new().with_company_id(company),
            )
            .await
            .unwrap();
        let receipt = receive(&mut tx, company, item).await;
        tx.commit().await.unwrap();
        drop(tx);
        let mut tx = orm.begin(UserId::new(preparer).unwrap()).await.unwrap();
        let doc = create(
            &mut tx,
            "stock.landed.cost",
            RawVals::new()
                .set_cell("name", Cell::Str("Inbound shipping".into()))
                .set_cell("date", Cell::Date(today))
                .set_cell("company_id", Cell::Id(company))
                .set_commands(
                    "picking_ids",
                    [Command::link(RecId::from_real(receipt).unwrap())],
                )
                .set_commands(
                    "cost_lines",
                    [Command::Create(
                        RawVals::new()
                            .set_cell("name", Cell::Str("Freight".into()))
                            .set_cell("product_id", Cell::Id(freight))
                            .set_cell("account_id", Cell::Id(offset))
                            .set_cell("price_unit", Cell::Decimal(12.into())),
                    )],
                ),
        )
        .await;
        let id = doc.int().unwrap();
        doc.call::<_, ()>(&mut tx, "button_validate", ())
            .await
            .unwrap();
        assert_eq!(
            doc.cell(&mut tx, "state").await.unwrap(),
            Cell::Str("awaiting_cost".into())
        );
        let first: i64 = tx
            .query(
                "SELECT id FROM stock_cost_adjustment WHERE landed_document_id=$1",
                &[&id],
            )
            .await
            .unwrap()[0]
            .get(0);
        let retired = inbox(&mut tx, "stock.cost.adjustment", first)
            .await
            .int()
            .unwrap();
        doc.call::<_, ()>(&mut tx, "action_withdraw_costs", ())
            .await
            .unwrap();
        assert_eq!(
            doc.cell(&mut tx, "state").await.unwrap(),
            Cell::Str("draft".into())
        );
        doc.call::<_, ()>(&mut tx, "button_validate", ())
            .await
            .unwrap();
        assert_eq!(
            tx.query(
                "SELECT FROM ir_approval_request WHERE id=$1 AND state='cancelled'",
                &[&retired]
            )
            .await
            .unwrap()
            .len(),
            1
        );
        tx.commit().await.unwrap();
        drop(tx);

        let mut tx = orm.begin(UserId::new(manager).unwrap()).await.unwrap();
        let current: i64 = tx
            .query(
                "SELECT id FROM stock_cost_adjustment WHERE landed_document_id=$1",
                &[&id],
            )
            .await
            .unwrap()[0]
            .get(0);
        assert_ne!(first, current);
        let review = inbox(&mut tx, "stock.cost.adjustment", current).await;
        review
            .call::<_, ()>(&mut tx, "action_approve", ())
            .await
            .unwrap();
        tx.env()
            .records("stock.cost.adjustment")
            .unwrap()
            .browse([current])
            .unwrap()
            .call::<_, ()>(&mut tx, "action_approve", ())
            .await
            .unwrap();
        let posted=tx.query(
            "SELECT 1 FROM stock_landed_cost l
             JOIN stock_cost_adjustment a ON a.landed_document_id=l.id
             JOIN stock_cost_distribution v ON v.adjustment_id=a.id
             JOIN account_move m ON m.id=a.account_move_id AND m.id=l.account_move_id
             JOIN ir_approval_request r ON r.target_model='stock.cost.adjustment' AND r.document_id=a.id
             JOIN ir_approval_decision d ON d.request_id=r.id AND d.reviewer_id=a.approved_by
             WHERE l.id=$1 AND l.state='done' AND a.state='posted' AND m.state='posted'
               AND a.submitted_by=$2 AND a.approved_by=$3 AND d.approved AND v.value=12",
             &[&id,&preparer,&manager],
        ).await.unwrap();
        assert_eq!(posted.len(), 1);
        tx.commit().await.unwrap();
    });
}
