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

use inventory_assessment::finance::commitment_utilization::{
    CommitmentSourceCoverage, CommitmentUtilizationOutcome, RiIdentity, RiService,
    UnknownUtilizationReason, UtilizationWindow, WindowCoverage, assess_commitment_utilization,
};
use inventory_assessment::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};
use inventory_assessment::prices::p01::{Currency, Money};
use proptest::prelude::*;

const RI: &str = "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-123";
const START: &str = "2026-01-05T12:00:00Z";
const END: &str = "2026-01-05T13:00:00Z";

fn summary_charge<'a>(
    row_number: usize,
    amount: &'a str,
) -> inventory_assessment::finance::cur2_adapter::Cur2Line<'a> {
    summary_charge_kind(row_number, "RIFee", amount)
}

fn summary_charge_kind<'a>(
    row_number: usize,
    line_item_type: &'a str,
    amount: &'a str,
) -> inventory_assessment::finance::cur2_adapter::Cur2Line<'a> {
    summary_charge_with_arn(row_number, line_item_type, amount, RI)
}

fn summary_charge_with_arn<'a>(
    row_number: usize,
    line_item_type: &'a str,
    amount: &'a str,
    reservation_arn: &'a str,
) -> inventory_assessment::finance::cur2_adapter::Cur2Line<'a> {
    let row = Cur2ExportRow {
        row_number,
        line_item_type: Some(line_item_type),
        reservation_arn: Some(reservation_arn),
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("123456789012"),
        region: Some("us-east-1"),
        service: Some("ec2"),
        usage: Some(line_item_type),
        usage_start: Some(START),
        usage_end: Some(END),
        usage_amount: Some("0"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id: None,
        bedrock_model: None,
    };
    adapt_cur2_row(&row).expect("valid source CUR2 reservation charge")
}

fn summary_window(committed: i128, utilized: i128) -> UtilizationWindow<'static> {
    UtilizationWindow::new(
        RI,
        START,
        END,
        Money::new(committed, Currency::USD),
        Money::new(utilized, Currency::USD),
        WindowCoverage::Complete,
    )
}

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
        bedrock_model: None,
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
fn partial_utilization_above_charge_is_rejected_at_and_around_boundary() {
    let charge = commitment("10.00", Some(RI));
    for (utilized, expected) in [
        (99_999_999_999, None),
        (100_000_000_000, None),
        (
            100_000_000_001,
            Some(UnknownUtilizationReason::InvalidAmounts),
        ),
    ] {
        let partial = UtilizationWindow::new(
            RI,
            START,
            END,
            Money::new(150_000_000_000, Currency::USD),
            Money::new(utilized, Currency::USD),
            WindowCoverage::Partial,
        );
        match expected {
            Some(reason) => assert_eq!(
                assess_commitment_utilization(&charge, &[partial]),
                CommitmentUtilizationOutcome::Unknown(reason),
            ),
            None => assert!(matches!(
                assess_commitment_utilization(&charge, &[partial]),
                CommitmentUtilizationOutcome::Partial(value)
                    if value.observed_committed() == Money::new(150_000_000_000, Currency::USD)
                        && value.observed_utilized() == Money::new(utilized, Currency::USD)
            )),
        }
    }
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
fn semantically_equal_timestamp_precision_matches_and_duplicate_windows_remain_ambiguous() {
    let charge = commitment("10.00", Some(RI));
    let equivalent = UtilizationWindow::new(
        RI,
        "2026-01-05T12:00:00.000Z",
        "2026-01-05T13:00:00.000Z",
        Money::new(100_000_000_000, Currency::USD),
        Money::new(25_000_000_000, Currency::USD),
        WindowCoverage::Complete,
    );
    assert!(matches!(
        assess_commitment_utilization(&charge, &[equivalent]),
        CommitmentUtilizationOutcome::Complete(_)
    ));
    assert_eq!(
        assess_commitment_utilization(
            &charge,
            &[window(RI, 100_000_000_000, 25_000_000_000), equivalent]
        ),
        CommitmentUtilizationOutcome::Unknown(UnknownUtilizationReason::DuplicateWindows),
    );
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

    let same_resource_mismatches = [
        (
            "arn:aws:ec2:us-east-1:999999999999:reserved-instances/ri-123",
            "us-east-1",
            "999999999999",
            RiService::Ec2,
        ),
        (
            "arn:aws:ec2:us-west-2:123456789012:reserved-instances/ri-123",
            "us-west-2",
            "123456789012",
            RiService::Ec2,
        ),
        (
            "arn:aws:rds:us-east-1:123456789012:ri:ri-123",
            "us-east-1",
            "123456789012",
            RiService::Rds,
        ),
    ];
    for (identity, region, account, service) in same_resource_mismatches {
        assert!(matches!(
            (RiIdentity::parse(RI), RiIdentity::parse(identity)),
            (Some(expected), Some(actual))
                if actual != expected
                    && actual.region().as_str() == region
                    && actual.account().as_str() == account
                    && actual.service() == service
                    && actual.resource_id() == expected.resource_id()
        ));
        assert_eq!(
            assess_commitment_utilization(
                &charge,
                &[window(identity, 100_000_000_000, 25_000_000_000)],
            ),
            CommitmentUtilizationOutcome::Unknown(UnknownUtilizationReason::MissingWindow),
        );
    }

    let no_ri = commitment("10.00", None);
    assert_eq!(
        assess_commitment_utilization(&no_ri, &[window(RI, 100_000_000_000, 25_000_000_000)],),
        CommitmentUtilizationOutcome::Unknown(UnknownUtilizationReason::MissingReservationIdentity),
    );
    assert_eq!(RiIdentity::parse("not-an-arn"), None);
}

#[test]
fn production_summary_consumes_adapted_cur2_charges_and_preserves_unknowns() {
    use inventory_assessment::finance::commitment_utilization::{
        UnknownUtilizationReason, summarize_commitment_utilization,
    };

    let first = summary_charge(1, "100.00");
    let overcovered = summary_charge(2, "100.00");
    let missing = summary_charge(3, "100.00");
    let partial = summary_charge(4, "100.00");
    let recovered = summary_charge(5, "100.00");
    let valid = [summary_window(1_000_000_000_000, 800_000_000_000)];
    let overcoverage = [summary_window(1_000_000_000_000, 1_000_000_000_001)];
    let partial_evidence = [UtilizationWindow::new(
        RI,
        START,
        END,
        Money::new(1_500_000_000_000, Currency::USD),
        Money::new(800_000_000_000, Currency::USD),
        WindowCoverage::Partial,
    )];
    let ignored_non_ri_commitment = summary_charge_kind(10, "SavingsPlanRecurringFee", "500.00");
    let entries = [
        (&first, Some(valid.as_slice())),
        (&overcovered, Some(overcoverage.as_slice())),
        (&missing, Some([].as_slice())),
        (&partial, Some(partial_evidence.as_slice())),
        (&recovered, Some(valid.as_slice())),
        (&ignored_non_ri_commitment, Some(valid.as_slice())),
    ];
    let summary = summarize_commitment_utilization(&entries, CommitmentSourceCoverage::Complete)
        .expect("valid bounded CUR2 summary");

    assert_eq!(summary.commitment_count(), 5);
    assert_eq!(
        summary.total_commitment_charge(),
        Some(Money::new(5_000_000_000_000, Currency::USD))
    );
    assert_eq!(summary.complete_count(), 2);
    assert_eq!(
        summary.complete_committed(),
        Some(Money::new(2_000_000_000_000, Currency::USD))
    );
    assert_eq!(
        summary.complete_utilized(),
        Some(Money::new(1_600_000_000_000, Currency::USD))
    );
    assert_eq!(
        summary.complete_unused(),
        Some(Money::new(400_000_000_000, Currency::USD))
    );
    assert_eq!(summary.complete_ratio(), None);
    assert_eq!(summary.partial_count(), 1);
    assert_eq!(
        summary.partial_observed_committed(),
        Some(Money::new(1_500_000_000_000, Currency::USD))
    );
    assert_eq!(
        summary.partial_observed_utilized(),
        Some(Money::new(800_000_000_000, Currency::USD))
    );

    assert_eq!(summary.unknown_count(), 2);
    assert_eq!(summary.unknown_totals().len(), 2);
    assert_eq!(
        summary
            .unknown_totals()
            .iter()
            .find(|total| total.reason() == UnknownUtilizationReason::InvalidAmounts)
            .map(|total| total.charges()),
        Some(Money::new(1_000_000_000_000, Currency::USD))
    );
    assert_eq!(
        summary
            .unknown_totals()
            .iter()
            .find(|total| total.reason() == UnknownUtilizationReason::MissingWindow)
            .map(|total| total.charges()),
        Some(Money::new(1_000_000_000_000, Currency::USD))
    );
    assert_eq!(
        summary
            .unknown_totals()
            .iter()
            .find(|total| total.reason() == UnknownUtilizationReason::MissingWindow)
            .map(|total| total.count()),
        Some(1)
    );
    assert_eq!(summary.unavailable_count(), 0);
}

#[test]
fn production_summary_rejects_overcovered_amounts() {
    use inventory_assessment::finance::commitment_utilization::{
        UnknownUtilizationReason, summarize_commitment_utilization,
    };

    let charge = summary_charge(9, "100.00");
    let evidence = [summary_window(1_000_000_000_000, 1_000_000_000_001)];
    let entries = [(&charge, Some(evidence.as_slice()))];
    let summary = summarize_commitment_utilization(&entries, CommitmentSourceCoverage::Complete)
        .expect("overcovered CUR2 evidence is an unknown summary outcome");

    assert_eq!(summary.commitment_count(), 1);
    assert_eq!(summary.complete_count(), 0);
    assert_eq!(summary.unknown_count(), 1);
    assert_eq!(summary.unknown_totals().len(), 1);
    assert_eq!(
        summary.unknown_totals().get(0).map(|total| total.reason()),
        Some(UnknownUtilizationReason::InvalidAmounts)
    );
    assert_eq!(
        summary.unknown_totals().get(0).map(|total| total.charges()),
        Some(Money::new(1_000_000_000_000, Currency::USD))
    );
}

#[test]
fn production_summary_reconciles_exact_charge_and_covered_amounts() {
    use inventory_assessment::finance::commitment_utilization::summarize_commitment_utilization;

    let charge = summary_charge(8, "100.00");
    let evidence = [summary_window(1_000_000_000_000, 800_000_000_000)];
    let entries = [(&charge, Some(evidence.as_slice()))];
    let truncated = summarize_commitment_utilization(
        &[(&charge, Some(evidence.as_slice()))],
        CommitmentSourceCoverage::Incomplete,
    )
    .expect("truncated one-charge CUR2 feed can summarize supplied rows");
    assert_eq!(
        truncated.source_coverage(),
        CommitmentSourceCoverage::Incomplete
    );
    assert_eq!(truncated.complete_count(), 1);
    assert_eq!(truncated.complete_ratio(), None);

    let summary = summarize_commitment_utilization(&entries, CommitmentSourceCoverage::Complete)
        .expect("valid complete CUR2 source");

    assert_eq!(
        summary.source_coverage(),
        CommitmentSourceCoverage::Complete
    );
    assert_eq!(summary.commitment_count(), 1);
    assert_eq!(
        summary.total_commitment_charge(),
        Some(Money::new(1_000_000_000_000, Currency::USD))
    );
    assert_eq!(
        summary.complete_committed(),
        Some(Money::new(1_000_000_000_000, Currency::USD))
    );
    assert_eq!(
        summary.complete_utilized(),
        Some(Money::new(800_000_000_000, Currency::USD))
    );
    assert_eq!(
        summary.complete_unused(),
        Some(Money::new(200_000_000_000, Currency::USD))
    );
    let ratio = summary
        .complete_ratio()
        .expect("complete evidence has exact ratio");
    assert_eq!(
        (ratio.numerator(), ratio.denominator()),
        (800_000_000_000, 1_000_000_000_000)
    );
    assert_eq!(ratio.numerator() / 200_000_000_000, 4);
    assert_eq!(ratio.denominator() / 200_000_000_000, 5);
}

#[test]
fn production_summary_distinguishes_unavailable_evidence_and_empty_input() {
    use inventory_assessment::finance::commitment_utilization::summarize_commitment_utilization;

    let charge = summary_charge(6, "100.00");
    let unavailable_entries = [(&charge, None)];
    let unavailable =
        summarize_commitment_utilization(&unavailable_entries, CommitmentSourceCoverage::Complete)
            .expect("unavailable utilization source");
    assert_eq!(unavailable.unknown_count(), 0);
    assert_eq!(unavailable.unavailable_count(), 1);
    assert_eq!(
        unavailable.unavailable_charges(),
        Some(Money::new(1_000_000_000_000, Currency::USD))
    );
    let empty = summarize_commitment_utilization(&[], CommitmentSourceCoverage::Complete)
        .expect("empty finance report");
    assert_eq!(empty.commitment_count(), 0);
    assert_eq!(empty.total_commitment_charge(), None);
    assert_eq!(empty.complete_committed(), None);
    assert_eq!(empty.complete_ratio(), None);
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(1212),
        ..ProptestConfig::default()
    })]

    #[test]
    fn production_summary_preserves_exact_reconciled_amounts(
        committed_cents in 1_i64..=100_000,
        utilized_cents in 0_i64..=100_000,
    ) {
        use inventory_assessment::finance::commitment_utilization::{
            UnknownUtilizationReason, summarize_commitment_utilization,
        };

        let charge_text = format!("{}.{:02}", committed_cents / 100, committed_cents % 100);
        let charge = summary_charge(7, &charge_text);
        let committed_units = i128::from(committed_cents) * 100_000_000;
        let utilized_units = i128::from(utilized_cents) * 100_000_000;
        let evidence = [summary_window(committed_units, utilized_units)];
        let entries = [(&charge, Some(evidence.as_slice()))];
        let summary = summarize_commitment_utilization(&entries, CommitmentSourceCoverage::Complete)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        if utilized_cents > committed_cents {
            prop_assert_eq!(summary.complete_count(), 0);
            prop_assert_eq!(summary.unknown_count(), 1);
            prop_assert_eq!(summary.unknown_totals().first().map(|total| total.reason()), Some(UnknownUtilizationReason::InvalidAmounts));
        } else {
            let unused_units = committed_units - utilized_units;
            prop_assert_eq!(summary.complete_count(), 1);
            prop_assert_eq!(summary.complete_committed(), Some(Money::new(committed_units, Currency::USD)));
            prop_assert_eq!(summary.complete_utilized(), Some(Money::new(utilized_units, Currency::USD)));
            prop_assert_eq!(summary.complete_unused(), Some(Money::new(unused_units, Currency::USD)));
            prop_assert_eq!(summary.complete_ratio().map(|ratio| (ratio.numerator(), ratio.denominator())), Some((utilized_units, committed_units)));
            prop_assert_eq!(utilized_units + unused_units, committed_units);
        }
    }
}

#[test]
fn production_summary_signed_charge_totals_narrow_only_after_cancellation() {
    use inventory_assessment::finance::commitment_utilization::{
        CommitmentUtilizationSummaryError, summarize_commitment_utilization,
    };
    use inventory_assessment::prices::p01::PriceError;

    let a = summary_charge_with_arn(1, "RIFee", "17014118346046923173168730371.5884105727", RI);
    let b = summary_charge_with_arn(
        2,
        "RIFee",
        "0.0000000001",
        "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-124",
    );
    let c = summary_charge_with_arn(
        3,
        "RIFee",
        "-17014118346046923173168730371.5884105727",
        "arn:aws:ec2:us-east-1:123456789012:reserved-instances/ri-125",
    );
    assert_eq!(a.amount().scaled_units(), i128::MAX);
    assert_eq!(b.amount().scaled_units(), 1);
    assert_eq!(c.amount().scaled_units(), -i128::MAX);
    let empty: [UtilizationWindow<'static>; 0] = [];
    let expected = Some(Money::new(1, Currency::USD));
    for windows in [None, Some(empty.as_slice())] {
        for order in [
            [&a, &b, &c],
            [&a, &c, &b],
            [&b, &a, &c],
            [&b, &c, &a],
            [&c, &a, &b],
            [&c, &b, &a],
        ] {
            let entries = order.map(|charge| (charge, windows));
            let summary =
                summarize_commitment_utilization(&entries, CommitmentSourceCoverage::Complete)
                    .expect("representable final signed commitment sum");
            assert_eq!(summary.commitment_count(), 3);
            assert_eq!(summary.total_commitment_charge(), expected);
            assert_eq!(summary.complete_count(), 0);
            assert_eq!(summary.partial_count(), 0);
            assert_eq!(summary.complete_ratio(), None);
            if windows.is_some() {
                assert_eq!(summary.unknown_count(), 3);
                assert_eq!(summary.unknown_totals().len(), 1);
                let reason = &summary.unknown_totals()[0];
                assert_eq!(reason.reason(), UnknownUtilizationReason::MissingWindow);
                assert_eq!(Some(reason.charges()), expected);
                assert_eq!(reason.count(), 3);
                assert_eq!(summary.unavailable_count(), 0);
                assert_eq!(summary.unavailable_charges(), None);
            } else {
                assert_eq!(summary.unknown_count(), 0);
                assert!(summary.unknown_totals().is_empty());
                assert_eq!(summary.unavailable_count(), 3);
                assert_eq!(summary.unavailable_charges(), expected);
            }
        }
        assert!(matches!(
            summarize_commitment_utilization(
                &[(&a, windows), (&b, windows)],
                CommitmentSourceCoverage::Complete
            ),
            Err(CommitmentUtilizationSummaryError::Amount(
                PriceError::Overflow
            ))
        ));
    }
    for mixed in [
        [(&a, None), (&b, None), (&c, Some(empty.as_slice()))],
        [
            (&a, Some(empty.as_slice())),
            (&b, Some(empty.as_slice())),
            (&c, None),
        ],
    ] {
        assert!(matches!(
            summarize_commitment_utilization(&mixed, CommitmentSourceCoverage::Complete),
            Err(CommitmentUtilizationSummaryError::Amount(
                PriceError::Overflow
            ))
        ));
    }
}
