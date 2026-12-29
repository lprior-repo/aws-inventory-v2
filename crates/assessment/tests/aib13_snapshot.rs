#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::finance::account_allocation::{
    AccountAggregationObservation, AccountAllocationError, AccountAllocationSnapshot,
    AccountCharge, AccountChargeInput, OwnedAccountIdentity, allocate_account_charges_snapshot,
    allocate_accounts_snapshot,
};
use inventory_assessment::finance::bill::{BillFile, reconcile_bill};
use inventory_assessment::finance::charge_category::ChargeCategory;
use inventory_assessment::finance::cur_line::BillingPeriod;
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use inventory_assessment::prices::p01::{Currency, Money};
use std::error::Error;

fn row<'a>(row_number: usize, account: Option<&'a str>, amount: &'a str) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: account,
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("BoxUsage:m7i.large"),
        usage_start: Some("2026-01-05T12:00:00Z"),
        usage_end: Some("2026-01-05T13:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id: None,
        bedrock_model: None,
    }
}

fn accepted_snapshot() -> Result<AccountAllocationSnapshot, Box<dyn Error>> {
    let rows = [
        row(1, Some("123456789012"), "0.0000000010"),
        row(2, Some("210987654321"), "0.0000000003"),
    ];
    let file = BillFile::ingest("snapshot-valid", &rows)?;
    let reconciliation = reconcile_bill(&[file])?;
    Ok(allocate_accounts_snapshot(&reconciliation)?)
}

fn missing_snapshot() -> Result<AccountAllocationSnapshot, Box<dyn Error>> {
    let rows = [row(3, None, "0.0000000004")];
    let file = BillFile::ingest("snapshot-missing", &rows)?;
    let reconciliation = reconcile_bill(&[file])?;
    Ok(allocate_accounts_snapshot(&reconciliation)?)
}

fn charge(amount: i128) -> Result<AccountCharge<'static, 'static>, Box<dyn Error>> {
    Ok(AccountCharge::new(AccountChargeInput {
        source_id: "snapshot-overflow",
        account_id: Some("123456789012"),
        period: BillingPeriod::parse("2026-01")?,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(amount, Currency::USD),
        category: ChargeCategory::Usage,
    })?)
}

#[test]
fn owned_snapshot_caller_reconciles_accounts_and_isolates_missing_identity()
-> Result<(), Box<dyn Error>> {
    let accepted_before = accepted_snapshot()?;
    let missing = missing_snapshot()?;
    if missing.observation() != AccountAggregationObservation::ObservedLines {
        return Err("missing snapshot observation mismatch".into());
    }
    if missing.categories().len() != 1 {
        return Err("missing snapshot category count mismatch".into());
    }
    if !matches!(
        missing.categories().first().map(|total| total.account()),
        Some(OwnedAccountIdentity::UnallocatedAccount),
    ) {
        return Err("missing snapshot account identity mismatch".into());
    }
    if missing
        .categories()
        .first()
        .map(|total| (total.amount().scaled_units(), total.line_count()))
        != Some((4, 1))
    {
        return Err("missing snapshot category total mismatch".into());
    }
    if missing.scopes().first().map(|scope| {
        (
            scope.source_total().scaled_units(),
            scope.attributed_total().scaled_units(),
            scope.unallocated_total().scaled_units(),
        )
    }) != Some((4, 0, 4))
    {
        return Err("missing snapshot scope total mismatch".into());
    }

    if allocate_account_charges_snapshot(&[charge(i128::MAX)?, charge(1)?])
        != Err(AccountAllocationError::Overflow)
    {
        return Err("snapshot overflow result mismatch".into());
    }
    let accepted_after = accepted_snapshot()?;
    if accepted_before != accepted_after {
        return Err("accepted snapshot changed after overflow".into());
    }
    if accepted_after.observation() != AccountAggregationObservation::ObservedLines {
        return Err("accepted snapshot observation mismatch".into());
    }
    if accepted_after.accounts().len() != 2 {
        return Err("accepted snapshot account count mismatch".into());
    }
    if accepted_after.scopes().len() != 1 {
        return Err("accepted snapshot scope count mismatch".into());
    }
    let account_total = accepted_after
        .accounts()
        .iter()
        .try_fold(0_i128, |sum, account| {
            sum.checked_add(account.amount().scaled_units())
        });
    let source_total = accepted_after
        .scopes()
        .first()
        .map(|scope| scope.source_total().scaled_units());
    if account_total != source_total {
        return Err("accepted snapshot account/source total mismatch".into());
    }
    if account_total != Some(13) {
        return Err("accepted snapshot grand total mismatch".into());
    }
    for (account_id, expected) in [("123456789012", 10), ("210987654321", 3)] {
        if accepted_after
            .accounts()
            .iter()
            .find(|total| total.account().account_id() == Some(account_id))
            .map(|total| total.amount().scaled_units())
            != Some(expected)
        {
            return Err("accepted snapshot per-account total mismatch".into());
        }
    }

    let empty = allocate_account_charges_snapshot(&[])?;
    if empty.observation() != AccountAggregationObservation::ObservedEmpty {
        return Err("empty snapshot observation mismatch".into());
    }
    if !empty.categories().is_empty() {
        return Err("empty snapshot categories mismatch".into());
    }
    if !empty.accounts().is_empty() {
        return Err("empty snapshot accounts mismatch".into());
    }
    if !empty.scopes().is_empty() {
        return Err("empty snapshot scopes mismatch".into());
    }
    Ok(())
}
