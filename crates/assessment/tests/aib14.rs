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

use inventory_assessment::finance::bill::{
    BillCalculationStatus, BillEvidenceQualification, BillExport,
};
use inventory_assessment::finance::cur_line::BillingPeriod;
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use inventory_assessment::finance::region_allocation::{
    BillRegionSummaryError, MAX_REGION_ALLOCATION_LINES, RegionAggregationObservation,
    RegionAllocationBasis, RegionAllocationError, RegionCharge, RegionEvidence, RegionKind,
    allocate_region_charges, summarize_bill_regions,
};
use inventory_assessment::prices::p01::{Currency, Money};

fn row<'a>(
    row_number: usize,
    region: Option<&'a str>,
    amount: &'a str,
    line_item_type: &'a str,
    currency: &'a str,
    period_start: &'a str,
) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number,
        line_item_type: Some(line_item_type),
        reservation_arn: None,
        bill_billing_period_start_date: Some(period_start),
        payer_account: Some("123456789012"),
        usage_account: Some("210987654321"),
        region,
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

fn bucket<'t, 'data, 'region>(
    totals: &'t inventory_assessment::finance::region_allocation::RegionTotals<'data>,
    region: RegionKind<'region>,
    currency: Currency,
) -> &'t inventory_assessment::finance::region_allocation::RegionBucket<'data> {
    totals
        .buckets()
        .iter()
        .find(|bucket| bucket.identity().kind() == region && bucket.currency() == currency)
        .expect("expected region bucket is published")
}

#[test]
fn reconciled_bill_allocates_regional_and_global_lines_without_losing_credits() {
    let rows = [
        row(
            1,
            Some("us-east-1"),
            "0.0000000010",
            "Usage",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
        row(
            2,
            Some("eu-west-1"),
            "-0.0000000002",
            "Credit",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
        row(
            3,
            Some("global"),
            "0.0000000004",
            "Usage",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
        row(
            4,
            Some("us-east-1"),
            "0.0000000005",
            "Usage",
            "EUR",
            "2026-01-01T00:00:00Z",
        ),
        row(
            5,
            None,
            "0.0000000003",
            "Usage",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
        row(
            6,
            Some("invalid-region"),
            "-0.0000000001",
            "Credit",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
    ];
    let summary = summarize_bill_regions(&[BillExport::new("regions", &rows)])
        .expect("billing summary publishes reconciled and regional views together");
    assert!(inventory_core::inventory::RegionId::is_valid("us-east-1"));
    let totals = summary.regions();
    let reconciliation = summary.reconciliation();

    assert_eq!(
        totals.observation(),
        RegionAggregationObservation::ObservedLines
    );
    assert_eq!(
        reconciliation.evidence_qualification(),
        BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource
    );
    assert_eq!(
        reconciliation.status(),
        BillCalculationStatus::ProvisionalUnverified
    );
    assert_eq!(
        totals.basis(),
        RegionAllocationBasis::ReconciledBill {
            evidence_qualification:
                BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource,
            status: BillCalculationStatus::ProvisionalUnverified,
        }
    );
    assert_eq!(reconciliation.contributions().len(), 6);
    assert_eq!(
        bucket(&totals, RegionKind::Regional("us-east-1"), Currency::USD)
            .charges()
            .scaled_units(),
        10
    );
    assert_eq!(
        bucket(&totals, RegionKind::Regional("us-east-1"), Currency::USD)
            .credits()
            .scaled_units(),
        0
    );
    assert_eq!(
        bucket(&totals, RegionKind::Regional("eu-west-1"), Currency::USD)
            .credits()
            .scaled_units(),
        -2
    );
    assert_eq!(
        bucket(&totals, RegionKind::Global, Currency::USD)
            .net()
            .scaled_units(),
        4
    );
    assert_eq!(
        bucket(&totals, RegionKind::UnknownRegion, Currency::USD)
            .net()
            .scaled_units(),
        3
    );
    assert_eq!(
        bucket(&totals, RegionKind::Regional("us-east-1"), Currency::EUR)
            .net()
            .scaled_units(),
        5
    );
    assert_eq!(
        bucket(&totals, RegionKind::Unallocated, Currency::USD)
            .credits()
            .scaled_units(),
        -1
    );
    assert_eq!(
        bucket(&totals, RegionKind::Unallocated, Currency::USD)
            .net()
            .scaled_units(),
        -1
    );
    assert_eq!(totals.scopes().len(), 2);
    let usd = totals
        .scopes()
        .iter()
        .find(|scope| scope.currency() == Currency::USD)
        .expect("USD period has source reconciliation");
    assert_eq!(usd.source_charges().scaled_units(), 17);
    assert_eq!(usd.source_credits().scaled_units(), -3);
    assert_eq!(usd.source_total().scaled_units(), 14);
    assert_eq!(usd.regional_total().scaled_units(), 8);
    assert_eq!(usd.global_total().scaled_units(), 4);
    assert_eq!(usd.unknown_region_total().scaled_units(), 3);
    assert_eq!(usd.unallocated_total().scaled_units(), -1);
    assert_eq!(usd.partition_total().scaled_units(), 14);
    assert_eq!(
        usd.source_total().scaled_units(),
        usd.regional_total().scaled_units()
            + usd.global_total().scaled_units()
            + usd.unknown_region_total().scaled_units()
            + usd.unallocated_total().scaled_units()
    );
    assert_eq!(usd.source_line_count(), 5);
    let eur = totals
        .scopes()
        .iter()
        .find(|scope| scope.currency() == Currency::EUR)
        .expect("EUR remains in a separate scope for the same period");
    assert_eq!(eur.source_total().scaled_units(), 5);
    assert_eq!(eur.regional_total().scaled_units(), 5);
    assert_eq!(eur.global_total().scaled_units(), 0);
    assert_eq!(eur.unknown_region_total().scaled_units(), 0);
    assert_eq!(eur.unallocated_total().scaled_units(), 0);
    assert_eq!(eur.partition_total().scaled_units(), 5);
    assert_eq!(eur.source_line_count(), 1);
    assert_eq!(
        bucket(&totals, RegionKind::UnknownRegion, Currency::USD)
            .credits()
            .scaled_units(),
        0
    );
    assert_eq!(
        reconciliation.status(),
        BillCalculationStatus::ProvisionalUnverified
    );
}

#[test]
fn offsetting_bill_charge_and_credit_remain_visible_at_zero_net() {
    let rows = [
        row(
            1,
            Some("us-east-1"),
            "0.0000000010",
            "Usage",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
        row(
            2,
            Some("us-east-1"),
            "-0.0000000010",
            "Credit",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
    ];
    let summary = summarize_bill_regions(&[BillExport::new("offsetting", &rows)])
        .expect("offsetting source lines reconcile through the bill boundary");
    let totals = summary.regions();

    assert_eq!(totals.buckets().len(), 1);
    let region = bucket(totals, RegionKind::Regional("us-east-1"), Currency::USD);
    assert_eq!(region.charges().scaled_units(), 10);
    assert_eq!(region.credits().scaled_units(), -10);
    assert_eq!(region.net().scaled_units(), 0);
    assert_eq!(region.line_count(), 2);

    let scope = totals.scopes().first().expect("source scope is retained");
    assert_eq!(scope.source_charges().scaled_units(), 10);
    assert_eq!(scope.source_credits().scaled_units(), -10);
    assert_eq!(scope.source_total().scaled_units(), 0);
    assert_eq!(scope.source_line_count(), 2);
    assert_eq!(scope.regional_total().scaled_units(), 0);
    assert_eq!(scope.partition_total().scaled_units(), 0);
}

#[test]
fn reservation_row_without_region_reaches_the_unknown_bill_bucket() {
    const ARN: &str = "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123";
    let row = Cur2ExportRow {
        reservation_arn: Some(ARN),
        line_item_type: Some("RIFee"),
        ..row(
            7,
            None,
            "0.0000000003",
            "Usage",
            "USD",
            "2026-01-01T00:00:00Z",
        )
    };
    let normalized = inventory_assessment::finance::cur2_adapter::adapt_cur2_row(&row)
        .expect("reservation validates its own region when CUR omits one");
    assert_eq!(normalized.normalized().region(), "");
    assert_eq!(normalized.reservation_arn(), Some(ARN));

    let summary = summarize_bill_regions(&[BillExport::new("reservation-without-region", &[row])])
        .expect("bill summary allocates a missing-region reservation");
    let totals = summary.regions();
    let bucket = bucket(totals, RegionKind::UnknownRegion, Currency::USD);
    assert_eq!(bucket.net().scaled_units(), 3);
    let scope = totals.scopes().first().expect("bill scope is retained");
    assert_eq!(scope.source_total().scaled_units(), 3);
    assert_eq!(scope.partition_total().scaled_units(), 3);
    assert_eq!(scope.unknown_region_total().scaled_units(), 3);
    assert_eq!(scope.unallocated_total().scaled_units(), 0);
}

#[test]
fn missing_and_global_identities_are_distinct_in_caller_supplied_totals() {
    let period = BillingPeriod::parse("2026-01").expect("valid billing month");
    let charges = [
        RegionCharge::new(RegionEvidence::Global, period, Money::new(4, Currency::USD))
            .expect("global is explicit region scope"),
        RegionCharge::new(
            RegionEvidence::UnknownRegion,
            period,
            Money::new(3, Currency::USD),
        )
        .expect("missing region is retained as unknown"),
        RegionCharge::new(
            RegionEvidence::Regional("us-east-1"),
            period,
            Money::new(-2, Currency::USD),
        )
        .expect("regional identity is retained"),
    ];
    let totals = allocate_region_charges(&charges).expect("all source charges are retained");
    let scope = totals
        .scopes()
        .first()
        .expect("one billing scope is visible");

    assert_eq!(totals.basis(), RegionAllocationBasis::CallerSuppliedCharges);
    assert_eq!(
        bucket(&totals, RegionKind::Global, Currency::USD)
            .net()
            .scaled_units(),
        4
    );
    assert_eq!(
        bucket(&totals, RegionKind::UnknownRegion, Currency::USD)
            .net()
            .scaled_units(),
        3
    );
    assert_eq!(
        bucket(&totals, RegionKind::Regional("us-east-1"), Currency::USD)
            .net()
            .scaled_units(),
        -2
    );
    assert_eq!(scope.source_total().scaled_units(), 5);
    assert_eq!(scope.regional_total().scaled_units(), -2);
    assert_eq!(scope.global_total().scaled_units(), 4);
    assert_eq!(scope.unknown_region_total().scaled_units(), 3);
    assert_eq!(scope.partition_total().scaled_units(), 5);
    assert_eq!(
        scope.source_total().scaled_units(),
        scope.partition_total().scaled_units()
    );
    assert_eq!(scope.source_line_count(), charges.len());
}

#[test]
fn malformed_ledger_region_stays_visible_as_unallocated_and_conserved() {
    let rows = [
        row(
            1,
            Some("invalid-region"),
            "0.0000000004",
            "Usage",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
        row(
            2,
            Some("us-east-1"),
            "-0.0000000001",
            "Credit",
            "USD",
            "2026-01-01T00:00:00Z",
        ),
    ];
    let summary = summarize_bill_regions(&[BillExport::new("invalid-region", &rows)])
        .expect("malformed region input remains represented in the bill summary");
    let totals = summary.regions();
    assert!(!inventory_core::inventory::RegionId::is_valid(
        "invalid-region"
    ));
    let invalid = bucket(totals, RegionKind::Unallocated, Currency::USD);
    let scope = totals
        .scopes()
        .first()
        .expect("source scope remains observable");
    assert_eq!(invalid.net().scaled_units(), 4);
    assert_eq!(scope.source_total().scaled_units(), 3);
    assert_eq!(scope.regional_total().scaled_units(), -1);
    assert_eq!(scope.unallocated_total().scaled_units(), 4);
    assert_eq!(scope.partition_total().scaled_units(), 3);
    assert_eq!(
        scope.regional_total().scaled_units()
            + scope.global_total().scaled_units()
            + scope.unknown_region_total().scaled_units()
            + scope.unallocated_total().scaled_units(),
        3
    );
}

#[test]
fn gross_region_overflow_rejects_even_when_net_would_fit() -> Result<(), Box<dyn std::error::Error>>
{
    let period = BillingPeriod::parse("2026-01")?;
    for region in ["us-east-1", "eu-west-1"] {
        for (endpoint, offset) in [(i128::MAX, 1_i128), (i128::MIN, -1_i128)] {
            let maximum = RegionCharge::new(
                RegionEvidence::Regional("us-east-1"),
                period,
                Money::new(endpoint, Currency::USD),
            )?;
            let extra = RegionCharge::new(
                RegionEvidence::Regional(region),
                period,
                Money::new(offset, Currency::USD),
            )?;
            let cancel = RegionCharge::new(
                RegionEvidence::Regional(region),
                period,
                Money::new(-offset, Currency::USD),
            )?;
            assert_eq!(
                allocate_region_charges(&[maximum, extra, cancel]),
                Err(RegionAllocationError::Overflow)
            );
            let valid = allocate_region_charges(&[maximum, cancel])?;
            assert_eq!(
                valid
                    .scopes()
                    .first()
                    .map(|scope| scope.source_total().scaled_units()),
                endpoint.checked_sub(offset)
            );
        }
    }
    Ok(())
}

#[test]
fn region_overflow_and_invalid_identity_reject_without_poisoning_recovery() {
    let period = BillingPeriod::parse("2026-01").expect("valid billing month");
    let maximum = RegionCharge::new(
        RegionEvidence::Regional("us-east-1"),
        period,
        Money::new(i128::MAX, Currency::USD),
    )
    .expect("endpoint amount is representable");
    let one = RegionCharge::new(
        RegionEvidence::Regional("us-east-1"),
        period,
        Money::new(1, Currency::USD),
    )
    .expect("one-unit amount is representable");
    let prior_valid = allocate_region_charges(&[one]).expect("valid output precedes rejection");
    assert_eq!(
        prior_valid
            .scopes()
            .first()
            .expect("prior scope exists")
            .source_total()
            .scaled_units(),
        1
    );
    assert_eq!(
        allocate_region_charges(&[maximum, one]),
        Err(RegionAllocationError::Overflow),
    );
    assert_eq!(
        RegionCharge::new(
            RegionEvidence::Regional("not a region"),
            period,
            Money::new(1, Currency::USD)
        ),
        Err(RegionAllocationError::InvalidRegion),
    );
    assert_eq!(
        RegionCharge::new(
            RegionEvidence::Regional(""),
            period,
            Money::new(1, Currency::USD)
        ),
        Err(RegionAllocationError::InvalidRegion),
    );
    assert_eq!(
        prior_valid
            .scopes()
            .first()
            .expect("prior output survives rejection")
            .source_total()
            .scaled_units(),
        1
    );
    assert_eq!(
        allocate_region_charges(&vec![one; MAX_REGION_ALLOCATION_LINES + 1]),
        Err(RegionAllocationError::TooManyLines),
    );

    let recovered = allocate_region_charges(&[one]).expect("fresh call succeeds after rejection");
    let recovered_scope = recovered.scopes().first().expect("recovery scope exists");
    assert_eq!(recovered_scope.source_total().scaled_units(), 1);
    assert_eq!(recovered_scope.regional_total().scaled_units(), 1);
}

#[test]
fn rejected_bill_summary_does_not_replace_later_valid_summary() {
    let valid = [row(
        2,
        Some("us-east-1"),
        "0.0000000007",
        "Usage",
        "USD",
        "2026-01-01T00:00:00Z",
    )];
    let prior_valid = summarize_bill_regions(&[BillExport::new("prior-valid", &valid)])
        .expect("valid bill output precedes rejection");
    let malformed = Cur2ExportRow {
        amount: None,
        ..row(
            1,
            Some("us-east-1"),
            "0.0000000002",
            "Usage",
            "USD",
            "2026-01-01T00:00:00Z",
        )
    };
    assert!(matches!(
        summarize_bill_regions(&[BillExport::new("invalid", &[malformed])]),
        Err(BillRegionSummaryError::Ledger(_)),
    ));
    assert_eq!(
        prior_valid
            .regions()
            .scopes()
            .first()
            .expect("prior scope remains available")
            .source_total()
            .scaled_units(),
        7
    );

    let recovered = summarize_bill_regions(&[BillExport::new("valid", &valid)])
        .expect("a fresh valid summary publishes after rejected input");
    assert_eq!(
        recovered
            .regions()
            .scopes()
            .first()
            .expect("recovered bill scope exists")
            .source_total()
            .scaled_units(),
        7
    );
    assert_eq!(
        bucket(
            recovered.regions(),
            RegionKind::Regional("us-east-1"),
            Currency::USD
        )
        .net()
        .scaled_units(),
        7
    );
}

#[test]
fn observed_zero_region_charge_remains_an_observed_bucket() {
    let period = BillingPeriod::parse("2026-01").expect("valid billing month");
    let zero = RegionCharge::new(
        RegionEvidence::Regional("us-east-1"),
        period,
        Money::new(0, Currency::USD),
    )
    .expect("zero amount has a valid region");
    let totals = allocate_region_charges(&[zero]).expect("observed zero is retained");
    let bucket = bucket(&totals, RegionKind::Regional("us-east-1"), Currency::USD);
    assert_eq!(
        totals.observation(),
        RegionAggregationObservation::ObservedLines
    );
    assert_eq!(bucket.net().scaled_units(), 0);
    assert_eq!(bucket.line_count(), 1);
    assert_eq!(
        totals
            .scopes()
            .first()
            .expect("observed scope exists")
            .source_line_count(),
        1
    );
}

#[test]
fn observed_empty_is_not_reported_as_zero_spend() {
    let totals = allocate_region_charges(&[]).expect("empty input has a distinct observation");

    assert_eq!(
        totals.observation(),
        RegionAggregationObservation::ObservedEmpty
    );
    assert!(totals.buckets().is_empty());
    assert!(totals.scopes().is_empty());
}
