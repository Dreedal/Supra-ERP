// SPDX-License-Identifier: MIT OR Apache-2.0
//! A posted claim and its individual payments have separate decisions.
use super::*;
use erp_fields::RecId;
use erp_orm::{Command, UserId};

const PAYMENT: &str = "hr.expense.settlement";

fn amount(n: i64) -> Cell {
    Cell::Decimal(Decimal::from(n))
}

fn record(tx: &Transaction, model: &str, id: i64) -> Records {
    tx.env().records(model).unwrap().browse([id]).unwrap()
}

async fn configure(orm: &Orm, company: i64, enabled: bool) {
    use erp_addon_base::ir_config_setting::{read_values, write_values};
    use erp_sdk::views::wire::{SettingsScope, WireId};
    let mut tx = erp_testkit::begin_audited_fixture(orm, SUPERUSER_ID)
        .await
        .unwrap();
    let env = tx.env().with_company(company).unwrap();
    let scope = || SettingsScope::Company {
        company_id: WireId::try_from(u64::try_from(company).unwrap()).unwrap(),
    };
    let key = "hr_expense.reimbursement_review";
    let current = read_values(&env, &mut tx, scope(), vec![key.into()])
        .await
        .unwrap();
    let revision = serde_json::json!(current)["revision"]
        .as_str()
        .unwrap()
        .to_owned();
    write_values(
        &env,
        &mut tx,
        scope(),
        revision,
        vec![(key.into(), Value::Bool(enabled))],
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
}

#[test]
fn independent_reimbursement_signatures_preserve_partial_balances() {
    run(scenario);
}

async fn scenario() {
    let (db, installed) = installed(&["hr_expense"], true).await;
    let mut setup = erp_testkit::begin_audited_fixture(&installed, SUPERUSER_ID)
        .await
        .unwrap();
    let company = external(&mut setup, "base", "main_company").await;
    ensure_admin(&mut setup, company).await;
    let people = ExpenseActors::create(&mut setup, company).await;
    let manager =
        RecId::from_real(external(&mut setup, "account", "group_account_manager").await).unwrap();
    // All three have the nominal signing role. Neither the submitter nor the
    // employee may sign their own payment, even with that role.
    for actor in [people.claimant, people.manager, people.accountant] {
        record(&setup, "res.users", actor)
            .write(
                &mut setup,
                RawVals::new().set_commands("group_ids", [Command::link(manager)]),
            )
            .await
            .unwrap();
    }
    let cash = external(&mut setup, "account", "account_demo_bank").await;
    let expense = external(&mut setup, "account", "account_demo_purchases").await;
    let payable = external(&mut setup, "account", "account_demo_payable").await;
    let sale = external(&mut setup, "account", "journal_demo_general").await;
    let bank = external(&mut setup, "account", "journal_demo_bank").await;
    let currency = external(&mut setup, "base", "USD").await;
    let date = Cell::Date(Date::from_ymd(2026, 11, 30).unwrap());
    let category = create(
        &mut setup,
        "hr.expense.category",
        RawVals::new()
            .set_cell("name", Cell::Str("Reimbursement test".into()))
            .set_cell("company_id", Cell::Id(company))
            .set_cell("journal_id", Cell::Id(sale))
            .set_cell("account_id", Cell::Id(expense))
            .set_cell("payable_id", Cell::Id(payable))
            .set_cell("clearing_id", Cell::Id(cash))
            .set_cell("requires_receipt", Cell::Bool(false)),
    )
    .await;
    setup.commit().await.unwrap();
    drop(setup);
    configure(&installed, company, true).await;
    let orm = ui_orm(&db, &installed).await;
    let actor = |id: i64| {
        orm.begin_with(
            UserId::new(id).unwrap(),
            Context::new().with_company_id(company),
        )
    };
    let mut tx = actor(people.claimant).await.unwrap();
    let claim = create(
        &mut tx,
        "hr.expense",
        RawVals::new()
            .set_cell("name", Cell::Str("Travel".into()))
            .set_cell("employee_id", Cell::Id(people.employee))
            .set_cell("date", date.clone())
            .set_cell("category_id", Cell::Id(category.int().unwrap()))
            .set_cell("currency_id", Cell::Id(currency))
            .set_cell("amount_total", amount(100)),
    )
    .await;
    claim
        .call::<_, ()>(&mut tx, "action_submit", ())
        .await
        .unwrap();
    let id = claim.int().unwrap();
    tx.commit().await.unwrap();
    drop(tx);

    let mut tx = actor(people.manager).await.unwrap();
    record(&tx, "hr.expense", id)
        .call::<_, ()>(&mut tx, "action_approve", ())
        .await
        .unwrap();
    tx.commit().await.unwrap();
    drop(tx);
    let mut tx = actor(people.accountant).await.unwrap();
    let claim = record(&tx, "hr.expense", id);
    claim
        .call::<_, Value>(&mut tx, "action_post", ())
        .await
        .unwrap();
    let payment = |n| {
        RawVals::new()
            .set_cell("company_id", Cell::Id(company))
            .set_cell("expense_id", Cell::Id(id))
            .set_cell("date", date.clone())
            .set_cell("name", Cell::Str("Travel reimbursement".into()))
            .set_cell("liquidity_id", Cell::Id(cash))
            .set_cell("journal_id", Cell::Id(bank))
            .set_cell("amount", amount(n))
    };
    let p = create(&mut tx, PAYMENT, payment(70)).await;
    let first = p.int().unwrap();
    assert_eq!(
        p.cell(&mut tx, "review_enabled").await.unwrap(),
        Cell::Bool(true)
    );
    p.call::<_, Value>(&mut tx, "action_post", ())
        .await
        .unwrap();
    let (original, _) = approval_receipt(&mut tx, &p).await;
    p.call::<_, Value>(&mut tx, "action_post", ())
        .await
        .unwrap();
    assert_eq!(approval_receipt(&mut tx, &p).await.0, original);
    assert_eq!(p.cell(&mut tx, "move_id").await.unwrap(), Cell::Null);
    assert_eq!(
        claim.cell(&mut tx, "outstanding").await.unwrap(),
        amount(100)
    );
    assert!(
        p.write(&mut tx, RawVals::new().set_cell("amount", amount(1)))
            .await
            .is_err()
    );
    assert!(
        p.call::<_, ()>(&mut tx, "action_approve", ())
            .await
            .is_err()
    );
    assert!(
        claim
            .call::<_, Value>(&mut tx, "action_reverse", ())
            .await
            .is_err()
    );
    p.call::<_, ()>(&mut tx, "action_withdraw", ())
        .await
        .unwrap();
    p.call::<_, Value>(&mut tx, "action_post", ())
        .await
        .unwrap();
    assert_ne!(approval_receipt(&mut tx, &p).await.0, original);
    tx.commit().await.unwrap();
    drop(tx);

    let mut tx = actor(people.claimant).await.unwrap();
    let p = record(&tx, PAYMENT, first);
    assert!(
        p.call::<_, ()>(&mut tx, "action_approve", ())
            .await
            .is_err()
    );
    assert!(
        p.call::<_, ()>(&mut tx, "action_withdraw", ())
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    drop(tx);

    let mut tx = actor(people.manager).await.unwrap();
    let p = record(&tx, PAYMENT, first);
    let (_, review) = approval_receipt(&mut tx, &p).await;
    review
        .call::<_, ()>(
            &mut tx,
            "action_deny_document",
            ("Check receipt".to_owned(),),
        )
        .await
        .unwrap();
    assert_eq!(
        p.cell(&mut tx, "state").await.unwrap(),
        Cell::Str("draft".into())
    );
    assert_eq!(p.cell(&mut tx, "move_id").await.unwrap(), Cell::Null);
    tx.commit().await.unwrap();
    drop(tx);

    let mut tx = actor(people.accountant).await.unwrap();
    let p = record(&tx, PAYMENT, first);
    p.call::<_, Value>(&mut tx, "action_post", ())
        .await
        .unwrap();
    let second = create(&mut tx, PAYMENT, payment(40)).await;
    second
        .call::<_, Value>(&mut tx, "action_post", ())
        .await
        .unwrap();
    let second_id = second.int().unwrap();
    tx.commit().await.unwrap();
    drop(tx);
    configure(&installed, company, false).await;

    let mut tx = actor(people.manager).await.unwrap();
    let p = record(&tx, PAYMENT, first);
    let (_, review) = approval_receipt(&mut tx, &p).await;
    review
        .call::<_, ()>(&mut tx, "action_approve", ())
        .await
        .unwrap();
    let entry = p.related(&mut tx, "move_id").await.unwrap();
    assert_eq!(
        entry.cell(&mut tx, "state").await.unwrap(),
        Cell::Str("posted".into())
    );
    p.call::<_, Value>(&mut tx, "action_post", ())
        .await
        .unwrap();
    assert_eq!(
        p.cell(&mut tx, "move_id").await.unwrap(),
        Cell::Id(entry.int().unwrap())
    );
    let second = record(&tx, PAYMENT, second_id);
    assert!(
        second
            .call::<_, ()>(&mut tx, "action_approve", ())
            .await
            .is_err()
    );
    assert_eq!(
        second.cell(&mut tx, "state").await.unwrap(),
        Cell::Str("submitted".into())
    );
    assert_eq!(second.cell(&mut tx, "move_id").await.unwrap(), Cell::Null);
    assert_eq!(
        record(&tx, "hr.expense", id)
            .cell(&mut tx, "outstanding")
            .await
            .unwrap(),
        amount(30)
    );
    tx.commit().await.unwrap();
    drop(tx);

    let mut tx = actor(people.accountant).await.unwrap();
    let remaining = record(&tx, PAYMENT, second_id);
    assert_eq!(
        remaining.cell(&mut tx, "review_enabled").await.unwrap(),
        Cell::Bool(false)
    );
    remaining
        .call::<_, ()>(&mut tx, "action_withdraw", ())
        .await
        .unwrap();
    remaining
        .write(&mut tx, RawVals::new().set_cell("amount", amount(30)))
        .await
        .unwrap();
    remaining
        .call::<_, Value>(&mut tx, "action_post", ())
        .await
        .unwrap();
    assert_eq!(
        record(&tx, "hr.expense", id)
            .cell(&mut tx, "outstanding")
            .await
            .unwrap(),
        amount(0)
    );
    tx.commit().await.unwrap();
}
