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
    AccountAggregationObservation, AccountAllocationError, AccountCategoryTotals, AccountCharge,
    AccountChargeInput, AccountIdentity, AccountSourceIdentity, MAX_ACCOUNT_ALLOCATION_LINES,
    MAX_ACCOUNT_SNAPSHOT_BYTES, MAX_ACCOUNT_SOURCE_ID_BYTES, allocate_account_charges,
    allocate_account_charges_snapshot, allocate_accounts,
};
use inventory_assessment::finance::bill::{BillFile, reconcile_bill};
use inventory_assessment::finance::charge_category::ChargeCategory;
use inventory_assessment::finance::cur_line::BillingPeriod;
use inventory_assessment::finance::cur2_adapter::{Cur2AdapterError, Cur2ExportRow};
use inventory_assessment::prices::p01::{Currency, Money};
use proptest::prelude::*;
use std::collections::BTreeMap;

fn row<'a>(
    row_number: usize,
    account: &'a str,
    kind: &'a str,
    amount: &'a str,
    currency: &'a str,
    period_start: &'a str,
) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number,
        line_item_type: Some(kind),
        reservation_arn: None,
        bill_billing_period_start_date: Some(period_start),
        payer_account: Some("123456789012"),
        usage_account: Some(account),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("BoxUsage:m7i.large"),
        usage_start: Some("2026-01-05T12:00:00Z"),
        usage_end: Some("2026-01-05T13:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some(currency),
        resource_id: None,

        bedrock_model: None,
    }
}

fn bucket<'a, 'data, 'source>(
    totals: &'a AccountCategoryTotals<'data, 'source>,
    account: AccountIdentity<'data>,
    category: ChargeCategory,
    currency: Currency,
) -> &'a inventory_assessment::finance::account_allocation::AccountCategoryTotal<'data, 'source> {
    let month = if category == ChargeCategory::Refund && currency == Currency::USD {
        2
    } else {
        1
    };
    totals.categories().iter().find(|total| {
        total.account() == account
            && total.category() == category
            && total.currency() == currency
            && total.payer_account() == "123456789012"
            && total.service() == "AmazonEC2"
            && total.region() == "us-east-1"
            && total.period().year() == 2026
            && total.period().month() == month
    }).unwrap_or_else(|| panic!(
        "fixture bucket missing: account={account:?}, category={category:?}, currency={currency:?}, \
         payer_account=123456789012, service=AmazonEC2, region=us-east-1, period=2026-{month:02}; \
         observed category buckets={:?}",
        totals.categories(),
    ))
}

type BucketOracleKey = (u8, u8, [u8; 3], u8);
type AccountOracleKey = (u8, [u8; 3], u8);
type ScopeOracleKey = ([u8; 3], u8);

#[derive(Clone, Copy)]
struct GeneratedCharge {
    account: u8,
    category: u8,
    currency: u8,
    period: u8,
    units: i16,
}

#[derive(Default)]
struct ScopeOracle {
    source: i128,
    attributed: i128,
    unallocated: i128,
    line_count: usize,
    attributed_line_count: usize,
    unallocated_line_count: usize,
}

#[derive(Default)]
struct AllocationOracle {
    buckets: BTreeMap<BucketOracleKey, i128>,
    sources: BTreeMap<BucketOracleKey, Vec<usize>>,
    accounts: BTreeMap<AccountOracleKey, i128>,
    account_line_counts: BTreeMap<AccountOracleKey, usize>,
    scopes: BTreeMap<ScopeOracleKey, ScopeOracle>,
}

fn add_oracle_amount(total: &mut i128, amount: i128) -> Result<(), TestCaseError> {
    *total = total
        .checked_add(amount)
        .ok_or_else(|| TestCaseError::fail("oracle sum overflow"))?;
    Ok(())
}

fn add_oracle_count(total: &mut usize) -> Result<(), TestCaseError> {
    *total = total
        .checked_add(1)
        .ok_or_else(|| TestCaseError::fail("oracle count overflow"))?;
    Ok(())
}

fn account_oracle_code(account: AccountIdentity<'_>) -> u8 {
    match account {
        AccountIdentity::Account("123456789012") => 0,
        AccountIdentity::Account("210987654321") => 1,
        AccountIdentity::Account(_) => 3,
        AccountIdentity::UnallocatedAccount => 2,
    }
}

fn category_oracle_code(category: ChargeCategory) -> u8 {
    match category {
        ChargeCategory::Usage => 0,
        ChargeCategory::Credit => 1,
        ChargeCategory::Refund => 2,
        ChargeCategory::Tax => 3,
        ChargeCategory::Fee => 4,
        ChargeCategory::Discount => 5,
        ChargeCategory::Commitment => 6,
        ChargeCategory::Unclassified => 7,
    }
}

fn category_from_case(code: u8) -> (&'static str, u8) {
    match code {
        0 => ("Usage", 0),
        1 => ("Credit", 1),
        2 => ("Refund", 2),
        3 => ("Tax", 3),
        4 => ("Fee", 4),
        5 => ("Discount", 5),
        6 => ("CommitmentFee", 6),
        _ => ("OtherCharge", 7),
    }
}

fn period_code(month: u8) -> u8 {
    if month == 1 { 0 } else { 1 }
}

fn currency_from_case(code: u8) -> &'static str {
    match code {
        0 => "USD",
        _ => "EUR",
    }
}

fn period_from_case(code: u8) -> &'static str {
    match code {
        0 => "2026-01-01T00:00:00Z",
        _ => "2026-02-01T00:00:00Z",
    }
}

fn decimal_for_units(units: i16) -> String {
    let signed = i32::from(units);
    let magnitude = signed.abs();
    let sign = if signed < 0 { "-" } else { "" };
    format!("{sign}0.{magnitude:010}")
}

fn generated_rows<'a>(
    charges: &[GeneratedCharge],
    amounts: &'a [String],
) -> Vec<Cur2ExportRow<'a>> {
    charges
        .iter()
        .zip(amounts)
        .enumerate()
        .map(|(index, (charge, amount))| {
            let (line_item_type, _) = category_from_case(charge.category);
            let (usage_account, _) = account_from_case(charge.account);
            Cur2ExportRow {
                row_number: index.saturating_add(1),
                line_item_type: Some(line_item_type),
                reservation_arn: None,
                bill_billing_period_start_date: Some(period_from_case(charge.period)),
                payer_account: Some("123456789012"),
                usage_account,
                region: Some("us-east-1"),
                service: Some("AmazonEC2"),
                usage: Some("BoxUsage:m7i.large"),
                usage_start: Some("2026-01-05T12:00:00Z"),
                usage_end: Some("2026-01-05T13:00:00Z"),
                usage_amount: Some("1"),
                amount: Some(amount),
                currency: Some(currency_from_case(charge.currency)),
                resource_id: None,

                bedrock_model: None,
            }
        })
        .collect()
}

fn public_allocation<'data>(
    rows: &[Cur2ExportRow<'data>],
) -> Result<AccountCategoryTotals<'data, 'static>, TestCaseError> {
    let file = BillFile::ingest("generated-ledger", rows)
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
    let reconciliation =
        reconcile_bill(&[file]).map_err(|error| TestCaseError::fail(error.to_string()))?;
    allocate_accounts(&reconciliation).map_err(|error| TestCaseError::fail(error.to_string()))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B1_3013),
        ..ProptestConfig::default()
    })]

    #[test]
    fn generated_public_cur_allocation_conserves_signed_totals_and_is_order_independent(
        generated in prop::collection::vec(
            (0_u8..3, 0_u8..8, 0_u8..2, 0_u8..2, -1000_i16..=1000_i16),
            1..=24,
        ),
    ) {
        let charges: Vec<_> = generated.iter().map(|(account, category, currency, period, units)| GeneratedCharge {
            account: *account,
            category: *category,
            currency: *currency,
            period: *period,
            units: *units,
        }).collect();
        let amounts: Vec<_> = charges.iter().map(|charge| decimal_for_units(charge.units)).collect();
        let rows = generated_rows(&charges, &amounts);
        let mut oracle = AllocationOracle::default();
        for (index, charge) in charges.iter().enumerate() {
            let (_, account) = account_from_case(charge.account);
            let (_, category) = category_from_case(charge.category);
            let currency = if charge.currency == 0 { *b"USD" } else { *b"EUR" };
            record_oracle(&mut oracle, account, category, currency, charge.period,
                i128::from(charge.units), index)?;
        }

        let totals = public_allocation(&rows)?;
        assert_generated_matches_oracle(&totals, &oracle)?;

        let mut reversed_rows = rows.clone();
        reversed_rows.reverse();
        let reversed_file = BillFile::ingest("generated-ledger-reversed", &reversed_rows)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let reversed_reconciliation = reconcile_bill(&[reversed_file])
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let reversed_totals = allocate_accounts(&reversed_reconciliation)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(bucket_signature(&totals), bucket_signature(&reversed_totals));
        prop_assert_eq!(account_signature(&totals), account_signature(&reversed_totals));
        prop_assert_eq!(scope_signature(&totals), scope_signature(&reversed_totals));
    }
}

fn account_from_case(code: u8) -> (Option<&'static str>, u8) {
    match code {
        0 => (Some("123456789012"), 0),
        1 => (Some("210987654321"), 1),
        _ => (None, 2),
    }
}

fn record_oracle(
    oracle: &mut AllocationOracle,
    account: u8,
    category: u8,
    currency: [u8; 3],
    period: u8,
    amount: i128,
    source_index: usize,
) -> Result<(), TestCaseError> {
    let bucket = (account, category, currency, period);
    add_oracle_amount(oracle.buckets.entry(bucket).or_default(), amount)?;
    oracle.sources.entry(bucket).or_default().push(source_index);
    let account_key = (account, currency, period);
    add_oracle_amount(oracle.accounts.entry(account_key).or_default(), amount)?;
    add_oracle_count(oracle.account_line_counts.entry(account_key).or_default())?;
    let scope_key = (currency, period);
    let scope = oracle.scopes.entry(scope_key).or_default();
    add_oracle_amount(&mut scope.source, amount)?;
    add_oracle_count(&mut scope.line_count)?;
    if account == 2 {
        add_oracle_amount(&mut scope.unallocated, amount)?;
        add_oracle_count(&mut scope.unallocated_line_count)?;
    } else {
        add_oracle_amount(&mut scope.attributed, amount)?;
        add_oracle_count(&mut scope.attributed_line_count)?;
    }
    Ok(())
}

fn bucket_signature(
    totals: &AccountCategoryTotals<'_, '_>,
) -> Vec<(u8, u8, [u8; 3], u8, i128, usize)> {
    totals
        .categories()
        .iter()
        .map(|total| {
            (
                account_oracle_code(total.account()),
                category_oracle_code(total.category()),
                total.currency().code(),
                period_code(total.period().month()),
                total.amount().scaled_units(),
                total.line_count(),
            )
        })
        .collect()
}

fn account_signature(
    totals: &AccountCategoryTotals<'_, '_>,
) -> Vec<(u8, [u8; 3], u8, i128, usize)> {
    totals
        .accounts()
        .iter()
        .map(|total| {
            (
                account_oracle_code(total.account()),
                total.currency().code(),
                period_code(total.period().month()),
                total.amount().scaled_units(),
                total.line_count(),
            )
        })
        .collect()
}

fn scope_signature(
    totals: &AccountCategoryTotals<'_, '_>,
) -> Vec<([u8; 3], u8, i128, i128, i128, usize, usize, usize)> {
    totals
        .scopes()
        .iter()
        .map(|total| {
            (
                total.currency().code(),
                period_code(total.period().month()),
                total.source_total().scaled_units(),
                total.attributed_total().scaled_units(),
                total.unallocated_total().scaled_units(),
                total.source_line_count(),
                total.attributed_line_count(),
                total.unallocated_line_count(),
            )
        })
        .collect()
}

fn assert_generated_matches_oracle(
    totals: &AccountCategoryTotals<'_, '_>,
    oracle: &AllocationOracle,
) -> Result<(), TestCaseError> {
    prop_assert_eq!(totals.categories().len(), oracle.buckets.len());
    for total in totals.categories() {
        let key = (
            account_oracle_code(total.account()),
            category_oracle_code(total.category()),
            total.currency().code(),
            period_code(total.period().month()),
        );
        let Some(expected_amount) = oracle.buckets.get(&key) else {
            return Err(TestCaseError::fail("unexpected public CUR category bucket"));
        };
        prop_assert_eq!(total.amount().scaled_units(), *expected_amount);
        let Some(expected_sources) = oracle.sources.get(&key) else {
            return Err(TestCaseError::fail("oracle provenance missing bucket"));
        };
        prop_assert_eq!(total.line_count(), expected_sources.len());
        prop_assert_eq!(total.source_ids().len(), expected_sources.len());
        for (source_id, expected_index) in total.source_ids().iter().zip(expected_sources) {
            prop_assert_eq!(
                source_id,
                &AccountSourceIdentity::CurRow {
                    source_file_id: "generated-ledger",
                    source_line_index: *expected_index,
                }
            );
        }
    }
    prop_assert_eq!(totals.accounts().len(), oracle.accounts.len());
    for total in totals.accounts() {
        let key = (
            account_oracle_code(total.account()),
            total.currency().code(),
            period_code(total.period().month()),
        );
        let Some(expected_amount) = oracle.accounts.get(&key) else {
            return Err(TestCaseError::fail("unexpected public CUR account total"));
        };
        prop_assert_eq!(total.amount().scaled_units(), *expected_amount);
        let Some(expected_count) = oracle.account_line_counts.get(&key) else {
            return Err(TestCaseError::fail("oracle account line count missing"));
        };
        prop_assert_eq!(total.line_count(), *expected_count);
    }
    prop_assert_eq!(totals.scopes().len(), oracle.scopes.len());
    for total in totals.scopes() {
        let Some(expected) = oracle
            .scopes
            .get(&(total.currency().code(), period_code(total.period().month())))
        else {
            return Err(TestCaseError::fail("unexpected public CUR scope total"));
        };
        prop_assert_eq!(total.source_total().scaled_units(), expected.source);
        prop_assert_eq!(total.attributed_total().scaled_units(), expected.attributed);
        prop_assert_eq!(
            total.unallocated_total().scaled_units(),
            expected.unallocated
        );
        prop_assert_eq!(total.source_line_count(), expected.line_count);
        prop_assert_eq!(
            total.attributed_line_count(),
            expected.attributed_line_count
        );
        prop_assert_eq!(
            total.unallocated_line_count(),
            expected.unallocated_line_count
        );
        let Some(reconciled_total) = expected.attributed.checked_add(expected.unallocated) else {
            return Err(TestCaseError::fail("oracle attribution sum overflow"));
        };
        prop_assert_eq!(expected.source, reconciled_total);
    }
    Ok(())
}

fn cur_fixture() -> [Cur2ExportRow<'static>; 7] {
    [
        row(
            1,
            "123456789012",
            "Usage",
            "0.0000000010",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
        row(
            2,
            "123456789012",
            "Credit",
            "-0.0000000002",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
        row(
            3,
            "210987654321",
            "Tax",
            "0.0000000003",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
        row(
            4,
            "123456789012",
            "Refund",
            "-0.0000000001",
            "USD",
            "2026-02-01T00:00:00Z",
        ),
        row(
            5,
            "210987654321",
            "Usage",
            "0.0000000004",
            "EUR",
            "2026-01-01T00:00:00Z",
        ),
        row(
            6,
            "123456789012",
            "Usage",
            "0.0000000005",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
        Cur2ExportRow {
            payer_account: Some("999999999999"),
            service: Some("AWSLambda"),
            region: Some("us-west-2"),
            ..row(
                7,
                "123456789012",
                "Usage",
                "0.0000000002",
                "USD",
                "2026-01-01T00:00:00Z",
            )
        },
    ]
}

#[test]
fn public_cur_consumer_reconciles_category_and_account_totals_independent_of_input_order() {
    let rows = cur_fixture();
    let file = BillFile::ingest("allocation-fixture", &rows).expect("CUR file ingests");
    let reconciliation = reconcile_bill(&[file]).expect("ledger reconciles");
    let totals = allocate_accounts(&reconciliation).expect("account aggregation succeeds");
    assert_eq!(
        totals.observation(),
        AccountAggregationObservation::ObservedLines
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("123456789012"),
            ChargeCategory::Usage,
            Currency::USD
        )
        .amount()
        .scaled_units(),
        15
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("123456789012"),
            ChargeCategory::Credit,
            Currency::USD
        )
        .amount()
        .scaled_units(),
        -2
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("210987654321"),
            ChargeCategory::Tax,
            Currency::USD
        )
        .amount()
        .scaled_units(),
        3
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("123456789012"),
            ChargeCategory::Refund,
            Currency::USD
        )
        .amount()
        .scaled_units(),
        -1
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("210987654321"),
            ChargeCategory::Usage,
            Currency::EUR
        )
        .amount()
        .scaled_units(),
        4
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("123456789012"),
            ChargeCategory::Refund,
            Currency::USD
        )
        .line_count(),
        1
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("210987654321"),
            ChargeCategory::Usage,
            Currency::EUR
        )
        .line_count(),
        1
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("123456789012"),
            ChargeCategory::Usage,
            Currency::USD
        )
        .service(),
        "AmazonEC2"
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("123456789012"),
            ChargeCategory::Usage,
            Currency::USD
        )
        .region(),
        "us-east-1"
    );
    let account_a = totals
        .accounts()
        .iter()
        .find(|total| {
            total.account() == AccountIdentity::Account("123456789012")
                && total.payer_account() == "123456789012"
                && total.currency() == Currency::USD
                && total.period().year() == 2026
                && total.period().month() == 1
        })
        .expect("account subtotal is scoped");
    assert_eq!(account_a.amount().scaled_units(), 13);
    assert_eq!(account_a.payer_account(), "123456789012");
    let account_b = totals
        .accounts()
        .iter()
        .find(|total| {
            total.account() == AccountIdentity::Account("210987654321")
                && total.payer_account() == "123456789012"
                && total.currency() == Currency::USD
                && total.period().year() == 2026
                && total.period().month() == 1
        })
        .expect("second account subtotal is scoped");
    assert_eq!(account_b.amount().scaled_units(), 3);
    let usd_january = totals
        .scopes()
        .iter()
        .find(|total| {
            total.payer_account() == "123456789012"
                && total.currency() == Currency::USD
                && total.period().year() == 2026
                && total.period().month() == 1
        })
        .expect("USD January scope exists");
    assert_eq!(usd_january.source_total().scaled_units(), 16);
    assert_eq!(usd_january.attributed_total().scaled_units(), 16);
    assert_eq!(usd_january.unallocated_total().scaled_units(), 0);
    assert_eq!(usd_january.source_line_count(), 4);
    let february_refund = totals
        .scopes()
        .iter()
        .find(|total| {
            total.payer_account() == "123456789012"
                && total.currency() == Currency::USD
                && total.period().year() == 2026
                && total.period().month() == 2
        })
        .expect("February scope preserves the signed refund");
    assert_eq!(february_refund.source_total().scaled_units(), -1);
    assert_eq!(february_refund.attributed_total().scaled_units(), -1);
    assert_eq!(february_refund.unallocated_total().scaled_units(), 0);
    assert_eq!(february_refund.source_line_count(), 1);
    let eur_scope = totals
        .scopes()
        .iter()
        .find(|total| {
            total.payer_account() == "123456789012"
                && total.service() == "AmazonEC2"
                && total.region() == "us-east-1"
                && total.currency() == Currency::EUR
                && total.period().year() == 2026
                && total.period().month() == 1
        })
        .expect("EUR scope is kept distinct");
    assert_eq!(eur_scope.source_total().scaled_units(), 4);
    assert_eq!(eur_scope.source_line_count(), 1);
    assert_eq!(eur_scope.attributed_total().scaled_units(), 4);
    assert_eq!(eur_scope.unallocated_total().scaled_units(), 0);
    let lambda = totals
        .scopes()
        .iter()
        .find(|total| {
            total.payer_account() == "999999999999"
                && total.service() == "AWSLambda"
                && total.region() == "us-west-2"
                && total.currency() == Currency::USD
                && total.period().year() == 2026
                && total.period().month() == 1
        })
        .expect("separate payer and service scope is retained");
    assert_eq!(lambda.source_total().scaled_units(), 2);
    assert_eq!(lambda.source_line_count(), 1);
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("123456789012"),
            ChargeCategory::Usage,
            Currency::USD
        )
        .line_count(),
        2
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("123456789012"),
            ChargeCategory::Refund,
            Currency::USD
        )
        .source_ids(),
        &[AccountSourceIdentity::CurRow {
            source_file_id: "allocation-fixture",
            source_line_index: 3
        }]
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("210987654321"),
            ChargeCategory::Usage,
            Currency::EUR
        )
        .source_ids(),
        &[AccountSourceIdentity::CurRow {
            source_file_id: "allocation-fixture",
            source_line_index: 4
        }]
    );
    assert_eq!(
        bucket(
            &totals,
            AccountIdentity::Account("123456789012"),
            ChargeCategory::Usage,
            Currency::USD
        )
        .source_ids(),
        &[
            AccountSourceIdentity::CurRow {
                source_file_id: "allocation-fixture",
                source_line_index: 0
            },
            AccountSourceIdentity::CurRow {
                source_file_id: "allocation-fixture",
                source_line_index: 5
            },
        ],
    );

    let reversed_rows: Vec<_> = rows.iter().rev().copied().collect();
    let reversed_file =
        BillFile::ingest("allocation-reversed", &reversed_rows).expect("reversed CUR ingests");
    let reordered =
        allocate_accounts(&reconcile_bill(&[reversed_file]).expect("reversed ledger reconciles"))
            .expect("reverse input order gives the same aggregation");
    let category_totals: Vec<_> = totals
        .categories()
        .iter()
        .map(|total| {
            (
                total.account().account_id().map(str::to_owned),
                total.account().is_unallocated(),
                total.category(),
                total.amount(),
                total.line_count(),
                total.currency(),
                total.payer_account().to_owned(),
                total.service().to_owned(),
                total.region().to_owned(),
                total.period().as_str().to_owned(),
            )
        })
        .collect();
    let reordered_category_totals: Vec<_> = reordered
        .categories()
        .iter()
        .map(|total| {
            (
                total.account().account_id().map(str::to_owned),
                total.account().is_unallocated(),
                total.category(),
                total.amount(),
                total.line_count(),
                total.currency(),
                total.payer_account().to_owned(),
                total.service().to_owned(),
                total.region().to_owned(),
                total.period().as_str().to_owned(),
            )
        })
        .collect();
    let account_totals: Vec<_> = totals
        .accounts()
        .iter()
        .map(|total| {
            (
                total.account().account_id().map(str::to_owned),
                total.account().is_unallocated(),
                total.amount(),
                total.line_count(),
                total.currency(),
                total.payer_account().to_owned(),
                total.service().to_owned(),
                total.region().to_owned(),
                total.period().as_str().to_owned(),
            )
        })
        .collect();
    let reordered_account_totals: Vec<_> = reordered
        .accounts()
        .iter()
        .map(|total| {
            (
                total.account().account_id().map(str::to_owned),
                total.account().is_unallocated(),
                total.amount(),
                total.line_count(),
                total.currency(),
                total.payer_account().to_owned(),
                total.service().to_owned(),
                total.region().to_owned(),
                total.period().as_str().to_owned(),
            )
        })
        .collect();
    let scope_totals: Vec<_> = totals
        .scopes()
        .iter()
        .map(|total| {
            (
                total.source_total(),
                total.attributed_total(),
                total.unallocated_total(),
                total.source_line_count(),
                total.attributed_line_count(),
                total.unallocated_line_count(),
                total.currency(),
                total.payer_account().to_owned(),
                total.service().to_owned(),
                total.region().to_owned(),
                total.period().as_str().to_owned(),
            )
        })
        .collect();
    let reordered_scope_totals: Vec<_> = reordered
        .scopes()
        .iter()
        .map(|total| {
            (
                total.source_total(),
                total.attributed_total(),
                total.unallocated_total(),
                total.source_line_count(),
                total.attributed_line_count(),
                total.unallocated_line_count(),
                total.currency(),
                total.payer_account().to_owned(),
                total.service().to_owned(),
                total.region().to_owned(),
                total.period().as_str().to_owned(),
            )
        })
        .collect();
    assert_eq!(category_totals, reordered_category_totals);
    assert_eq!(account_totals, reordered_account_totals);
    assert_eq!(scope_totals, reordered_scope_totals);
}

#[test]
fn missing_identity_stays_unallocated_and_absent_ledger_is_rejected() {
    let missing_rows = [Cur2ExportRow {
        usage_account: None,
        ..row(
            30,
            "123456789012",
            "Usage",
            "0.0000000004",
            "USD",
            "2026-01-01T00:00:00Z",
        )
    }];
    let valid_rows = [row(
        30,
        "123456789012",
        "Usage",
        "0.0000000010",
        "USD",
        "2026-01-01T00:00:00Z",
    )];
    let valid_file =
        BillFile::ingest("valid-adjacent", &valid_rows).expect("valid source row ingests");
    let valid_reconciliation = reconcile_bill(&[valid_file]).expect("valid ledger reconciles");
    let valid_totals = allocate_accounts(&valid_reconciliation).expect("valid allocation succeeds");
    assert_eq!(valid_totals.scopes()[0].source_total().scaled_units(), 10);

    let missing_file = BillFile::ingest("missing-adjacent", &missing_rows)
        .expect("missing account remains observable");
    let missing_reconciliation =
        reconcile_bill(&[missing_file]).expect("missing-account ledger reconciles");
    let missing_totals =
        allocate_accounts(&missing_reconciliation).expect("missing account is unallocated");
    let recovered_totals = allocate_accounts(&valid_reconciliation)
        .expect("fresh call recovers after missing identity");
    assert_eq!(recovered_totals, valid_totals);
    let missing_bucket = bucket(
        &missing_totals,
        AccountIdentity::UnallocatedAccount,
        ChargeCategory::Usage,
        Currency::USD,
    );
    assert_eq!(missing_bucket.amount().scaled_units(), 4);
    assert_eq!(missing_bucket.line_count(), 1);
    assert_eq!(
        missing_bucket.source_ids(),
        &[AccountSourceIdentity::CurRow {
            source_file_id: "missing-adjacent",
            source_line_index: 0
        }]
    );
    assert_eq!(missing_totals.scopes()[0].source_total().scaled_units(), 4);
    assert_eq!(
        missing_totals.scopes()[0]
            .unallocated_total()
            .scaled_units(),
        4
    );

    let duplicate_rows = [
        row(
            31,
            "210987654321",
            "Usage",
            "0.0000000002",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
        row(
            31,
            "210987654321",
            "Usage",
            "0.0000000003",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
    ];
    let files = [
        BillFile::ingest("same-payer-file-a", &duplicate_rows[..1]).expect("first file ingests"),
        BillFile::ingest("same-payer-file-b", &duplicate_rows[1..]).expect("second file ingests"),
    ];
    let distinct_totals =
        allocate_accounts(&reconcile_bill(&files).expect("both source files reconcile"))
            .expect("same row number does not collide across files");
    let distinct_bucket = bucket(
        &distinct_totals,
        AccountIdentity::Account("210987654321"),
        ChargeCategory::Usage,
        Currency::USD,
    );
    assert_eq!(distinct_bucket.amount().scaled_units(), 5);
    assert_eq!(distinct_bucket.line_count(), 2);
    assert_eq!(
        distinct_bucket.source_ids(),
        &[
            AccountSourceIdentity::CurRow {
                source_file_id: "same-payer-file-a",
                source_line_index: 0
            },
            AccountSourceIdentity::CurRow {
                source_file_id: "same-payer-file-b",
                source_line_index: 0
            },
        ]
    );

    let period = BillingPeriod::parse("2026-01").expect("valid month");
    let missing = AccountCharge::new(AccountChargeInput {
        source_id: "row-missing-account",
        account_id: None,
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(4, Currency::USD),
        category: ChargeCategory::Unclassified,
    })
    .expect("missing account is valid evidence for unallocated bucket");
    let known = AccountCharge::new(AccountChargeInput {
        source_id: "row-known-account",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(10, Currency::USD),
        category: ChargeCategory::Usage,
    })
    .expect("valid account identity");
    let totals = allocate_account_charges(&[missing, known]).expect("both charges retained");
    assert_eq!(
        totals
            .categories()
            .iter()
            .find(|total| total.category() == ChargeCategory::Usage)
            .expect("account usage category retained")
            .source_ids(),
        &[AccountSourceIdentity::External("row-known-account")]
    );
    let unallocated = bucket(
        &totals,
        AccountIdentity::UnallocatedAccount,
        ChargeCategory::Unclassified,
        Currency::USD,
    );
    assert_eq!(unallocated.amount().scaled_units(), 4);
    assert_eq!(unallocated.line_count(), 1);
    assert_eq!(
        unallocated.source_ids(),
        &[AccountSourceIdentity::External("row-missing-account")]
    );
    let scope = totals.scopes().first().expect("scope exists");
    assert_eq!(scope.service(), "AmazonEC2");
    assert_eq!(scope.region(), "us-east-1");
    assert_eq!(scope.source_total().scaled_units(), 14);
    assert_eq!(scope.payer_account(), "123456789012");
    assert_eq!(scope.attributed_total().scaled_units(), 10);
    assert_eq!(scope.unallocated_total().scaled_units(), 4);
    assert_eq!(scope.source_line_count(), 2);
    assert_eq!(scope.attributed_line_count(), 1);
    assert_eq!(scope.unallocated_line_count(), 1);

    assert_eq!(
        reconcile_bill(&[]),
        Err(inventory_assessment::finance::bill::BillError::EmptyInput),
    );

    let empty = allocate_account_charges(&[]).expect("empty public allocation is observed");
    assert_eq!(
        empty.observation(),
        AccountAggregationObservation::ObservedEmpty
    );
    assert!(empty.categories().is_empty());
    assert!(empty.accounts().is_empty());
    assert!(empty.scopes().is_empty());
}

#[test]
fn repeated_provenance_is_bounded_before_snapshot_copy() -> Result<(), AccountAllocationError> {
    let period = BillingPeriod::parse("2026-01").expect("valid month");
    let source_id = "s".repeat(MAX_ACCOUNT_SOURCE_ID_BYTES);
    let charge = AccountCharge::new(AccountChargeInput {
        source_id: &source_id,
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(1, Currency::USD),
        category: ChargeCategory::Usage,
    })?;
    let count = MAX_ACCOUNT_SNAPSHOT_BYTES / source_id.len() + 1;
    let charges = vec![charge; count];
    assert!(matches!(
        allocate_account_charges_snapshot(&charges),
        Err(AccountAllocationError::SnapshotTooLarge),
    ));
    Ok(())
}

#[test]
fn source_provenance_is_sorted_and_keeps_duplicate_references() {
    let period = BillingPeriod::parse("2026-01").expect("valid month");
    let later = AccountCharge::new(AccountChargeInput {
        source_id: "row-z",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(4, Currency::USD),
        category: ChargeCategory::Usage,
    })
    .expect("valid charge");
    let earlier = AccountCharge::new(AccountChargeInput {
        source_id: "row-a",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(-3, Currency::USD),
        category: ChargeCategory::Usage,
    })
    .expect("valid reversal");
    let duplicate = AccountCharge::new(AccountChargeInput {
        source_id: "row-z",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(4, Currency::USD),
        category: ChargeCategory::Usage,
    })
    .expect("repeated source reference remains explicit");
    let totals =
        allocate_account_charges(&[later, earlier, duplicate]).expect("signed total reconciles");
    let usage = bucket(
        &totals,
        AccountIdentity::Account("123456789012"),
        ChargeCategory::Usage,
        Currency::USD,
    );
    assert_eq!(usage.amount().scaled_units(), 5);
    assert_eq!(usage.line_count(), 3);
    assert_eq!(
        usage.source_ids(),
        &[
            AccountSourceIdentity::External("row-a"),
            AccountSourceIdentity::External("row-z"),
            AccountSourceIdentity::External("row-z"),
        ]
    );
    let reversed = allocate_account_charges(&[duplicate, earlier, later])
        .expect("permutation remains canonical");
    assert_eq!(totals, reversed);
}

#[test]
fn source_provenance_retains_duplicate_references_and_signed_reversals() {
    let period = BillingPeriod::parse("2026-01").expect("valid month");
    let positive = AccountCharge::new(AccountChargeInput {
        source_id: "same-row",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(4, Currency::USD),
        category: ChargeCategory::Usage,
    })
    .expect("valid charge");
    let reversal = AccountCharge::new(AccountChargeInput {
        source_id: "same-row",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(-3, Currency::USD),
        category: ChargeCategory::Usage,
    })
    .expect("valid reversal");
    let totals = allocate_account_charges(&[positive, reversal])
        .expect("signed source total is representable");
    let usage = bucket(
        &totals,
        AccountIdentity::Account("123456789012"),
        ChargeCategory::Usage,
        Currency::USD,
    );
    assert_eq!(usage.amount().scaled_units(), 1);
    assert_eq!(usage.line_count(), 2);
    assert_eq!(
        usage.source_ids(),
        &[
            AccountSourceIdentity::External("same-row"),
            AccountSourceIdentity::External("same-row"),
        ]
    );
    let reordered =
        allocate_account_charges(&[reversal, positive]).expect("reordering is canonical");
    assert_eq!(totals, reordered);
}

#[test]
fn invalid_usage_account_is_rejected_before_bill_ingest() {
    let rows = [Cur2ExportRow {
        usage_account: Some("not-an-aws-id"),
        ..row(
            80,
            "123456789012",
            "Usage",
            "4",
            "USD",
            "2026-01-01T00:00:00Z",
        )
    }];
    assert!(matches!(
        BillFile::ingest("invalid-normalized-account", &rows),
        Err(inventory_assessment::finance::bill::BillError::Cur2Adapter(
            Cur2AdapterError::InvalidAccount {
                field: inventory_assessment::finance::cur_line::CurField::UsageAccount,
                ..
            }
        )),
    ));
}

#[test]
fn account_line_limit_rejects_excess_and_accepts_the_limit() {
    let period = BillingPeriod::parse("2026-01").expect("valid month");
    let line = AccountCharge::new(AccountChargeInput {
        source_id: "same-source",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(1, Currency::USD),
        category: ChargeCategory::Usage,
    })
    .expect("valid allocation input");
    let at_limit = vec![line; MAX_ACCOUNT_ALLOCATION_LINES];
    let allocated = allocate_account_charges(&at_limit).expect("configured line limit is accepted");
    assert_eq!(
        allocated.categories()[0].line_count(),
        MAX_ACCOUNT_ALLOCATION_LINES
    );
    assert_eq!(
        allocated.categories()[0].amount().scaled_units(),
        MAX_ACCOUNT_ALLOCATION_LINES as i128
    );
    let over_limit = vec![line; MAX_ACCOUNT_ALLOCATION_LINES + 1];
    assert_eq!(
        allocate_account_charges(&over_limit),
        Err(AccountAllocationError::TooManyLines)
    );
}

#[test]
fn attributed_partition_overflow_rejects_a_representable_scope_net()
-> Result<(), Box<dyn std::error::Error>> {
    let period = BillingPeriod::parse("2026-01")?;
    let charge = |source_id: &'static str, account_id: Option<&'static str>, amount, category| {
        AccountCharge::new(AccountChargeInput {
            source_id,
            account_id,
            period,
            payer_account: "123456789012",
            service: "AmazonEC2",
            region: "us-east-1",
            amount: Money::new(amount, Currency::USD),
            category,
        })
    };
    for (endpoint, offset) in [(i128::MAX, 1_i128), (i128::MIN, -1_i128)] {
        let first = charge(
            "row-endpoint",
            Some("123456789012"),
            endpoint,
            ChargeCategory::Usage,
        )?;
        let second = charge(
            "row-extra",
            Some("210987654321"),
            offset,
            ChargeCategory::Usage,
        )?;
        let cancel = charge("row-unallocated", None, -offset, ChargeCategory::Credit)?;
        assert_eq!(
            allocate_account_charges(&[first, second, cancel]),
            Err(AccountAllocationError::Overflow)
        );
        let valid = allocate_account_charges(&[first, cancel])?;
        let scope = valid.scopes().first().ok_or("expected scope")?;
        assert_eq!(
            Some(scope.source_total().scaled_units()),
            endpoint.checked_sub(offset)
        );
        assert_eq!(scope.attributed_total().scaled_units(), endpoint);
        assert_eq!(scope.unallocated_total().scaled_units(), -offset);
    }
    Ok(())
}

#[test]
fn overflow_rejects_without_state_and_a_fresh_call_recovers() {
    let period = BillingPeriod::parse("2026-01").expect("valid month");
    let maximum = AccountCharge::new(AccountChargeInput {
        source_id: "row-overflow",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(i128::MAX, Currency::USD),
        category: ChargeCategory::Usage,
    })
    .expect("valid max amount");
    let one = AccountCharge::new(AccountChargeInput {
        source_id: "row-recovery",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(1, Currency::USD),
        category: ChargeCategory::Usage,
    })
    .expect("valid amount");
    assert_eq!(
        allocate_account_charges(&[maximum, one]),
        Err(AccountAllocationError::Overflow),
    );
    assert_eq!(
        AccountCharge::new(AccountChargeInput {
            source_id: "row-invalid-account",
            account_id: Some("bad-account"),
            period,
            payer_account: "123456789012",
            service: "AmazonEC2",
            region: "us-east-1",
            amount: Money::new(1, Currency::USD),
            category: ChargeCategory::Usage,
        }),
        Err(AccountAllocationError::InvalidAccountIdentity),
    );

    let recovered = allocate_account_charges(&[one]).expect("new call succeeds after overflow");
    assert_eq!(recovered.categories().len(), 1);
    assert_eq!(recovered.categories()[0].amount().scaled_units(), 1);

    let positive = AccountCharge::new(AccountChargeInput {
        source_id: "row-edge-max",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(i128::MAX, Currency::USD),
        category: ChargeCategory::Usage,
    })
    .expect("valid maximum amount");
    let offset = AccountCharge::new(AccountChargeInput {
        source_id: "row-edge-plus",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(1, Currency::USD),
        category: ChargeCategory::Credit,
    })
    .expect("valid positive offset");
    let correction = AccountCharge::new(AccountChargeInput {
        source_id: "row-edge-negative",
        account_id: Some("123456789012"),
        period,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(-1, Currency::USD),
        category: ChargeCategory::Refund,
    })
    .expect("valid negative correction");
    let reconciled = allocate_account_charges(&[positive, offset, correction])
        .expect("intermediate category sums must not overflow a representable total");
    assert_eq!(reconciled.accounts()[0].amount().scaled_units(), i128::MAX);
    assert_eq!(
        reconciled.scopes()[0].source_total().scaled_units(),
        i128::MAX
    );
    assert_eq!(
        reconciled.scopes()[0].attributed_total().scaled_units(),
        i128::MAX
    );
    assert_eq!(reconciled.scopes()[0].unallocated_total().scaled_units(), 0);
}

#[test]
fn empty_bill_region_is_allocated_as_its_own_scope_but_caller_charges_still_require_one() {
    let rows = [
        Cur2ExportRow {
            region: Some(""),
            line_item_type: Some("Tax"),
            ..row(
                40,
                "123456789012",
                "Tax",
                "1.5",
                "USD",
                "2026-01-01T00:00:00Z",
            )
        },
        row(
            41,
            "123456789012",
            "Usage",
            "2",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
    ];
    let file = BillFile::ingest("empty-region", &rows).expect("empty region is a valid CUR line");
    let reconciliation = reconcile_bill(&[file]).expect("ledger reconciles");
    let totals = allocate_accounts(&reconciliation).expect("empty region is allocated");
    let empty = totals
        .accounts()
        .iter()
        .find(|total| total.region().is_empty())
        .expect("empty-region bucket");
    assert_eq!(empty.amount().scaled_units(), 15_000_000_000);
    assert_eq!(empty.line_count(), 1);
    let regional = totals
        .accounts()
        .iter()
        .find(|total| total.region() == "us-east-1")
        .expect("regional bucket");
    assert_eq!(regional.amount().scaled_units(), 20_000_000_000);
    assert_eq!(
        AccountCharge::new(AccountChargeInput {
            source_id: "caller",
            account_id: None,
            period: BillingPeriod::parse("2026-01").expect("period"),
            payer_account: "123456789012",
            service: "AmazonEC2",
            region: "",
            amount: Money::new(1, Currency::USD),
            category: ChargeCategory::Usage,
        }),
        Err(AccountAllocationError::InvalidGroupingIdentity)
    );
}

#[test]
fn external_account_charges_reject_inconsistent_billing_periods() {
    let valid = BillingPeriod::parse("2026-01").expect("valid month");
    let charge = |period| {
        AccountCharge::new(AccountChargeInput {
            source_id: "period-check",
            account_id: Some("111111111111"),
            period,
            payer_account: "123456789012",
            service: "AmazonEC2",
            region: "us-east-1",
            amount: Money::new(1, Currency::USD),
            category: ChargeCategory::Usage,
        })
    };
    let good = charge(valid).expect("canonical period is accepted");
    let result = allocate_account_charges(&[good]).expect("valid charge allocates");
    assert_eq!(result.scopes().len(), 1);
    assert_eq!(result.scopes()[0].period(), valid);
    assert_eq!(result.scopes()[0].source_total().scaled_units(), 1);

    let mut wrong_month = valid;
    wrong_month.month = 2;
    let mut wrong_year = valid;
    wrong_year.year = 2027;
    let mut wrong_raw = valid;
    wrong_raw.raw = "2026-02";
    let mut invalid_raw = valid;
    invalid_raw.raw = "2026-13";
    let mut blank_raw = valid;
    blank_raw.raw = "";
    let mut impossible_month = valid;
    impossible_month.month = 13;

    for inconsistent in [
        wrong_month,
        wrong_year,
        wrong_raw,
        invalid_raw,
        blank_raw,
        impossible_month,
    ] {
        assert_eq!(
            charge(inconsistent),
            Err(AccountAllocationError::InvalidBillingPeriod),
            "inconsistent period accepted: {inconsistent:?}"
        );
    }
}

type AllocationTest<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn extreme_allocation_charge(
    source_id: &'static str,
    amount: i128,
    category: ChargeCategory,
) -> AllocationTest<AccountCharge<'static, 'static>> {
    Ok(AccountCharge::new(AccountChargeInput {
        source_id,
        account_id: Some("123456789012"),
        period: BillingPeriod::parse("2026-01")?,
        payer_account: "123456789012",
        service: "AmazonEC2",
        region: "us-east-1",
        amount: Money::new(amount, Currency::USD),
        category,
    })?)
}

fn assert_extreme_allocation_totals(
    totals: &AccountCategoryTotals<'_, '_>,
    expected: i128,
    count: usize,
) {
    assert_eq!(totals.accounts().len(), 1);
    assert_eq!(totals.scopes().len(), 1);
    let account = &totals.accounts()[0];
    let scope = &totals.scopes()[0];
    assert_eq!(account.amount().scaled_units(), expected);
    assert_eq!(account.line_count(), count);
    assert_eq!(scope.source_total().scaled_units(), expected);
    assert_eq!(scope.attributed_total().scaled_units(), expected);
    assert_eq!(scope.unallocated_total().scaled_units(), 0);
    assert_eq!(scope.source_line_count(), count);
    assert_eq!(scope.attributed_line_count(), count);
    assert_eq!(scope.unallocated_line_count(), 0);
}

#[test]
fn negative_prefix_underflow_cancels_to_exact_min_in_every_permutation() -> AllocationTest {
    let charges = [
        extreme_allocation_charge("negative-min", i128::MIN, ChargeCategory::Usage)?,
        extreme_allocation_charge("negative-one", -1, ChargeCategory::Credit)?,
        extreme_allocation_charge("positive-one", 1, ChargeCategory::Refund)?,
    ];
    assert_eq!(
        allocate_account_charges(&charges[..2]),
        Err(AccountAllocationError::Overflow),
    );
    for [a, b, c] in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let candidate = [charges[a], charges[b], charges[c]];
        let totals = allocate_account_charges(&candidate)?;
        assert_extreme_allocation_totals(&totals, i128::MIN, 3);
        let categories: Vec<_> = totals
            .categories()
            .iter()
            .map(|v| (v.category(), v.amount().scaled_units()))
            .collect();
        assert_eq!(
            categories,
            vec![
                (ChargeCategory::Usage, i128::MIN),
                (ChargeCategory::Credit, -1),
                (ChargeCategory::Refund, 1),
            ]
        );
    }
    Ok(())
}

#[test]
fn wide_same_category_excursion_cancels_to_zero_across_rotations() -> AllocationTest {
    let charges = [
        extreme_allocation_charge("wide-min-a", i128::MIN, ChargeCategory::Usage)?,
        extreme_allocation_charge("wide-min-b", i128::MIN, ChargeCategory::Usage)?,
        extreme_allocation_charge("wide-min-c", i128::MIN, ChargeCategory::Usage)?,
        extreme_allocation_charge("wide-max-a", i128::MAX, ChargeCategory::Usage)?,
        extreme_allocation_charge("wide-max-b", i128::MAX, ChargeCategory::Usage)?,
        extreme_allocation_charge("wide-max-c", i128::MAX, ChargeCategory::Usage)?,
        extreme_allocation_charge("wide-offset", 3, ChargeCategory::Usage)?,
    ];
    let mut permuted = charges;
    for _ in 0..charges.len() {
        for candidate in [permuted, {
            let mut reversed = permuted;
            reversed.reverse();
            reversed
        }] {
            let totals = allocate_account_charges(&candidate)?;
            assert_extreme_allocation_totals(&totals, 0, charges.len());
            assert_eq!(totals.categories().len(), 1);
            assert_eq!(totals.categories()[0].amount().scaled_units(), 0);
            assert_eq!(totals.categories()[0].line_count(), charges.len());
        }
        permuted.rotate_left(1);
    }
    Ok(())
}

#[test]
fn extreme_signed_allocations_match_bigint_oracle() -> AllocationTest {
    use num_bigint::BigInt;
    let cases: &[&[i128]] = &[
        &[i128::MAX, 1, -2],
        &[i128::MIN, -1, 2],
        &[i128::MAX, i128::MAX, 2],
        &[i128::MIN, i128::MIN],
        &[i128::MAX, i128::MAX, i128::MIN],
        &[i128::MIN, i128::MIN, i128::MAX, i128::MAX, 1],
        &[i128::MIN, i128::MIN, i128::MAX, i128::MAX, 3],
        &[i128::MAX, i128::MAX, i128::MIN, i128::MIN, 1],
        &[0, 1i128 << 64, -(1i128 << 64)],
    ];
    let ids = ["signed-a", "signed-b", "signed-c", "signed-d", "signed-e"];
    let categories = [
        ChargeCategory::Usage,
        ChargeCategory::Credit,
        ChargeCategory::Refund,
        ChargeCategory::Tax,
        ChargeCategory::Fee,
    ];
    for &amounts in cases {
        let oracle = amounts
            .iter()
            .copied()
            .fold(BigInt::from(0), |sum, amount| sum + BigInt::from(amount));
        let expected = i128::try_from(oracle).ok();
        for one_category in [true, false] {
            let mut charges: Vec<_> = amounts
                .iter()
                .copied()
                .zip(ids)
                .zip(categories)
                .map(|((amount, id), category)| {
                    extreme_allocation_charge(
                        id,
                        amount,
                        if one_category {
                            ChargeCategory::Usage
                        } else {
                            category
                        },
                    )
                })
                .collect::<AllocationTest<_>>()?;
            for _ in 0..2 {
                match expected {
                    Some(present_expected) => {
                        let totals = allocate_account_charges(&charges)?;
                        assert_extreme_allocation_totals(&totals, present_expected, amounts.len());
                        if one_category {
                            assert_eq!(totals.categories().len(), 1);
                            assert_eq!(
                                totals.categories()[0].amount().scaled_units(),
                                present_expected
                            );
                        } else {
                            assert_eq!(totals.categories().len(), amounts.len());
                            for (category, amount) in totals.categories().iter().zip(amounts) {
                                assert_eq!(category.amount().scaled_units(), *amount);
                                assert_eq!(category.line_count(), 1);
                            }
                        }
                    }
                    None => assert_eq!(
                        allocate_account_charges(&charges),
                        Err(AccountAllocationError::Overflow)
                    ),
                }
                charges.reverse();
            }
        }
    }
    Ok(())
}

#[test]
fn canonical_category_orders_match_bigint_at_limb_boundaries() -> AllocationTest {
    use num_bigint::BigInt;
    let limb = 1i128 << 64;
    let pool = [
        i128::MIN,
        i128::MIN + 1,
        -limb - 1,
        -limb,
        -1,
        0,
        1,
        limb,
        limb + 1,
        i128::MAX - 1,
        i128::MAX,
    ];
    let mut fast = 0;
    let mut wide = 0;
    let mut rejected = 0;
    for a in pool {
        for b in pool {
            for c in pool {
                let amounts = [a, b, c];
                let exact = BigInt::from(a) + BigInt::from(b) + BigInt::from(c);
                let charges = [
                    extreme_allocation_charge("triple-usage", a, ChargeCategory::Usage)?,
                    extreme_allocation_charge("triple-credit", b, ChargeCategory::Credit)?,
                    extreme_allocation_charge("triple-refund", c, ChargeCategory::Refund)?,
                ];
                match i128::try_from(exact).ok() {
                    Some(expected) => {
                        let totals = allocate_account_charges(&charges)?;
                        assert_extreme_allocation_totals(&totals, expected, 3);
                        assert_eq!(totals.categories().len(), 3);
                        for (category, amount) in totals.categories().iter().zip(amounts) {
                            assert_eq!(category.amount().scaled_units(), amount);
                            assert_eq!(category.line_count(), 1);
                        }
                        if a.checked_add(b).and_then(|p| p.checked_add(c)).is_some() {
                            fast += 1;
                        } else {
                            wide += 1;
                        }
                    }
                    None => {
                        assert_eq!(
                            allocate_account_charges(&charges),
                            Err(AccountAllocationError::Overflow),
                        );
                        rejected += 1;
                    }
                }
            }
        }
    }
    assert_eq!(fast + wide + rejected, 1331);
    assert!(fast > 0 && wide > 0 && rejected > 0);
    Ok(())
}

#[test]
fn representable_source_total_cannot_hide_attributed_partition_overflow() -> AllocationTest {
    let period = BillingPeriod::parse("2026-01")?;
    let charge = |source_id, account_id, amount| {
        AccountCharge::new(AccountChargeInput {
            source_id,
            account_id,
            period,
            payer_account: "123456789012",
            service: "AmazonEC2",
            region: "us-east-1",
            amount: Money::new(amount, Currency::USD),
            category: ChargeCategory::Usage,
        })
    };
    for (extreme, delta) in [(i128::MAX, 1), (i128::MIN, -1)] {
        let a = charge("partition-a", Some("111111111111"), extreme)?;
        let b = charge("partition-b", Some("222222222222"), delta)?;
        let c = charge("partition-c", Some("333333333333"), -delta)?;
        let missing = charge("partition-unallocated", None, -delta)?;
        for rows in [[a, b, missing], [missing, b, a]] {
            assert_eq!(
                allocate_account_charges(&rows),
                Err(AccountAllocationError::Overflow),
            );
        }
        for rows in [[a, b, c, missing], [missing, c, b, a]] {
            let totals = allocate_account_charges(&rows)?;
            assert_eq!(totals.categories().len(), 4);
            assert_eq!(totals.accounts().len(), 4);
            assert_eq!(totals.scopes().len(), 1);
            let scope = &totals.scopes()[0];
            assert_eq!(scope.source_total().scaled_units(), extreme - delta);
            assert_eq!(scope.attributed_total().scaled_units(), extreme);
            assert_eq!(scope.unallocated_total().scaled_units(), -delta);
            assert_eq!(scope.source_line_count(), 4);
            assert_eq!(scope.attributed_line_count(), 3);
            assert_eq!(scope.unallocated_line_count(), 1);
            for (identity, expected) in [
                (Some("111111111111"), extreme),
                (Some("222222222222"), delta),
                (Some("333333333333"), -delta),
                (None, -delta),
            ] {
                let account = totals
                    .accounts()
                    .iter()
                    .find(|entry| entry.account().account_id() == identity)
                    .ok_or("missing independent account bucket")?;
                assert_eq!(account.amount().scaled_units(), expected);
                assert_eq!(account.line_count(), 1);
            }
        }
    }
    Ok(())
}

#[test]
fn independent_scope_dimensions_do_not_combine_unrepresentable_totals() -> AllocationTest {
    let jan = BillingPeriod::parse("2026-01")?;
    let feb = BillingPeriod::parse("2026-02")?;
    let base = (jan, "123456789012", "AmazonEC2", "us-east-1", Currency::USD);
    let variants = [
        (feb, base.1, base.2, base.3, base.4),
        (base.0, "999999999999", base.2, base.3, base.4),
        (base.0, base.1, "AWSLambda", base.3, base.4),
        (base.0, base.1, base.2, "us-west-2", base.4),
        (base.0, base.1, base.2, base.3, Currency::EUR),
    ];
    let charge = |source_id,
                  amount,
                  scope: (
        BillingPeriod<'static>,
        &'static str,
        &'static str,
        &'static str,
        Currency,
    )| {
        AccountCharge::new(AccountChargeInput {
            source_id,
            account_id: Some("111111111111"),
            period: scope.0,
            payer_account: scope.1,
            service: scope.2,
            region: scope.3,
            amount: Money::new(amount, scope.4),
            category: ChargeCategory::Usage,
        })
    };
    for variant in variants {
        for (extreme, step) in [(i128::MAX, 1), (i128::MIN, -1)] {
            let a = charge("scope-a", step, base)?;
            let b = charge("scope-b", 2 * step, variant)?;
            let c = charge("scope-c", extreme - step, base)?;
            for rows in [[a, b, c], [c, b, a]] {
                let totals = allocate_account_charges(&rows)?;
                assert_eq!(totals.categories().len(), 2);
                assert_eq!(totals.accounts().len(), 2);
                assert_eq!(totals.scopes().len(), 2);
                for (key, amount, sources) in [
                    (
                        base,
                        extreme,
                        &[
                            AccountSourceIdentity::External("scope-a"),
                            AccountSourceIdentity::External("scope-c"),
                        ][..],
                    ),
                    (
                        variant,
                        2 * step,
                        &[AccountSourceIdentity::External("scope-b")][..],
                    ),
                ] {
                    let category = totals
                        .categories()
                        .iter()
                        .find(|t| {
                            (
                                t.period(),
                                t.payer_account(),
                                t.service(),
                                t.region(),
                                t.currency(),
                            ) == key
                        })
                        .ok_or("missing category in its own scope")?;
                    assert_eq!(category.account().account_id(), Some("111111111111"));
                    assert_eq!(category.category(), ChargeCategory::Usage);
                    assert_eq!(category.amount().scaled_units(), amount);
                    assert_eq!(category.line_count(), sources.len());
                    assert_eq!(category.source_ids(), sources);
                    let account = totals
                        .accounts()
                        .iter()
                        .find(|t| {
                            (
                                t.period(),
                                t.payer_account(),
                                t.service(),
                                t.region(),
                                t.currency(),
                            ) == key
                        })
                        .ok_or("missing account in its own scope")?;
                    assert_eq!(account.account().account_id(), Some("111111111111"));
                    assert_eq!(account.amount().scaled_units(), amount);
                    assert_eq!(account.line_count(), sources.len());
                    let scope = totals
                        .scopes()
                        .iter()
                        .find(|t| {
                            (
                                t.period(),
                                t.payer_account(),
                                t.service(),
                                t.region(),
                                t.currency(),
                            ) == key
                        })
                        .ok_or("missing independent scope")?;
                    assert_eq!(scope.source_total().scaled_units(), amount);
                    assert_eq!(scope.attributed_total().scaled_units(), amount);
                    assert_eq!(scope.unallocated_total().scaled_units(), 0);
                    assert_eq!(scope.source_line_count(), sources.len());
                    assert_eq!(scope.attributed_line_count(), sources.len());
                    assert_eq!(scope.unallocated_line_count(), 0);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn zero_net_scope_preserves_observed_rows_and_repeated_receipts() -> AllocationTest {
    let period = BillingPeriod::parse("2026-01")?;
    let charge = |account_id, amount, category| {
        AccountCharge::new(AccountChargeInput {
            source_id: "shared-receipt",
            account_id,
            period,
            payer_account: "123456789012",
            service: "AmazonEC2",
            region: "us-east-1",
            amount: Money::new(amount, Currency::USD),
            category,
        })
    };
    let a = Some("111111111111");
    let b = Some("222222222222");
    let usage = ChargeCategory::Usage;
    let refund = ChargeCategory::Refund;
    let rows = [
        charge(a, 7, usage)?,
        charge(a, -7, usage)?,
        charge(a, 5, refund)?,
        charge(b, -5, usage)?,
        charge(None, 3, usage)?,
        charge(None, -3, usage)?,
    ];
    let totals = allocate_account_charges(&rows)?;
    let mut reversed = rows;
    reversed.reverse();
    assert_eq!(allocate_account_charges(&reversed)?, totals);
    assert_eq!(
        totals.observation(),
        AccountAggregationObservation::ObservedLines
    );
    assert_eq!(totals.categories().len(), 4);
    assert_eq!(totals.accounts().len(), 3);
    assert_eq!(totals.scopes().len(), 1);
    for (identity, category, amount, count) in [
        (a, usage, 0, 2),
        (a, refund, 5, 1),
        (b, usage, -5, 1),
        (None, usage, 0, 2),
    ] {
        let total = totals
            .categories()
            .iter()
            .find(|t| t.account().account_id() == identity && t.category() == category)
            .ok_or("missing zero or nonzero category")?;
        assert_eq!(total.amount().scaled_units(), amount);
        assert_eq!(total.line_count(), count);
        assert_eq!(
            total.source_ids(),
            vec![AccountSourceIdentity::External("shared-receipt"); count]
        );
    }
    for (identity, amount, count) in [(a, 5, 3), (b, -5, 1), (None, 0, 2)] {
        let total = totals
            .accounts()
            .iter()
            .find(|t| t.account().account_id() == identity)
            .ok_or("missing account")?;
        assert_eq!(total.amount().scaled_units(), amount);
        assert_eq!(total.line_count(), count);
    }
    let scope = &totals.scopes()[0];
    assert_eq!(scope.source_total().scaled_units(), 0);
    assert_eq!(scope.attributed_total().scaled_units(), 0);
    assert_eq!(scope.unallocated_total().scaled_units(), 0);
    assert_eq!(scope.source_line_count(), 6);
    assert_eq!(scope.attributed_line_count(), 4);
    assert_eq!(scope.unallocated_line_count(), 2);
    Ok(())
}
