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

use inventory_assessment::finance::charge_category::{ChargeCategory, classify_cur_line};
use inventory_assessment::finance::commitment_charge::{
    CommitmentComponent, assess_commitment_charge,
};
use inventory_assessment::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};
use inventory_assessment::prices::p01::DecimalScaled;

fn row(
    row_number: usize,
    line_item_type: &'static str,
    usage: &'static str,
    amount: &'static str,
) -> Cur2ExportRow<'static> {
    Cur2ExportRow {
        row_number,
        line_item_type: Some(line_item_type),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("123456789012"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some(usage),
        usage_start: Some("2026-01-05T12:00:00Z"),
        usage_end: Some("2026-01-05T13:00:00Z"),
        usage_amount: Some("0"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id: None,
        bedrock_model: None,
    }
}

#[test]
fn public_consumer_distinguishes_commitment_success_and_preserves_unknown_charge_identity() {
    let fee_row = row(
        980,
        "SavingsPlanRecurringFee",
        "SavingsPlanRecurringFee",
        "1.25",
    );
    let fee = adapt_cur2_row(&fee_row).expect("valid commitment fee fixture");
    let fee_assessment = assess_commitment_charge(&fee, "No Upfront", None)
        .expect("recognized fee remains a successful assessment");
    assert_eq!(
        classify_cur_line(&fee).category(),
        ChargeCategory::Commitment
    );
    assert_eq!(
        fee_assessment.component(),
        CommitmentComponent::CommitmentFee
    );
    assert_eq!(fee_assessment.amount().scaled_units(), 12_500_000_000);

    let covered_row = row(981, "SavingsPlanCoveredUsage", "BoxUsage:m7i.large", "0.00");
    let covered = adapt_cur2_row(&covered_row).expect("valid covered-usage fixture");
    let covered_assessment = assess_commitment_charge(&covered, "All Upfront", None)
        .expect("recognized covered usage remains a successful assessment");
    assert_eq!(
        classify_cur_line(&covered).category(),
        ChargeCategory::Usage
    );
    assert_eq!(
        covered_assessment.component(),
        CommitmentComponent::CoveredUsage,
    );
    assert_eq!(covered_assessment.amount(), covered.amount());
    assert_ne!(fee_assessment.component(), covered_assessment.component());

    let unknown_row = row(982, "CommitmentFeeX", "CommitmentFeeX", "2.50");
    let unknown = adapt_cur2_row(&unknown_row).expect("valid unknown-kind fixture");
    let rejection = assess_commitment_charge(&unknown, "All Upfront", None)
        .expect_err("unknown commitment kind cannot publish a successful assessment");
    assert_eq!(rejection.row_number(), unknown.row_number());
    assert_eq!(rejection.line_item_type(), unknown.line_item_type());
    assert_eq!(rejection.amount(), unknown.amount());
    assert_eq!(rejection.amount().scaled_units(), 25_000_000_000);
}

#[test]
fn only_all_upfront_recurring_charges_report_unused_commitment() {
    let recurring = row(983, "SavingsPlanRecurringFee", "ComputeSP", "0.25");
    let fee = adapt_cur2_row(&recurring).expect("valid recurring charge");
    let unused = assess_commitment_charge(&fee, "All Upfront", None).expect("unused amount");
    assert_eq!(unused.component(), CommitmentComponent::UnusedCommitment);
    assert_eq!(unused.amount(), fee.amount());
    for payment in ["No Upfront", "Partial Upfront"] {
        let assessment = assess_commitment_charge(&fee, payment, None).expect("recurring fee");
        assert_eq!(assessment.component(), CommitmentComponent::CommitmentFee);
    }
    for payment in ["", "All Upfront ", "Unknown"] {
        let rejected = assess_commitment_charge(&fee, payment, None).expect_err("ambiguous fee");
        assert_eq!(rejected.row_number(), fee.row_number());
        assert_eq!(rejected.line_item_type(), "SavingsPlanRecurringFee");
        assert_eq!(rejected.amount(), fee.amount());
        for raw in [1, 10_000_000_000] {
            assert_eq!(
                assess_commitment_charge(&fee, payment, Some(DecimalScaled::from_scaled(raw))),
                Err(rejected)
            );
        }
    }
    let offset = row(984, "SavingsPlanNegation", "BoxUsage:m7i.large", "-0.25");
    let line = adapt_cur2_row(&offset).expect("valid negation");
    let result = assess_commitment_charge(&line, "All Upfront", None).expect("offset");
    assert_eq!(result.component(), CommitmentComponent::CoveredUsageOffset);
    assert_eq!(result.amount().scaled_units(), -2_500_000_000);
    assert_eq!(
        assess_commitment_charge(&fee, "All Upfront", None),
        Ok(unused)
    );
}

#[test]
fn utilization_bounds_preserve_the_charge_and_do_not_invent_zero_usage() {
    let recurring = row(985, "SavingsPlanRecurringFee", "ComputeSP", "1.25");
    let fee = adapt_cur2_row(&recurring).expect("valid recurring charge");
    for (raw, expected) in [
        (-1, None),
        (0, None),
        (1, Some(1)),
        (10_000_000_000, Some(10_000_000_000)),
        (10_000_000_001, None),
    ] {
        let assessment =
            assess_commitment_charge(&fee, "No Upfront", Some(DecimalScaled::from_scaled(raw)))
                .expect("retained fee");
        assert_eq!(assessment.amount(), fee.amount());
        assert_eq!(assessment.component(), CommitmentComponent::CommitmentFee);
        assert_eq!(
            assessment
                .utilization()
                .value()
                .map(DecimalScaled::scaled_units),
            expected
        );
    }
}
