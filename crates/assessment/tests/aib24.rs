use inventory_assessment::finance::cur2_adapter::{
    Cur2ExportRow, Cur2Line, MAX_CUR2_ROWS, adapt_cur2_row,
};
use inventory_assessment::finance::gpu_sagemaker_spend::{
    GpuSageMakerSpendError, SpendEvidenceState, SpendProduct, assess_gpu_sagemaker_spend,
};
use inventory_assessment::prices::p01::{Currency, Money, PriceError};

fn row<'a>(
    row_number: usize,
    service: &'a str,
    usage: &'a str,
    amount: &'a str,
    resource_id: Option<&'a str>,
) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("210987654321"),
        region: Some("us-east-1"),
        service: Some(service),
        usage: Some(usage),
        usage_start: Some("2026-01-05T12:00:00Z"),
        usage_end: Some("2026-01-05T13:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id,
    }
}

fn adapt<'a>(row: &Cur2ExportRow<'a>) -> Cur2Line<'a> {
    adapt_cur2_row(row).expect("valid CUR2 fixture")
}

#[test]
fn recognized_gpu_and_sagemaker_groups_have_service_totals_and_deterministic_replay() {
    let gpu_a = row(24, "AmazonEC2", "BoxUsage:p5.48xlarge", "12.50", Some("i-gpu"));
    let gpu_b = row(21, "AmazonEC2", "USW2-SpotUsage:p5.48xlarge", "2.50", Some("i-gpu"));
    let sagemaker = row(22, "Amazon SageMaker", "ml.p5.48xlarge", "30.00", None);
    let lines = [adapt(&gpu_a), adapt(&sagemaker), adapt(&gpu_b)];

    let accepted = assess_gpu_sagemaker_spend(&lines).expect("valid spend assessment");
    assert_eq!(accepted.line_count(), 3);
    assert_eq!(accepted.evidence().observed_lines(), 3);
    assert_eq!(accepted.evidence().recognized_lines(), 3);
    assert_eq!(accepted.evidence().unclassified_lines(), 0);
    assert_eq!(accepted.evidence_state(), SpendEvidenceState::Unverified);
    assert_eq!(accepted.groups().len(), 3);
    assert_eq!(accepted.service_totals().len(), 2);
    assert!(accepted.unclassified_totals().is_empty());
    let gpu_total = accepted
        .service_totals()
        .iter()
        .find(|total| total.product() == SpendProduct::GpuInstance)
        .expect("GPU total retained");
    assert_eq!(gpu_total.service(), "AmazonEC2");
    assert_eq!(gpu_total.amount(), Money::new(150_000_000_000, Currency::USD));
    assert_eq!(gpu_total.line_count(), 2);
    let sagemaker_total = accepted
        .service_totals()
        .iter()
        .find(|total| total.product() == SpendProduct::SageMaker)
        .expect("SageMaker total retained");
    assert_eq!(sagemaker_total.amount(), Money::new(300_000_000_000, Currency::USD));
    assert_eq!(assess_gpu_sagemaker_spend(&lines), Ok(accepted.clone()));

    let reordered = [lines[2], lines[0], lines[1]];
    let replay = assess_gpu_sagemaker_spend(&reordered).expect("reordered replay succeeds");
    assert_eq!(replay.service_totals(), accepted.service_totals());
    assert_eq!(replay.groups(), accepted.groups());
}

#[test]
fn unknown_products_are_retained_as_unclassified_and_cannot_publish_success() {
    let recognized = row(31, "AmazonEC2", "BoxUsage:g5.2xlarge", "7.00", None);
    let unknown = row(32, "AmazonEC2", "BoxUsage:m7i.large", "4.25", None);
    let unknown_sagemaker = row(33, "Amazon SageMaker", "made-up-product-usage", "2.25", None);
    let accepted = assess_gpu_sagemaker_spend(&[adapt(&recognized)])
        .expect("recognized line publishes first");
    assert_eq!(accepted.service_totals().len(), 1);
    assert_eq!(accepted.evidence_state(), SpendEvidenceState::Unverified);

    let result = assess_gpu_sagemaker_spend(&[
        adapt(&recognized),
        adapt(&unknown),
        adapt(&unknown_sagemaker),
    ])
    .expect("unknown product remains a successful accounting result");
    assert_eq!(result.line_count(), 3);
    assert_eq!(result.evidence_state(), SpendEvidenceState::Partial);
    assert_eq!(result.evidence().observed_lines(), 3);
    assert_eq!(result.evidence().recognized_lines(), 1);
    assert_eq!(result.evidence().unclassified_lines(), 2);
    assert_eq!(result.service_totals().len(), 1);
    assert_eq!(result.service_totals()[0].amount(), Money::new(70_000_000_000, Currency::USD));
    assert_eq!(result.unclassified_totals().len(), 2);
    let unknown_gpu = result
        .unclassified_totals()
        .iter()
        .find(|total| total.service() == "AmazonEC2")
        .expect("unknown GPU usage retained");
    assert_eq!(unknown_gpu.resource_id(), None);
    assert_eq!(unknown_gpu.usage(), "BoxUsage:m7i.large");
    assert_eq!(unknown_gpu.amount(), Money::new(42_500_000_000, Currency::USD));
    assert_eq!(unknown_gpu.line_count(), 1);
    let unknown_sagemaker_total = result
        .unclassified_totals()
        .iter()
        .find(|total| total.service() == "Amazon SageMaker")
        .expect("unknown SageMaker usage retained");
    assert_eq!(unknown_sagemaker_total.usage(), "made-up-product-usage");
    assert_eq!(unknown_sagemaker_total.amount(), Money::new(22_500_000_000, Currency::USD));
    assert_eq!(unknown_sagemaker_total.line_count(), 1);
    let replay = assess_gpu_sagemaker_spend(&[adapt(&recognized)])
        .expect("accepted input recovers after partial evidence");
    assert_eq!(replay, accepted);
}

#[test]
fn missing_resource_identity_keeps_service_spend_and_dimensions_do_not_merge() {
    let missing_resource = row(41, "AmazonEC2", "BoxUsage:p4d.24xlarge", "5.00", None);
    let known_resource = row(42, "AmazonEC2", "BoxUsage:p4d.24xlarge", "8.00", Some("i-known"));
    let lines = [adapt(&missing_resource), adapt(&known_resource)];
    let result = assess_gpu_sagemaker_spend(&lines).expect("both lines are counted");

    assert_eq!(result.groups().len(), 2);
    assert_eq!(result.groups()[0].resource_id(), None);
    assert_eq!(result.groups()[0].amount(), Money::new(50_000_000_000, Currency::USD));
    assert_eq!(result.groups()[1].resource_id(), Some("i-known"));
    assert_eq!(result.groups()[1].amount(), Money::new(80_000_000_000, Currency::USD));
    assert_eq!(result.service_totals().len(), 1);
    assert_eq!(result.service_totals()[0].amount(), Money::new(130_000_000_000, Currency::USD));
    assert_eq!(result.service_totals()[0].line_count(), 2);
}

#[test]
fn product_matching_rejects_adjacent_unknowns_but_keeps_all_amounts() {
    let near_family = row(51, "AmazonEC2", "BoxUsage:p50.48xlarge", "1.00", None);
    let wrong_service = row(52, "AmazonRDS", "BoxUsage:g5.2xlarge", "2.00", None);
    let unknown_sagemaker = row(54, "Amazon SageMaker", "ml.unknown.4xlarge", "4.00", None);
    let wrong_usage_kind = row(53, "AmazonEC2", "EBS:VolumeUsage:p5.48xlarge", "3.00", None);
    let lines = [
        adapt(&near_family),
        adapt(&wrong_service),
        adapt(&wrong_usage_kind),
        adapt(&unknown_sagemaker),
    ];
    let result = assess_gpu_sagemaker_spend(&lines).expect("unrecognized rows remain counted");
    assert!(result.service_totals().is_empty());
    assert_eq!(result.unclassified_totals().len(), 4);
    assert_eq!(result.unclassified_totals().iter().map(|total| total.amount().scaled_units()).sum::<i128>(), 100_000_000_000);
    assert_eq!(result.evidence().unclassified_lines(), 4);
    assert_eq!(result.evidence_state(), SpendEvidenceState::Partial);
}

#[test]
fn p3dn_gpu_usage_is_recognized_for_ec2_and_sagemaker() {
    let ec2 = row(55, "AmazonEC2", "BoxUsage:p3dn.24xlarge", "1.00", None);
    let sagemaker = row(56, "Amazon SageMaker", "ml.p3dn.24xlarge", "2.00", None);
    let result = assess_gpu_sagemaker_spend(&[adapt(&ec2), adapt(&sagemaker)])
        .expect("p3dn GPU usage is recognized");

    assert_eq!(result.evidence().recognized_lines(), 2);
    assert_eq!(result.evidence().unclassified_lines(), 0);
    assert!(result.unclassified_totals().is_empty());
    let gpu_total = result
        .service_totals()
        .iter()
        .find(|total| total.product() == SpendProduct::GpuInstance)
        .expect("EC2 p3dn usage contributes to GPU spend");
    assert_eq!(gpu_total.amount(), Money::new(10_000_000_000, Currency::USD));
    let sagemaker_total = result
        .service_totals()
        .iter()
        .find(|total| total.product() == SpendProduct::SageMaker)
        .expect("SageMaker p3dn usage contributes to SageMaker spend");
    assert_eq!(sagemaker_total.amount(), Money::new(20_000_000_000, Currency::USD));
}

#[test]
fn malformed_gpu_usage_prefix_stays_unclassified_after_a_recognized_assessment() {
    let recognized = row(56, "AmazonEC2", "USW2-BoxUsage:g5.2xlarge", "7.00", None);
    let malformed = row(57, "AmazonEC2", "mystery-BoxUsage:p5.48xlarge", "5.00", None);
    let malformed_region = row(58, "AmazonEC2", "A1BC-BoxUsage:p5.48xlarge", "3.00", None);

    let accepted = assess_gpu_sagemaker_spend(&[adapt(&recognized)])
        .expect("recognized GPU usage is retained");
    assert_eq!(accepted.service_totals().len(), 1);
    assert_eq!(accepted.service_totals()[0].product(), SpendProduct::GpuInstance);
    assert_eq!(accepted.service_totals()[0].amount(), Money::new(70_000_000_000, Currency::USD));

    let result = assess_gpu_sagemaker_spend(&[
        adapt(&recognized),
        adapt(&malformed),
        adapt(&malformed_region),
    ])
    .expect("malformed GPU usage remains accounted as unclassified");
    assert_eq!(result.service_totals().len(), 1);
    assert_eq!(result.service_totals()[0].amount(), Money::new(70_000_000_000, Currency::USD));
    assert_eq!(result.evidence().recognized_lines(), 1);
    assert_eq!(result.evidence().unclassified_lines(), 2);
    assert_eq!(result.evidence_state(), SpendEvidenceState::Partial);
    assert_eq!(result.unclassified_totals().len(), 2);
    let unknown_prefix_total = result
        .unclassified_totals()
        .iter()
        .find(|total| total.usage() == "mystery-BoxUsage:p5.48xlarge")
        .expect("unknown usage prefix remains unclassified");
    assert_eq!(unknown_prefix_total.amount(), Money::new(50_000_000_000, Currency::USD));
    assert_eq!(unknown_prefix_total.line_count(), 1);
    let malformed_region_total = result
        .unclassified_totals()
        .iter()
        .find(|total| total.usage() == "A1BC-BoxUsage:p5.48xlarge")
        .expect("malformed region prefix remains unclassified");
    assert_eq!(malformed_region_total.amount(), Money::new(30_000_000_000, Currency::USD));
    assert_eq!(malformed_region_total.line_count(), 1);

    let recovered = assess_gpu_sagemaker_spend(&[adapt(&recognized)])
        .expect("recognized GPU assessment recovers after unclassified evidence");
    assert_eq!(recovered, accepted);
}

#[test]
fn repeated_group_rows_sum_cost_and_usage_and_reject_usage_overflow() {
    let sample = row(59, "Amazon SageMaker", "ml.p5.48xlarge", "12.50", None);
    let first_quantity = adapt(&sample);
    let larger_quantity = Cur2ExportRow {
        usage_amount: Some("2"),
        amount: Some("25.00"),
        ..sample
    };
    let result = assess_gpu_sagemaker_spend(&[first_quantity, adapt(&larger_quantity)])
        .expect("different quantities aggregate into one group");

    assert_eq!(result.groups().len(), 1);
    assert_eq!(result.groups()[0].line_count(), 2);
    assert_eq!(
        result.groups()[0].amount(),
        Money::new(375_000_000_000, Currency::USD),
    );
    assert_eq!(
        result.groups()[0].usage_amount().scaled_units(),
        30_000_000_000,
    );
    assert_eq!(result.service_totals().len(), 1);
    assert_eq!(
        result.service_totals()[0].amount(),
        Money::new(375_000_000_000, Currency::USD),
    );
    assert_eq!(result.service_totals()[0].line_count(), 2);

    let maximum_usage = row(
        60,
        "Amazon SageMaker",
        "ml.p5.48xlarge",
        "0.00",
        None,
    );
    let maximum_usage = Cur2ExportRow {
        usage_amount: Some("17014118346046923173168730371.5884105727"),
        ..maximum_usage
    };
    let maximum_line = adapt(&maximum_usage);
    assert_eq!(
        assess_gpu_sagemaker_spend(&[maximum_line, maximum_line]),
        Err(GpuSageMakerSpendError::Total(PriceError::Overflow)),
    );

    let unknown = row(61, "AmazonEC2", "BoxUsage:m7i.large", "3.00", None);
    let unknown_line = adapt(&unknown);
    let unclassified = assess_gpu_sagemaker_spend(&[unknown_line, unknown_line])
        .expect("repeated unknown rows remain unclassified");
    assert_eq!(unclassified.groups().len(), 1);
    assert_eq!(unclassified.groups()[0].line_count(), 2);
    assert_eq!(
        unclassified.groups()[0].amount(),
        Money::new(60_000_000_000, Currency::USD),
    );
    assert_eq!(
        unclassified.groups()[0].usage_amount().scaled_units(),
        20_000_000_000,
    );
    assert_eq!(unclassified.unclassified_totals().len(), 1);
    assert_eq!(unclassified.unclassified_totals()[0].line_count(), 2);
    assert_eq!(
        unclassified.unclassified_totals()[0].amount(),
        Money::new(60_000_000_000, Currency::USD),
    );
    assert_eq!(
        unclassified.unclassified_totals()[0].usage_amount().scaled_units(),
        20_000_000_000,
    );
}

#[test]
fn signed_usage_extremes_cancel_independently_of_input_order() {
    let minimum = Cur2ExportRow {
        usage_amount: Some("-17014118346046923173168730371.5884105728"),
        ..row(62, "Amazon SageMaker", "ml.p5.48xlarge", "0.00", None)
    };
    let maximum = Cur2ExportRow {
        usage_amount: Some("17014118346046923173168730371.5884105727"),
        ..row(63, "Amazon SageMaker", "ml.p5.48xlarge", "0.00", None)
    };
    let lines = [
        adapt(&minimum),
        adapt(&minimum),
        adapt(&maximum),
        adapt(&maximum),
    ];
    let result = assess_gpu_sagemaker_spend(&lines)
        .expect("signed usage quantities cancel without intermediate overflow");

    assert_eq!(result.groups().len(), 1);
    assert_eq!(result.groups()[0].amount(), Money::new(0, Currency::USD));
    assert_eq!(result.groups()[0].usage_amount().scaled_units(), -2);
    assert_eq!(result.service_totals()[0].amount(), Money::new(0, Currency::USD));
    let reordered = [lines[2], lines[0], lines[3], lines[1]];
    assert_eq!(assess_gpu_sagemaker_spend(&reordered), Ok(result));
}

#[test]
fn mixed_currency_totals_stay_separate_and_overflow_rejects_the_result() {
    let usd_a = row(61, "Amazon SageMaker AI", "ml.p5.48xlarge", "1.00", None);
    let usd_b = row(62, "Amazon SageMaker AI", "ml.p5.48xlarge", "2.00", None);
    let eur_base = row(65, "Amazon SageMaker AI", "ml.p5.48xlarge", "1.00", None);
    let eur_row = Cur2ExportRow { currency: Some("EUR"), ..eur_base };
    let lines = [adapt(&usd_a), adapt(&usd_b), adapt(&eur_row)];
    let result = assess_gpu_sagemaker_spend(&lines).expect("currency totals remain distinct");
    assert_eq!(result.service_totals().len(), 2);
    assert_eq!(result.service_totals()[0].amount(), Money::new(10_000_000_000, Currency::EUR));
    assert_eq!(result.service_totals()[1].amount(), Money::new(30_000_000_000, Currency::USD));

    let maximum = row(63, "Amazon SageMaker", "ml.p5.48xlarge", "17014118346046923173168730371.5884105727", None);
    let tick = row(64, "Amazon SageMaker", "ml.p5.48xlarge", "0.0000000001", None);
    assert_eq!(
        assess_gpu_sagemaker_spend(&[adapt(&maximum), adapt(&tick)]),
        Err(GpuSageMakerSpendError::Total(PriceError::Overflow)),
    );
}

#[test]
fn extreme_group_amounts_cancel_without_intermediate_overflow_and_are_permutation_invariant() {
    let negative_min = row(
        81,
        "Amazon SageMaker",
        "ml.p5.48xlarge",
        "-17014118346046923173168730371.5884105728",
        None,
    );
    let negative_offset = row(82, "Amazon SageMaker", "ml.p5.48xlarge", "-0.0000000001", None);
    let negative_correction = row(83, "Amazon SageMaker", "ml.p5.48xlarge", "0.0000000001", None);
    let positive_max = row(
        84,
        "Amazon SageMaker",
        "ml.p5.48xlarge",
        "17014118346046923173168730371.5884105727",
        Some("i-positive"),
    );
    let positive_offset = row(
        85,
        "Amazon SageMaker",
        "ml.p5.48xlarge",
        "0.0000000001",
        Some("i-positive"),
    );
    let positive_correction = row(
        86,
        "Amazon SageMaker",
        "ml.p5.48xlarge",
        "-0.0000000001",
        Some("i-positive"),
    );
    let lines = [
        adapt(&negative_min),
        adapt(&negative_offset),
        adapt(&negative_correction),
        adapt(&positive_max),
        adapt(&positive_offset),
        adapt(&positive_correction),
    ];
    let result = assess_gpu_sagemaker_spend(&lines).expect("offsetting extremes remain representable");
    assert_eq!(result.groups().len(), 2);
    assert_eq!(result.groups()[0].amount(), Money::new(i128::MIN, Currency::USD));
    assert_eq!(result.groups()[1].amount(), Money::new(i128::MAX, Currency::USD));
    assert_eq!(result.service_totals().len(), 1);
    assert_eq!(result.service_totals()[0].amount(), Money::new(-1, Currency::USD));

    let reordered = [lines[4], lines[1], lines[5], lines[3], lines[2], lines[0]];
    assert_eq!(assess_gpu_sagemaker_spend(&reordered), Ok(result));

    assert_eq!(
        assess_gpu_sagemaker_spend(&[adapt(&negative_min), adapt(&negative_offset)]),
        Err(GpuSageMakerSpendError::Total(PriceError::Overflow)),
    );
    assert_eq!(
        assess_gpu_sagemaker_spend(&[adapt(&positive_max), adapt(&positive_offset)]),
        Err(GpuSageMakerSpendError::Total(PriceError::Overflow)),
    );
}

#[test]
fn service_total_extremes_cancel_across_group_boundaries() {
    let maximum = row(
        87,
        "Amazon SageMaker",
        "ml.p5.48xlarge",
        "17014118346046923173168730371.5884105727",
        Some("i-a"),
    );
    let positive_tick = row(
        88,
        "Amazon SageMaker",
        "ml.p5.48xlarge",
        "0.0000000001",
        Some("i-b"),
    );
    let negative_tick = row(
        89,
        "Amazon SageMaker",
        "ml.p5.48xlarge",
        "-0.0000000001",
        Some("i-c"),
    );
    let result = assess_gpu_sagemaker_spend(&[
        adapt(&maximum),
        adapt(&positive_tick),
        adapt(&negative_tick),
    ])
    .expect("offsetting groups retain a representable service total");
    assert_eq!(result.groups().len(), 3);
    assert_eq!(result.service_totals().len(), 1);
    assert_eq!(result.service_totals()[0].amount(), Money::new(i128::MAX, Currency::USD));
    let reordered = [adapt(&negative_tick), adapt(&maximum), adapt(&positive_tick)];
    assert_eq!(assess_gpu_sagemaker_spend(&reordered), Ok(result));
}

#[test]
fn service_total_overflow_across_distinct_groups_is_order_independent() {
    let maximum = row(
        90,
        "Amazon SageMaker",
        "ml.p5.48xlarge",
        "17014118346046923173168730371.5884105727",
        Some("i-a"),
    );
    let positive_tick = row(
        91,
        "Amazon SageMaker",
        "ml.p5.48xlarge",
        "0.0000000001",
        Some("i-b"),
    );
    let expected = Err(GpuSageMakerSpendError::Total(PriceError::Overflow));

    assert_eq!(
        assess_gpu_sagemaker_spend(&[adapt(&maximum), adapt(&positive_tick)]),
        expected,
    );
    assert_eq!(
        assess_gpu_sagemaker_spend(&[adapt(&positive_tick), adapt(&maximum)]),
        expected,
    );
}

#[test]
fn exact_row_cap_succeeds_and_excess_after_success_is_rejected_cleanly() {
    let sample = row(71, "AmazonEC2", "BoxUsage:g4dn.xlarge", "0.01", None);
    let line = adapt(&sample);
    let exact = vec![line; MAX_CUR2_ROWS];
    let accepted = assess_gpu_sagemaker_spend(&exact).expect("exact line cap accepted");
    assert_eq!(accepted.line_count(), MAX_CUR2_ROWS);
    assert_eq!(accepted.groups().len(), 1);
    assert_eq!(accepted.groups()[0].line_count(), MAX_CUR2_ROWS);
    assert_eq!(
        accepted.groups()[0].usage_amount().scaled_units(),
        MAX_CUR2_ROWS as i128 * 10_000_000_000,
    );
    assert_eq!(
        accepted.groups()[0].amount(),
        Money::new(MAX_CUR2_ROWS as i128 * 100_000_000, Currency::USD),
    );
    assert_eq!(accepted.service_totals()[0].line_count(), MAX_CUR2_ROWS);
    assert_eq!(
        accepted.service_totals()[0].amount(),
        Money::new(MAX_CUR2_ROWS as i128 * 100_000_000, Currency::USD),
    );

    let excessive = vec![line; MAX_CUR2_ROWS + 1];
    assert_eq!(
        assess_gpu_sagemaker_spend(&excessive),
        Err(GpuSageMakerSpendError::TooManyLines),
    );
    let recovered = assess_gpu_sagemaker_spend(&[line]).expect("valid call recovers after rejection");
    assert_eq!(recovered.line_count(), 1);
    assert_eq!(recovered.service_totals()[0].amount(), Money::new(100_000_000, Currency::USD));
}
