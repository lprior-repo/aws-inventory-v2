use inventory_assessment::finance::commitment_utilization::{
    CommitmentUtilizationOutcome, RiIdentity, UnknownUtilizationReason, UtilizationWindow,
    WindowCoverage, assess_commitment_utilization,
};
use inventory_assessment::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};
use inventory_assessment::prices::p01::{Currency, Money};

const RI: &str = "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123";
const START: &str = "2026-01-05T12:00:00Z";
const END: &str = "2026-01-05T13:00:00Z";

type SourceLine = inventory_assessment::finance::cur2_adapter::Cur2Line<'static>;

fn commitment(amount: &'static str, reservation_arn: Option<&'static str>) -> SourceLine {
    commitment_for_interval(amount, reservation_arn, START, END)
}

fn commitment_for_interval(
    amount: &'static str,
    reservation_arn: Option<&'static str>,
    start: &'static str,
    end: &'static str,
) -> SourceLine {
    let row = Cur2ExportRow {
        row_number: 1200,
        line_item_type: Some("RIFee"),
        reservation_arn,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("123456789012"),
        region: Some("us-east-1"),
        service: Some("ec2"),
        usage: Some("RIFee"),
        usage_start: Some(start),
        usage_end: Some(end),
        usage_amount: Some("0"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id: None,
    };
    adapt_cur2_row(&row).expect("valid source CUR2 reservation charge")
}

fn window(identity: &'static str, committed: i128, utilized: i128) -> UtilizationWindow<'static> {
    UtilizationWindow::new(
        identity,
        START,
        END,
        Money::new(committed, Currency::USD),
        Money::new(utilized, Currency::USD),
        WindowCoverage::Complete,
    )
}

#[test]
fn complete_matching_window_publishes_exact_ratio_and_reconciled_amounts() {
    let charge = commitment("10.00", Some(RI));
    let evidence = window(RI, 100_000_000_000, 25_000_000_000);
    let result = assess_commitment_utilization(&charge, &[evidence]);
    let CommitmentUtilizationOutcome::Complete(value) = result else {
        panic!("matching complete window must be complete: {result:?}");
    };
    assert_eq!(value.interval_start(), START);
    assert_eq!(value.interval_end(), END);
    assert_eq!(
        value.commitment_charge(),
        Money::new(100_000_000_000, Currency::USD)
    );
    assert_eq!(value.cur_reconciled_amount(), value.committed());
    assert_eq!(
        value.committed(),
        Money::new(100_000_000_000, Currency::USD)
    );
    assert_eq!(value.utilized(), Money::new(25_000_000_000, Currency::USD));
    assert_eq!(value.unused(), Money::new(75_000_000_000, Currency::USD));
    assert_eq!(value.coverage_qualified_amount(), value.utilized());
    assert_eq!(value.ratio().numerator(), 25_000_000_000);
    assert_eq!(value.ratio().denominator(), 100_000_000_000);
    assert_eq!(
        value.utilized().scaled_units() + value.unused().scaled_units(),
        value.committed().scaled_units(),
    );
}

#[test]
fn zero_utilization_is_valid_and_keeps_the_exact_rational() {
    let charge = commitment("10.00", Some(RI));
    let evidence = window(RI, 100_000_000_000, 0);
    let CommitmentUtilizationOutcome::Complete(value) =
        assess_commitment_utilization(&charge, &[evidence])
    else {
        panic!("zero utilization is valid complete evidence");
    };
    assert_eq!(value.ratio().numerator(), 0);
    assert_eq!(value.ratio().denominator(), 100_000_000_000);
    assert_eq!(value.utilized(), Money::new(0, Currency::USD));
    assert_eq!(value.unused(), value.committed());
    assert_eq!(
        value.coverage_qualified_amount(),
        Money::new(0, Currency::USD)
    );
}

#[test]
fn rejected_evidence_after_success_is_unknown_without_stale_success() {
    let charge = commitment("10.00", Some(RI));
    let complete = window(RI, 100_000_000_000, 25_000_000_000);
    assert!(matches!(
        assess_commitment_utilization(&charge, &[complete]),
        CommitmentUtilizationOutcome::Complete(_)
    ));

    let result = assess_commitment_utilization(&charge, &[]);
    assert_eq!(
        result,
        CommitmentUtilizationOutcome::Unknown(UnknownUtilizationReason::MissingWindow),
    );

    let partial = UtilizationWindow::new(
        RI,
        START,
        END,
        Money::new(40_000_000_000, Currency::USD),
        Money::new(10_000_000_000, Currency::USD),
        WindowCoverage::Partial,
    );
    assert!(matches!(
        assess_commitment_utilization(&charge, &[partial]),
        CommitmentUtilizationOutcome::Partial(_)
    ));
    assert_eq!(
        assess_commitment_utilization(&charge, &[]),
        CommitmentUtilizationOutcome::Unknown(UnknownUtilizationReason::MissingWindow),
    );
}

#[test]
fn malformed_duplicate_mismatched_and_invalid_amount_windows_are_unknown() {
    let charge = commitment("10.00", Some(RI));
    let other_interval = UtilizationWindow::new(
        RI,
        START,
        "2026-01-05T14:00:00Z",
        Money::new(100_000_000_000, Currency::USD),
        Money::new(25_000_000_000, Currency::USD),
        WindowCoverage::Complete,
    );
    let partial_with_invalid_amounts = UtilizationWindow::new(
        RI,
        START,
        END,
        Money::new(100_000_000_000, Currency::USD),
        Money::new(100_000_000_001, Currency::USD),
        WindowCoverage::Partial,
    );
    let bad_interval = UtilizationWindow::new(
        RI,
        "not-an-interval",
        END,
        Money::new(100_000_000_000, Currency::USD),
        Money::new(25_000_000_000, Currency::USD),
        WindowCoverage::Complete,
    );
    let bad_identity = UtilizationWindow::new(
        "not-an-arn",
        START,
        END,
        Money::new(100_000_000_000, Currency::USD),
        Money::new(25_000_000_000, Currency::USD),
        WindowCoverage::Complete,
    );
    for (windows, expected) in [
        (
            vec![other_interval],
            UnknownUtilizationReason::MismatchedInterval,
        ),
        (
            vec![
                window(RI, 100_000_000_000, 25_000_000_000),
                window(RI, 100_000_000_000, 25_000_000_000),
            ],
            UnknownUtilizationReason::DuplicateWindows,
        ),
        (
            vec![bad_interval],
            UnknownUtilizationReason::InvalidWindowInterval,
        ),
        (
            vec![partial_with_invalid_amounts],
            UnknownUtilizationReason::InvalidAmounts,
        ),
        (
            vec![bad_identity],
            UnknownUtilizationReason::InvalidWindowIdentity,
        ),
        (
            vec![window(RI, 100_000_000_000, 100_000_000_001)],
            UnknownUtilizationReason::InvalidAmounts,
        ),
        (
            vec![window(RI, 100_000_000_000, -1)],
            UnknownUtilizationReason::InvalidAmounts,
        ),
        (
            vec![window(RI, 90_000_000_000, 25_000_000_000)],
            UnknownUtilizationReason::ChargeDoesNotReconcile,
        ),
    ] {
        assert_eq!(
            assess_commitment_utilization(&charge, &windows),
            CommitmentUtilizationOutcome::Unknown(expected),
        );
    }
}

#[test]
fn partial_amounts_are_not_reconciled_to_the_charge() {
    let charge = commitment("10.00", Some(RI));
    let partial = UtilizationWindow::new(
        RI,
        START,
        END,
        Money::new(150_000_000_000, Currency::USD),
        Money::new(125_000_000_000, Currency::USD),
        WindowCoverage::Partial,
    );
    let CommitmentUtilizationOutcome::Partial(value) =
        assess_commitment_utilization(&charge, &[partial])
    else {
        panic!("partial observations are preserved without claiming charge reconciliation");
    };
    assert_eq!(
        value.commitment_charge(),
        Money::new(100_000_000_000, Currency::USD)
    );
    assert_eq!(
        value.observed_committed(),
        Money::new(150_000_000_000, Currency::USD)
    );
    assert_eq!(
        value.observed_utilized(),
        Money::new(125_000_000_000, Currency::USD)
    );
    assert_eq!(value.coverage(), WindowCoverage::Partial);
    assert_eq!(value.coverage_qualified_amount(), value.observed_utilized());
}

#[test]
fn partial_matching_window_preserves_observed_amounts_and_coverage() {
    let charge = commitment("10.00", Some(RI));
    let partial = UtilizationWindow::new(
        RI,
        START,
        END,
        Money::new(40_000_000_000, Currency::USD),
        Money::new(10_000_000_000, Currency::USD),
        WindowCoverage::Partial,
    );
    let CommitmentUtilizationOutcome::Partial(value) =
        assess_commitment_utilization(&charge, &[partial])
    else {
        panic!("partial evidence must retain amounts without claiming complete utilization");
    };
    assert_eq!(value.interval_start(), START);
    assert_eq!(value.interval_end(), END);
    assert_eq!(
        value.commitment_charge(),
        Money::new(100_000_000_000, Currency::USD)
    );
    assert_eq!(
        value.observed_committed(),
        Money::new(40_000_000_000, Currency::USD)
    );
    assert_eq!(
        value.observed_utilized(),
        Money::new(10_000_000_000, Currency::USD)
    );
    assert_eq!(value.coverage_qualified_amount(), value.observed_utilized());
    assert_eq!(value.coverage(), WindowCoverage::Partial);
}

#[test]
fn adjacent_windows_for_same_identity_do_not_duplicate_the_exact_match() {
    let charge = commitment("10.00", Some(RI));
    let adjacent = UtilizationWindow::new(
        RI,
        END,
        "2026-01-05T14:00:00Z",
        Money::new(50_000_000_000, Currency::USD),
        Money::new(20_000_000_000, Currency::USD),
        WindowCoverage::Complete,
    );
    let exact = window(RI, 100_000_000_000, 25_000_000_000);
    let CommitmentUtilizationOutcome::Complete(value) =
        assess_commitment_utilization(&charge, &[adjacent, exact])
    else {
        panic!("the unique exact interval must be selected despite an adjacent window");
    };
    assert_eq!(value.interval_start(), START);
    assert_eq!(value.interval_end(), END);
    assert_eq!(
        value.committed(),
        Money::new(100_000_000_000, Currency::USD)
    );
    assert_eq!(value.utilized(), Money::new(25_000_000_000, Currency::USD));
    assert_eq!(value.ratio().numerator(), 25_000_000_000);
    assert_eq!(value.ratio().denominator(), 100_000_000_000);

    let adjacent_after = UtilizationWindow::new(
        RI,
        "2026-01-05T11:00:00Z",
        START,
        Money::new(50_000_000_000, Currency::USD),
        Money::new(20_000_000_000, Currency::USD),
        WindowCoverage::Complete,
    );
    assert!(matches!(
        assess_commitment_utilization(&charge, &[exact, adjacent_after]),
        CommitmentUtilizationOutcome::Complete(_)
    ));
}

#[test]
fn overlapping_windows_for_same_identity_are_ambiguous() {
    let charge = commitment("10.00", Some(RI));
    let overlapping = UtilizationWindow::new(
        RI,
        "2026-01-05T12:30:00Z",
        "2026-01-05T13:30:00Z",
        Money::new(50_000_000_000, Currency::USD),
        Money::new(20_000_000_000, Currency::USD),
        WindowCoverage::Complete,
    );
    assert_eq!(
        assess_commitment_utilization(
            &charge,
            &[window(RI, 100_000_000_000, 25_000_000_000), overlapping]
        ),
        CommitmentUtilizationOutcome::Unknown(UnknownUtilizationReason::DuplicateWindows),
    );

    let containing = UtilizationWindow::new(
        RI,
        "2026-01-05T11:30:00Z",
        "2026-01-05T13:30:00Z",
        Money::new(150_000_000_000, Currency::USD),
        Money::new(100_000_000_000, Currency::USD),
        WindowCoverage::Complete,
    );
    assert_eq!(
        assess_commitment_utilization(
            &charge,
            &[window(RI, 100_000_000_000, 25_000_000_000), containing]
        ),
        CommitmentUtilizationOutcome::Unknown(UnknownUtilizationReason::DuplicateWindows),
    );
}

#[test]
fn identity_must_match_and_savings_plan_does_not_get_an_invented_ri_identity() {
    let charge = commitment("10.00", Some(RI));
    let other = "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-124";
    assert_eq!(
        assess_commitment_utilization(&charge, &[window(other, 100_000_000_000, 25_000_000_000)],),
        CommitmentUtilizationOutcome::Unknown(UnknownUtilizationReason::MissingWindow),
    );

    let no_ri = commitment("10.00", None);
    assert_eq!(
        assess_commitment_utilization(&no_ri, &[window(RI, 100_000_000_000, 25_000_000_000)],),
        CommitmentUtilizationOutcome::Unknown(UnknownUtilizationReason::MissingReservationIdentity),
    );
    assert_eq!(RiIdentity::parse("not-an-arn"), None);
}
