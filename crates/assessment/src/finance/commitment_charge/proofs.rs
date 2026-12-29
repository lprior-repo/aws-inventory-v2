use super::{CommitmentComponent, assess_commitment_charge};
use crate::finance::cur2_adapter::{Cur2ExportRow, Cur2Line, adapt_cur2_row};
use crate::prices::p01::DecimalScaled;

fn fee_row() -> Cur2ExportRow<'static> {
    Cur2ExportRow {
        row_number: 301,
        line_item_type: Some("SavingsPlanRecurringFee"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("123456789012"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("SavingsPlanRecurringFee"),
        usage_start: Some("2026-01-05T12:00:00Z"),
        usage_end: Some("2026-01-05T13:00:00Z"),
        usage_amount: Some("0"),
        amount: Some("1.25"),
        currency: Some("USD"),
        resource_id: None,
        bedrock_model: None,
    }
}

fn adapted(row: &Cur2ExportRow<'static>) -> Cur2Line<'static> {
    match adapt_cur2_row(row) {
        Ok(line) => line,
        Err(_) => panic!("valid CUR row must adapt"),
    }
}

fn covered_usage_row() -> Cur2ExportRow<'static> {
    Cur2ExportRow {
        row_number: 303,
        line_item_type: Some("SavingsPlanCoveredUsage"),
        usage: Some("BoxUsage:m7i.large"),
        amount: Some("0.00"),
        ..fee_row()
    }
}

fn unused_commitment_row() -> Cur2ExportRow<'static> {
    Cur2ExportRow {
        row_number: 304,
        line_item_type: Some("SavingsPlanRecurringFee"),
        usage: Some("SavingsPlanRecurringFee"),
        amount: Some("0.25"),
        ..fee_row()
    }
}

#[kani::proof]
#[kani::unwind(80)]
fn fee_covered_usage_and_unused_commitment_are_distinct_components() {
    let fee_row = fee_row();
    let fee = adapted(&fee_row);
    let covered_row = covered_usage_row();
    let covered = adapted(&covered_row);
    let unused_row = unused_commitment_row();
    let unused = adapted(&unused_row);
    let fee_assessment =
        assess_commitment_charge(&fee, "No Upfront", None).expect("recognized commitment fee");
    let covered_assessment =
        assess_commitment_charge(&covered, "", None).expect("recognized covered usage");
    let unused_assessment = assess_commitment_charge(&unused, "All Upfront", None)
        .expect("recognized unused commitment");
    assert_eq!(
        fee_assessment.component(),
        CommitmentComponent::CommitmentFee
    );
    assert_eq!(
        covered_assessment.component(),
        CommitmentComponent::CoveredUsage
    );
    assert_eq!(
        unused_assessment.component(),
        CommitmentComponent::UnusedCommitment
    );
    assert_ne!(fee_assessment.component(), covered_assessment.component());
    assert_ne!(fee_assessment.component(), unused_assessment.component());
    assert_ne!(
        covered_assessment.component(),
        unused_assessment.component()
    );
    kani::cover!(
        fee_assessment.component() == CommitmentComponent::CommitmentFee,
        "commitment fee recognized"
    );
    kani::cover!(
        covered_assessment.component() == CommitmentComponent::CoveredUsage,
        "covered usage recognized"
    );
    kani::cover!(
        unused_assessment.component() == CommitmentComponent::UnusedCommitment,
        "unused commitment recognized"
    );
}

#[kani::proof]
#[kani::unwind(80)]
fn zero_utilization_retains_charge_and_reports_unknown() {
    let row = fee_row();
    let line = adapted(&row);
    let result = assess_commitment_charge(&line, "No Upfront", Some(DecimalScaled::from_scaled(0)))
        .expect("recognized commitment fee");
    assert_eq!(result.component(), CommitmentComponent::CommitmentFee);
    assert_eq!(result.amount(), line.amount());
    assert_eq!(result.amount().scaled_units(), 12_500_000_000);
    assert_eq!(result.utilization().value(), None);
    kani::cover!(
        result.amount().scaled_units() == 12_500_000_000,
        "zero metadata retains fee"
    );
}

#[kani::proof]
#[kani::unwind(80)]
fn adjacent_and_out_of_range_utilization_values_are_unknown() {
    let value: i128 = kani::any();
    let row = fee_row();
    let line = adapted(&row);
    let result =
        assess_commitment_charge(&line, "No Upfront", Some(DecimalScaled::from_scaled(value)))
            .expect("recognized commitment fee");
    if value <= 0 || value > 10_000_000_000 {
        assert_eq!(result.utilization().value(), None);
    } else {
        assert_eq!(
            result.utilization().value(),
            Some(DecimalScaled::from_scaled(value))
        );
    }
    assert_eq!(result.amount(), line.amount());
    kani::cover!(value == -1, "negative adjacent utilization");
    kani::cover!(value == 0, "zero utilization");
    kani::cover!(value == 1, "positive adjacent utilization");
    kani::cover!(value == 10_000_000_000, "upper valid utilization bound");
    kani::cover!(
        value == 10_000_000_001,
        "upper adjacent invalid utilization"
    );
}

#[kani::proof]
#[kani::unwind(80)]
fn valid_result_followed_by_unrecognized_commitment_has_no_stale_publication() {
    let accepted_row = fee_row();
    let accepted = adapted(&accepted_row);
    let accepted_result =
        assess_commitment_charge(&accepted, "No Upfront", None).expect("recognized commitment fee");
    assert_eq!(
        accepted_result.component(),
        CommitmentComponent::CommitmentFee
    );
    assert_eq!(accepted_result.amount(), accepted.amount());

    let rejected_row = Cur2ExportRow {
        row_number: 302,
        line_item_type: Some("CommitmentFeeX"),
        usage: Some("CommitmentFeeX"),
        amount: Some("2.50"),
        ..fee_row()
    };
    let rejected = adapted(&rejected_row);
    let rejected_result = assess_commitment_charge(&rejected, "", None)
        .expect_err("unrecognized commitment must not be a successful assessment");
    assert_eq!(rejected_result.row_number(), rejected.row_number());
    assert_eq!(rejected_result.line_item_type(), rejected.line_item_type());
    assert_eq!(rejected_result.amount(), rejected.amount());
    assert_eq!(rejected_result.amount().scaled_units(), 25_000_000_000);
}
