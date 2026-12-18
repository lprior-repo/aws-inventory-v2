use inventory_assessment::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};
use inventory_assessment::finance::shared_cost::{
    CostDisposition, OwnershipEvidence, OwnershipEvidenceState, ResourceScope, SharedCostError,
    assess_shared_cost,
};
use inventory_assessment::prices::p01::{Currency, Money};

fn row<'a>(resource_id: Option<&'a str>, amount: &'a str) -> Cur2ExportRow<'a> {
    row_for_period(
        "2026-01-01T00:00:00Z",
        "2026-01-05T12:00:00Z",
        "2026-01-05T13:00:00Z",
        resource_id,
        amount,
    )
}

fn row_for_period<'a>(
    billing_period_start: &'a str,
    usage_start: &'a str,
    usage_end: &'a str,
    resource_id: Option<&'a str>,
    amount: &'a str,
) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number: 1,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some(billing_period_start),
        payer_account: Some("123456789012"),
        usage_account: Some("210987654321"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("BoxUsage:m6i.large"),
        usage_start: Some(usage_start),
        usage_end: Some(usage_end),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id,
    }
}

fn scope<'a>(resource_id: &'a str, billing_period: &'a str) -> ResourceScope<'a> {
    ResourceScope::new(
        "123456789012",
        "210987654321",
        "us-east-1",
        "AmazonEC2",
        resource_id,
        billing_period,
    )
}

fn period_scope<'a>(
    line: &inventory_assessment::finance::cur2_adapter::Cur2Line<'a>,
    resource_id: &'a str,
) -> ResourceScope<'a> {
    ResourceScope::new(
        "123456789012",
        "210987654321",
        "us-east-1",
        "AmazonEC2",
        resource_id,
        line.normalized().period(),
    )
}

fn adapt<'a>(row: &Cur2ExportRow<'a>) -> inventory_assessment::finance::cur2_adapter::Cur2Line<'a> {
    adapt_cur2_row(row).expect("valid CUR2 resource row")
}

#[test]
fn scoped_shared_marker_is_reported_as_shared_at_the_public_consumer_boundary() {
    let source = row(Some("i-0123abcd"), "12.34");
    let line = adapt(&source);
    let result = assess_shared_cost(
        &line,
        OwnershipEvidence::shared(period_scope(&line, "i-0123abcd")),
    )
        .expect("matching shared ownership evidence is accepted");

    assert_eq!(result.evidence_state(), OwnershipEvidenceState::Shared);
    assert_eq!(result.disposition(), CostDisposition::Shared);
    assert_eq!(result.shared_amount(), Money::new(123_400_000_000, Currency::USD));
    assert_eq!(result.allocated_amount(), Money::new(0, Currency::USD));
    assert_eq!(result.unallocated_amount(), Money::new(0, Currency::USD));
}

#[test]
fn exclusive_owner_after_shared_case_is_allocated_without_stale_shared_amount() {
    let source = row(Some("i-0123abcd"), "12.34");
    let line = adapt(&source);
    let scope = period_scope(&line, "i-0123abcd");
    let shared = assess_shared_cost(&line, OwnershipEvidence::shared(scope))
        .expect("matching shared ownership evidence is accepted");
    assert_eq!(shared.disposition(), CostDisposition::Shared);

    let exclusive = assess_shared_cost(
        &line,
        OwnershipEvidence::exclusive(scope, "team-finance").expect("owner evidence is valid"),
    )
    .expect("matching exclusive ownership evidence is accepted");
    assert_eq!(exclusive.evidence_state(), OwnershipEvidenceState::Exclusive);
    assert_eq!(exclusive.disposition(), CostDisposition::Allocated);
    assert_eq!(exclusive.shared_amount(), Money::new(0, Currency::USD));
    assert_eq!(exclusive.allocated_amount(), Money::new(123_400_000_000, Currency::USD));
    assert_eq!(exclusive.unallocated_amount(), Money::new(0, Currency::USD));
}

#[test]
fn absent_and_partial_ownership_evidence_stay_unallocated_not_shared() {
    let source = row(Some("i-0123abcd"), "12.34");
    let line = adapt(&source);
    let partial = assess_shared_cost(
        &line,
        OwnershipEvidence::partial(period_scope(&line, "i-0123abcd")),
    )
    .expect("partial evidence is an explicit uncertainty state");
    assert_eq!(partial.evidence_state(), OwnershipEvidenceState::Partial);
    assert_eq!(partial.disposition(), CostDisposition::Unallocated);
    assert_eq!(partial.shared_amount(), Money::new(0, Currency::USD));
    assert_eq!(partial.allocated_amount(), Money::new(0, Currency::USD));
    assert_eq!(partial.unallocated_amount(), Money::new(123_400_000_000, Currency::USD));

    let unavailable = assess_shared_cost(&line, OwnershipEvidence::unavailable())
        .expect("absence is a valid evidence state");
    assert_eq!(unavailable.evidence_state(), OwnershipEvidenceState::Unavailable);
    assert_eq!(unavailable.disposition(), CostDisposition::Unallocated);
    assert_eq!(unavailable.shared_amount(), Money::new(0, Currency::USD));
    assert_eq!(unavailable.allocated_amount(), Money::new(0, Currency::USD));
    assert_eq!(unavailable.unallocated_amount(), Money::new(123_400_000_000, Currency::USD));
}

#[test]
fn scope_mismatch_and_invalid_exclusive_owner_fail_closed() {
    let source = row(Some("i-0123abcd"), "12.34");
    let line = adapt(&source);

    assert_eq!(
        assess_shared_cost(
            &line,
            OwnershipEvidence::shared(period_scope(&line, "i-different")),
        ),
        Err(SharedCostError::ScopeMismatch),
    );
    assert_eq!(
        OwnershipEvidence::exclusive(period_scope(&line, "i-0123abcd"), "\n"),
        Err(SharedCostError::InvalidExclusiveOwner),
    );
}

#[test]
fn shared_ownership_evidence_from_another_billing_period_stays_unallocated() {
    let source = row_for_period(
        "2026-02-01T00:00:00Z",
        "2026-02-05T12:00:00Z",
        "2026-02-05T13:00:00Z",
        Some("i-0123abcd"),
        "12.34",
    );
    let line = adapt(&source);
    let february_evidence = OwnershipEvidence::shared(scope("i-0123abcd", "2026-02"));
    let accepted = assess_shared_cost(&line, february_evidence)
        .expect("matching shared ownership evidence is accepted");
    assert_eq!(accepted.disposition(), CostDisposition::Shared);
    assert_eq!(accepted.shared_amount(), Money::new(123_400_000_000, Currency::USD));

    let january_evidence = OwnershipEvidence::shared(scope("i-0123abcd", "2026-01"));
    let result = assess_shared_cost(&line, january_evidence)
        .expect("period mismatch is uncertainty, not matching ownership evidence");
    assert_eq!(result.evidence_state(), OwnershipEvidenceState::Unavailable);
    assert_eq!(result.disposition(), CostDisposition::Unallocated);
    assert_eq!(result.shared_amount(), Money::new(0, Currency::USD));
    assert_eq!(result.allocated_amount(), Money::new(0, Currency::USD));
    assert_eq!(result.unallocated_amount(), Money::new(123_400_000_000, Currency::USD));
}

#[test]
fn missing_billing_period_evidence_stays_unallocated() {
    let source = row(Some("i-0123abcd"), "12.34");
    let line = adapt(&source);
    let missing_period = OwnershipEvidence::shared(scope("i-0123abcd", ""));

    let result = assess_shared_cost(&line, missing_period)
        .expect("missing period evidence remains unallocated");
    assert_eq!(result.evidence_state(), OwnershipEvidenceState::Unavailable);
    assert_eq!(result.disposition(), CostDisposition::Unallocated);
    assert_eq!(result.shared_amount(), Money::new(0, Currency::USD));
    assert_eq!(result.allocated_amount(), Money::new(0, Currency::USD));
    assert_eq!(result.unallocated_amount(), Money::new(123_400_000_000, Currency::USD));
}

#[test]
fn every_resource_identity_dimension_must_match_the_billing_period_scope() {
    let source = row(Some("i-0123abcd"), "12.34");
    let line = adapt(&source);
    let mismatches = [
        ResourceScope::new("000000000000", "210987654321", "us-east-1", "AmazonEC2", "i-0123abcd", "2026-01"),
        ResourceScope::new("123456789012", "000000000000", "us-east-1", "AmazonEC2", "i-0123abcd", "2026-01"),
        ResourceScope::new("123456789012", "210987654321", "us-west-2", "AmazonEC2", "i-0123abcd", "2026-01"),
        ResourceScope::new("123456789012", "210987654321", "us-east-1", "AmazonS3", "i-0123abcd", "2026-01"),
    ];

    for scope in mismatches {
        assert_eq!(
            assess_shared_cost(&line, OwnershipEvidence::shared(scope)),
            Err(SharedCostError::ScopeMismatch),
        );
    }
}

#[test]
fn resource_without_identity_cannot_be_classified_from_scoped_shared_marker() {
    let source = row(None, "12.34");
    let line = adapt(&source);
    let result = assess_shared_cost(
        &line,
        OwnershipEvidence::shared(period_scope(&line, "i-0123abcd")),
    );

    assert_eq!(result, Err(SharedCostError::ScopeMismatch));
}
