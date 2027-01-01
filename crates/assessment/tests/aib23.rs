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
#![allow(clippy::expect_used, clippy::indexing_slicing)]

use inventory_assessment::finance::bedrock_spend::{
    BedrockModel, BedrockModelEvidence, BedrockSpendError, aggregate_bedrock_spend,
};
use inventory_assessment::finance::cur2_adapter::{
    Cur2ExportRow, Cur2Line, MAX_CUR2_ROWS, adapt_cur2_row,
};
use inventory_assessment::prices::p01::{Currency, DecimalScaled, Money};

fn row<'a>(
    row_number: usize,
    amount: &'a str,
    service: &'a str,
    usage_account: &'a str,
    resource_id: Option<&'a str>,
) -> Cur2ExportRow<'a> {
    Cur2ExportRow {
        row_number,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some(usage_account),
        region: Some("us-east-1"),
        service: Some(service),
        usage: Some("USE1-InputTokenCount"),
        usage_start: Some("2026-01-05T12:00:00Z"),
        usage_end: Some("2026-01-05T13:00:00Z"),
        usage_amount: Some("100"),
        amount: Some(amount),
        currency: Some("USD"),
        resource_id,

        bedrock_model: None,
    }
}

fn adapt<'a>(row: &Cur2ExportRow<'a>) -> Cur2Line<'a> {
    adapt_cur2_row(row).expect("valid CUR2 row fixture")
}

fn known<'row, 'data>(line: &'row Cur2Line<'data>) -> BedrockModelEvidence<'row, 'data, 'data> {
    BedrockModelEvidence::for_line(line).expect("model identifier observed in CUR resource ID")
}

#[test]
fn public_consumer_groups_known_model_spend_without_losing_dimensions_or_sources() {
    let first_row = row(
        10,
        "1.25",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    let second_row = row(
        11,
        "2.50",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    let other_account_row = row(
        12,
        "4.00",
        "Amazon Bedrock",
        "210987654321",
        Some("anthropic.claude-3-haiku"),
    );
    let other_model_row = row(
        13,
        "8.00",
        "Amazon Bedrock",
        "123456789012",
        Some("amazon.titan-text-express-v1"),
    );
    let lines = [
        adapt(&first_row),
        adapt(&second_row),
        adapt(&other_account_row),
        adapt(&other_model_row),
    ];
    let evidence = [
        Some(known(&lines[0])),
        Some(known(&lines[1])),
        Some(known(&lines[2])),
        Some(known(&lines[3])),
    ];

    let outcome = aggregate_bedrock_spend(&lines, &evidence).expect("complete Bedrock aggregation");
    assert!(outcome.is_complete());
    let totals = outcome.report().totals();
    assert_eq!(totals.len(), 3);

    let model_total = totals
        .iter()
        .find(|total| {
            total.key().model() == BedrockModel::Known("anthropic.claude-3-haiku")
                && total.key().usage_account() == Some("123456789012")
        })
        .expect("matching model and account total");
    assert_eq!(
        model_total.usage_amount(),
        DecimalScaled::from_scaled(2_000_000_000_000)
    );
    assert_eq!(
        model_total.spend(),
        Money::new(37_500_000_000, Currency::USD)
    );
    assert_eq!(model_total.source_count(), 2);
    assert_eq!(
        model_total
            .sources()
            .first()
            .map(|source| source.row_number()),
        Some(10)
    );
    assert_eq!(
        model_total
            .sources()
            .get(1)
            .map(|source| source.row_number()),
        Some(11)
    );
    assert_eq!(model_total.key().payer_account(), "123456789012");
    assert_eq!(model_total.key().region(), "us-east-1");
    assert_eq!(
        model_total.key().resource_id(),
        Some("anthropic.claude-3-haiku")
    );
    assert_eq!(
        model_total.sources().first().map(|source| source.usage()),
        Some("USE1-InputTokenCount")
    );
    assert_eq!(
        model_total
            .sources()
            .first()
            .map(|source| source.line_item_type()),
        Some("Usage")
    );
    assert_eq!(
        model_total
            .sources()
            .first()
            .map(|source| source.usage_amount()),
        Some(DecimalScaled::from_scaled(1_000_000_000_000))
    );
    assert_eq!(
        model_total.sources().first().map(|source| source.amount()),
        Some(Money::new(12_500_000_000, Currency::USD))
    );
    assert_eq!(model_total.key().period().year(), 2026);
    assert_eq!(model_total.key().period().month(), 1);
    assert_eq!(model_total.key().currency(), Currency::USD);

    assert!(totals.iter().any(|total| {
        total.key().model() == BedrockModel::Known("anthropic.claude-3-haiku")
            && total.key().usage_account() == Some("210987654321")
            && total.spend() == Money::new(40_000_000_000, Currency::USD)
    }));
    assert!(totals.iter().any(|total| {
        total.key().model() == BedrockModel::Known("amazon.titan-text-express-v1")
            && total.spend() == Money::new(80_000_000_000, Currency::USD)
    }));
}

#[test]
fn independent_model_resource_payer_and_currency_dimensions_stay_separate() {
    let model = "anthropic.claude-3-haiku";
    let first_payer = row(60, "1.00", "Amazon Bedrock", "123456789012", Some(model));
    let mut second_payer = first_payer;
    second_payer.row_number = 61;
    second_payer.payer_account = Some("210987654321");

    let usd = row(62, "1.00", "Amazon Bedrock", "234567890123", Some(model));
    let mut eur = usd;
    eur.row_number = 63;
    eur.currency = Some("EUR");

    let mut bare_resource = row(64, "1.00", "Amazon Bedrock", "345678901234", Some(model));
    bare_resource.bedrock_model = Some(model);
    let mut arn_resource = bare_resource;
    arn_resource.row_number = 65;
    arn_resource.resource_id =
        Some("arn:aws:bedrock:us-east-1::foundation-model/anthropic.claude-3-haiku");
    arn_resource.bedrock_model = Some(model);

    let mut first_model = row(66, "1.00", "Amazon Bedrock", "456789012345", None);
    first_model.bedrock_model = Some("anthropic.claude-3-haiku");
    let mut second_model = first_model;
    second_model.row_number = 67;
    second_model.bedrock_model = Some("amazon.titan-text-express-v1");

    let rows = [
        first_payer,
        second_payer,
        usd,
        eur,
        bare_resource,
        arn_resource,
        first_model,
        second_model,
    ];
    let lines: Vec<_> = rows.iter().map(adapt).collect();
    let evidence: Vec<_> = lines.iter().map(|line| Some(known(line))).collect();
    let outcome = aggregate_bedrock_spend(&lines, &evidence)
        .expect("independently varied grouping dimensions aggregate");

    assert!(outcome.is_complete());
    assert_eq!(outcome.report().totals().len(), rows.len());
    for (index, source_row) in rows.iter().enumerate() {
        let total = outcome
            .report()
            .totals()
            .iter()
            .find(|total| {
                total
                    .sources()
                    .first()
                    .is_some_and(|source| source.row_number() == source_row.row_number)
            })
            .expect("each source row remains in its independent total");
        assert_eq!(total.source_count(), 1);
        assert_eq!(
            total.usage_amount(),
            DecimalScaled::from_scaled(1_000_000_000_000)
        );
        assert_eq!(
            total.spend(),
            Money::new(10_000_000_000, total.key().currency())
        );
        assert_eq!(total.sources()[0].row_number(), source_row.row_number);
        assert_eq!(total.sources()[0].line_item_type(), "Usage");
        assert_eq!(
            total.sources()[0].usage_amount(),
            DecimalScaled::from_scaled(1_000_000_000_000)
        );
        assert_eq!(
            total.sources()[0].amount(),
            Money::new(10_000_000_000, total.key().currency())
        );
        assert_eq!(
            total.key().payer_account(),
            source_row.payer_account.unwrap()
        );
        assert_eq!(total.key().resource_id(), source_row.resource_id);
        assert_eq!(total.key().currency(), lines[index].currency());
        assert_eq!(
            total.key().model(),
            BedrockModel::Known(evidence[index].expect("evidence matches row").model_id())
        );
    }
}

#[test]
fn identical_model_usage_in_distinct_billing_periods_stays_separate() {
    let january_row = row(
        14,
        "1.25",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    let mut february_row = row(
        15,
        "2.50",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    february_row.bill_billing_period_start_date = Some("2026-02-01T00:00:00Z");
    let lines = [adapt(&january_row), adapt(&february_row)];
    let evidence = [Some(known(&lines[0])), Some(known(&lines[1]))];

    let outcome = aggregate_bedrock_spend(&lines, &evidence).expect("both periods aggregate");
    assert!(outcome.is_complete());
    let totals = outcome.report().totals();
    assert_eq!(totals.len(), 2);
    assert_eq!(totals[0].key().period().year(), 2026);
    assert_eq!(totals[0].key().period().month(), 1);
    assert_eq!(totals[0].spend(), Money::new(12_500_000_000, Currency::USD));
    assert_eq!(totals[1].key().period().year(), 2026);
    assert_eq!(totals[1].key().period().month(), 2);
    assert_eq!(totals[1].spend(), Money::new(25_000_000_000, Currency::USD));
}

#[test]
fn model_evidence_is_bound_to_its_observed_line() {
    let first_row = row(
        40,
        "1.00",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    let second_row = row(
        41,
        "1.00",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    let lines = [adapt(&first_row), adapt(&second_row)];
    let evidence = [Some(known(&lines[1])), Some(known(&lines[0]))];

    assert_eq!(
        aggregate_bedrock_spend(&lines, &evidence),
        Err(BedrockSpendError::EvidenceScopeMismatch { row_number: 40 }),
    );
}

#[test]
fn non_inference_bedrock_usage_is_excluded_from_model_spend() {
    let mut capacity_row = row(42, "5.00", "Amazon Bedrock", "123456789012", None);
    capacity_row.usage = Some("USE1-ProvisionedModelUnits");
    let capacity_line = adapt(&capacity_row);

    assert_eq!(
        BedrockModelEvidence::for_line(&capacity_line),
        Err(BedrockSpendError::NotBedrockInferenceUsage { row_number: 42 }),
    );
    let outcome = aggregate_bedrock_spend(&[capacity_line], &[None])
        .expect("non-inference Bedrock usage is excluded");
    assert!(outcome.is_complete());
    assert!(outcome.report().totals().is_empty());
}

#[test]
fn regional_inference_prefix_must_match_the_cur_region() {
    let east_row = row(
        53,
        "1.00",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    let mut west_row = row(
        54,
        "2.00",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    west_row.region = Some("us-west-2");
    west_row.usage = Some("USW2-InputTokenCount");
    let lines = [adapt(&east_row), adapt(&west_row)];
    let evidence = [Some(known(&lines[0])), Some(known(&lines[1]))];
    let accepted = aggregate_bedrock_spend(&lines, &evidence)
        .expect("supported regional prefixes match their CUR regions");

    assert!(accepted.is_complete());
    assert_eq!(accepted.report().totals().len(), 2);
    assert!(accepted.report().totals().iter().any(|total| {
        total.key().region() == "us-east-1"
            && total.key().model() == BedrockModel::Known("anthropic.claude-3-haiku")
    }));
    assert!(accepted.report().totals().iter().any(|total| {
        total.key().region() == "us-west-2"
            && total.key().model() == BedrockModel::Known("anthropic.claude-3-haiku")
    }));

    let mut mismatched_row = row(
        55,
        "3.00",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    mismatched_row.region = Some("us-west-2");
    let mismatched_line = adapt(&mismatched_row);
    assert_eq!(
        BedrockModelEvidence::for_line(&mismatched_line),
        Err(BedrockSpendError::NotBedrockInferenceUsage { row_number: 55 }),
    );
    let mismatch = aggregate_bedrock_spend(&[mismatched_line], &[None])
        .expect("mismatched regional usage remains unverified spend");
    assert!(!mismatch.is_complete());
    assert!(mismatch.report().has_unknown_model());
    let total = &mismatch.report().totals()[0];
    assert_eq!(total.key().region(), "us-west-2");
    assert_eq!(total.key().model(), BedrockModel::Unknown);
    assert_eq!(total.spend(), Money::new(30_000_000_000, Currency::USD));

    let mut unverified_row = row(
        56,
        "4.00",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    unverified_row.usage = Some("ABC1-InputTokenCount");
    let unverified_line = adapt(&unverified_row);
    assert_eq!(
        BedrockModelEvidence::for_line(&unverified_line),
        Err(BedrockSpendError::NotBedrockInferenceUsage { row_number: 56 }),
    );
    let unverified = aggregate_bedrock_spend(&[unverified_line], &[None])
        .expect("unmapped regional usage remains unverified spend");
    assert!(!unverified.is_complete());
    assert!(unverified.report().has_unknown_model());
    assert_eq!(
        unverified.report().totals()[0].spend(),
        Money::new(40_000_000_000, Currency::USD)
    );
}

#[test]
fn documented_cur_region_usage_prefixes_reach_model_totals() {
    let mappings = [
        ("USE1", "us-east-1"),
        ("USE2", "us-east-2"),
        ("USW1", "us-west-1"),
        ("USW2", "us-west-2"),
        ("AFS1", "af-south-1"),
        ("APE1", "ap-east-1"),
        ("APE2", "ap-east-2"),
        ("APN1", "ap-northeast-1"),
        ("APN2", "ap-northeast-2"),
        ("APN3", "ap-northeast-3"),
        ("APS1", "ap-southeast-1"),
        ("APS2", "ap-southeast-2"),
        ("APS3", "ap-south-1"),
        ("APS4", "ap-southeast-3"),
        ("APS5", "ap-south-2"),
        ("APS6", "ap-southeast-4"),
        ("APS7", "ap-southeast-5"),
        ("APS8", "ap-southeast-6"),
        ("APS9", "ap-southeast-7"),
        ("CAN1", "ca-central-1"),
        ("CAN2", "ca-west-1"),
        ("CNN1", "cn-north-1"),
        ("CNN2", "cn-northwest-1"),
        ("EUC1", "eu-central-1"),
        ("EUC2", "eu-central-2"),
        ("EUN1", "eu-north-1"),
        ("EUS1", "eu-south-1"),
        ("EUS2", "eu-south-2"),
        ("EUW1", "eu-west-1"),
        ("EUW2", "eu-west-2"),
        ("EUW3", "eu-west-3"),
        ("ILC1", "il-central-1"),
        ("MEC1", "me-central-1"),
        ("MES1", "me-south-1"),
        ("MXC1", "mx-central-1"),
        ("SAE1", "sa-east-1"),
        ("UGW1", "us-gov-west-1"),
        ("UGE1", "us-gov-east-1"),
    ];

    for (row_number, (prefix, region)) in mappings.into_iter().enumerate() {
        let mut source_row = row(
            row_number,
            "1.00",
            "Amazon Bedrock",
            "123456789012",
            Some("anthropic.claude-3-haiku"),
        );
        let usage = format!("{prefix}-InputTokenCount");
        source_row.region = Some(region);
        source_row.usage = Some(&usage);
        let line = adapt(&source_row);
        let evidence = [Some(known(&line))];
        let outcome = aggregate_bedrock_spend(std::slice::from_ref(&line), &evidence)
            .expect("documented CUR regional prefix matches the line region");

        assert!(outcome.is_complete());
        assert_eq!(outcome.report().totals().len(), 1);
        assert_eq!(outcome.report().totals()[0].key().region(), region);
        assert_eq!(
            outcome.report().totals()[0].key().model(),
            BedrockModel::Known("anthropic.claude-3-haiku"),
        );
    }
}

#[test]
fn every_supported_inference_metric_reaches_public_model_totals() {
    let metrics = [
        "USE1-InputTokenCount",
        "USE1-OutputTokenCount",
        "USE1-CacheReadInputTokenCount",
        "USE1-CacheWriteInputTokenCount",
        "USE1-ModelInvocationInputTokenCount",
        "USE1-ModelInvocationOutputTokenCount",
        "USE1-InvocationCount",
    ];
    let mut rows = [row(
        50,
        "1.00",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    ); 7];
    for (entry, metric) in rows.iter_mut().zip(metrics) {
        entry.usage = Some(metric);
    }
    let lines: Vec<_> = rows.iter().map(adapt).collect();
    let evidence: Vec<_> = lines.iter().map(|line| Some(known(line))).collect();

    let outcome = aggregate_bedrock_spend(&lines, &evidence)
        .expect("every supported inference metric aggregates with model evidence");
    assert!(outcome.is_complete());
    assert_eq!(outcome.report().totals().len(), 1);
    let total = &outcome.report().totals()[0];
    assert_eq!(
        total.key().model(),
        BedrockModel::Known("anthropic.claude-3-haiku")
    );
    assert_eq!(total.spend(), Money::new(70_000_000_000, Currency::USD));
    assert_eq!(total.source_count(), metrics.len());
    assert_eq!(
        total
            .sources()
            .iter()
            .map(|source| source.usage())
            .collect::<Vec<_>>(),
        metrics,
    );
}

#[test]
fn unknown_bedrock_usage_metric_is_retained_as_unverified_spend() {
    let mut unknown_row = row(52, "3.25", "Amazon Bedrock", "123456789012", None);
    unknown_row.usage = Some("FutureInferenceTokenCount");
    let line = adapt(&unknown_row);

    assert_eq!(
        BedrockModelEvidence::for_line(&line),
        Err(BedrockSpendError::NotBedrockInferenceUsage { row_number: 52 }),
    );
    let outcome = aggregate_bedrock_spend(&[line], &[None])
        .expect("unrecognized Bedrock usage is retained as partial evidence");
    assert!(!outcome.is_complete());
    assert!(outcome.report().has_unknown_model());
    let total = &outcome.report().totals()[0];
    assert_eq!(total.key().model(), BedrockModel::Unknown);
    assert_eq!(total.sources()[0].usage(), "FutureInferenceTokenCount");
    assert_eq!(total.spend(), Money::new(32_500_000_000, Currency::USD));
    assert_eq!(total.source_count(), 1);
}

#[test]
fn missing_model_after_success_is_incomplete_and_retains_unknown_spend() {
    let known_row = row(
        20,
        "1.00",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    let line = adapt(&known_row);
    let valid_evidence = [Some(known(&line))];
    let accepted = aggregate_bedrock_spend(std::slice::from_ref(&line), &valid_evidence)
        .expect("known model observations produce a complete result");
    assert!(accepted.is_complete());
    assert!(!accepted.report().has_unknown_model());
    assert_eq!(
        accepted.report().totals()[0].spend(),
        Money::new(10_000_000_000, Currency::USD)
    );

    let second_model_row = row(
        22,
        "1.00",
        "Amazon Bedrock",
        "123456789012",
        Some("amazon.titan-text-express-v1"),
    );
    let second_model_line = adapt(&second_model_row);
    let mismatched_evidence = [Some(known(&second_model_line))];
    assert_eq!(
        aggregate_bedrock_spend(std::slice::from_ref(&line), &mismatched_evidence),
        Err(BedrockSpendError::EvidenceScopeMismatch { row_number: 20 }),
    );

    let missing_evidence = [None];
    let partial = aggregate_bedrock_spend(std::slice::from_ref(&line), &missing_evidence)
        .expect("missing model evidence remains a visible partial report");
    assert!(!partial.is_complete());
    assert!(partial.report().has_unknown_model());
    assert_eq!(
        partial.report().totals()[0].key().model(),
        BedrockModel::Unknown
    );
    assert_eq!(
        partial.report().totals()[0].spend(),
        Money::new(10_000_000_000, Currency::USD)
    );
    assert_eq!(partial.report().totals()[0].sources()[0].row_number(), 20);

    let recovered = aggregate_bedrock_spend(std::slice::from_ref(&line), &valid_evidence)
        .expect("a subsequent valid input recovers without stale partial state");
    assert_eq!(recovered, accepted);

    let missing_row = row(21, "2.25", "Amazon Bedrock", "123456789012", None);

    let lines = [adapt(&known_row), adapt(&missing_row)];
    let next_accepted =
        aggregate_bedrock_spend(std::slice::from_ref(&lines[0]), &[Some(known(&lines[0]))])
            .expect("known model observations produce a complete result");
    assert!(next_accepted.is_complete());
    assert!(!next_accepted.report().has_unknown_model());
    assert_eq!(
        next_accepted.report().totals()[0].spend(),
        Money::new(10_000_000_000, Currency::USD)
    );

    let partial_evidence = [Some(known(&lines[0])), None];
    let next_partial = aggregate_bedrock_spend(&lines, &partial_evidence)
        .expect("missing model evidence remains a visible partial report");
    assert!(!next_partial.is_complete());
    assert!(next_partial.report().has_unknown_model());
    let unknown = next_partial
        .report()
        .totals()
        .iter()
        .find(|total| total.key().model() == BedrockModel::Unknown)
        .expect("missing model maps to the explicit unknown-model bucket");
    assert_eq!(unknown.spend(), Money::new(22_500_000_000, Currency::USD));
    assert_eq!(unknown.source_count(), 1);
    assert_eq!(unknown.sources()[0].row_number(), 21);

    let known_total = next_partial
        .report()
        .totals()
        .iter()
        .find(|total| total.key().model() == BedrockModel::Known("anthropic.claude-3-haiku"))
        .expect("known model spend remains in the partial report");
    assert_eq!(
        known_total.spend(),
        Money::new(10_000_000_000, Currency::USD)
    );
    assert_eq!(known_total.source_count(), 1);
    assert_eq!(known_total.sources()[0].row_number(), 20);
}

#[test]
fn model_identifiers_must_be_observed_in_valid_cur_dimensions() {
    let without_model = row(43, "1.00", "Amazon Bedrock", "123456789012", None);
    for resource_id in [
        "invented-model",
        "anthropic..claude",
        "anthropic.claude!",
        "arn:aws:bedrock:us-west-2::foundation-model/anthropic.claude-3-haiku",
        "arn:aws:bedrock:us-east-1:123456789012:foundation-model/anthropic.claude-3-haiku",
        "arn:aws:bedrock:us-east-1::inference-profile/anthropic.claude-3-haiku",
    ] {
        let invalid_row = row(
            43,
            "1.00",
            "Amazon Bedrock",
            "123456789012",
            Some(resource_id),
        );
        let invalid_line = adapt(&invalid_row);
        assert_eq!(
            BedrockModelEvidence::for_line(&invalid_line),
            Err(BedrockSpendError::InvalidModelId { row_number: 43 }),
        );
    }

    let arn_row = row(
        43,
        "1.00",
        "Amazon Bedrock",
        "123456789012",
        Some("arn:aws:bedrock:us-east-1::foundation-model/anthropic.claude-3-haiku"),
    );
    let arn_line = adapt(&arn_row);
    assert_eq!(
        BedrockModelEvidence::for_line(&arn_line).map(BedrockModelEvidence::model_id),
        Ok("anthropic.claude-3-haiku"),
    );
    let line_without_model = adapt(&without_model);
    assert_eq!(
        BedrockModelEvidence::for_line(&line_without_model),
        Err(BedrockSpendError::InvalidModelId { row_number: 43 }),
    );
    let with_model = row(
        43,
        "1.00",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    let line_with_model = adapt(&with_model);
    let evidence = BedrockModelEvidence::for_line(&line_with_model)
        .expect("model identifier is sourced from the CUR resource ID");
    assert_eq!(evidence.model_id(), "anthropic.claude-3-haiku");

    let mut product_row = row(43, "1.00", "Amazon Bedrock", "123456789012", None);
    product_row.bedrock_model = Some("anthropic.claude-3-haiku");
    let product_line = adapt(&product_row);
    assert_eq!(
        BedrockModelEvidence::for_line(&product_line).map(BedrockModelEvidence::model_id),
        Ok("anthropic.claude-3-haiku")
    );

    let mut conflicting_row = row(
        43,
        "1.00",
        "Amazon Bedrock",
        "123456789012",
        Some("amazon.titan-text-express-v1"),
    );
    conflicting_row.bedrock_model = Some("anthropic.claude-3-haiku");
    let conflicting_line = adapt(&conflicting_row);
    assert_eq!(
        BedrockModelEvidence::for_line(&conflicting_line),
        Err(BedrockSpendError::InvalidModelId { row_number: 43 })
    );
}

#[test]
fn signed_credits_accumulate_spend_without_inventing_usage() {
    let mut usage_row = row(
        45,
        "1.00",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    usage_row.usage_amount = Some("100");
    let mut credit_row = row(
        46,
        "-0.25",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    credit_row.line_item_type = Some("Credit");
    credit_row.usage_amount = Some("-25");
    let lines = [adapt(&usage_row), adapt(&credit_row)];
    let evidence = [Some(known(&lines[0])), Some(known(&lines[1]))];

    let outcome = aggregate_bedrock_spend(&lines, &evidence)
        .expect("signed inference usage and credits remain reconciled");
    assert!(outcome.is_complete());
    assert_eq!(outcome.report().totals().len(), 1);
    let total = &outcome.report().totals()[0];
    assert_eq!(
        total.usage_amount(),
        DecimalScaled::from_scaled(1_000_000_000_000)
    );
    assert_eq!(total.spend(), Money::new(7_500_000_000, Currency::USD));
    assert_eq!(total.source_count(), 2);
    assert_eq!(
        total.sources()[0].usage_amount(),
        DecimalScaled::from_scaled(1_000_000_000_000)
    );
    assert_eq!(total.sources()[0].line_item_type(), "Usage");
    assert_eq!(
        total.sources()[0].amount(),
        Money::new(10_000_000_000, Currency::USD)
    );
    assert_eq!(
        total.sources()[1].usage_amount(),
        DecimalScaled::from_scaled(0)
    );
    assert_eq!(total.sources()[1].line_item_type(), "Credit");
    assert_eq!(
        total.sources()[1].amount(),
        Money::new(-2_500_000_000, Currency::USD)
    );
}

#[test]
fn aggregation_rejects_line_count_above_configured_limit() {
    let source_row = row(44, "1.00", "Amazon Bedrock", "123456789012", None);
    let line = adapt(&source_row);
    let lines = vec![line; MAX_CUR2_ROWS + 1];
    let evidence = vec![None; lines.len()];

    assert_eq!(
        aggregate_bedrock_spend(&lines, &evidence),
        Err(BedrockSpendError::TooManyLines),
    );
}

#[test]
fn unmatched_resource_stays_in_total_and_invalid_evidence_does_not_publish() {
    let source_row = row(
        30,
        "3.75",
        "Amazon Bedrock",
        "123456789012",
        Some("unmatched-resource"),
    );
    let line = adapt(&source_row);
    let accepted =
        aggregate_bedrock_spend(&[line], &[None]).expect("unmatched Bedrock line is retained");
    assert!(!accepted.is_complete());
    assert_eq!(accepted.report().totals().len(), 1);
    assert_eq!(
        accepted.report().totals()[0].key().resource_id(),
        Some("unmatched-resource")
    );
    assert_eq!(
        accepted.report().totals()[0].key().model(),
        BedrockModel::Unknown
    );
    assert_eq!(
        accepted.report().totals()[0].spend(),
        Money::new(37_500_000_000, Currency::USD)
    );

    let non_bedrock_row = row(31, "1.00", "AmazonS3", "123456789012", None);
    let non_bedrock = adapt(&non_bedrock_row);
    assert_eq!(
        BedrockModelEvidence::for_line(&non_bedrock),
        Err(BedrockSpendError::NotBedrockInferenceUsage { row_number: 31 }),
    );
    assert_eq!(
        BedrockModelEvidence::for_line(&line),
        Err(BedrockSpendError::InvalidModelId { row_number: 30 }),
    );
    assert_eq!(
        aggregate_bedrock_spend(&[line], &[]),
        Err(BedrockSpendError::EvidenceCountMismatch {
            lines: 1,
            evidence: 0
        }),
    );

    let mut mismatched_product_row = row(
        32,
        "2.00",
        "Amazon Bedrock",
        "123456789012",
        Some("anthropic.claude-3-haiku"),
    );
    mismatched_product_row.bedrock_model = Some("amazon.titan-text-express-v1");
    let mismatched_line = adapt_cur2_row(&mismatched_product_row)
        .expect("CUR adapter retains spend despite model disagreement");
    assert_eq!(
        BedrockModelEvidence::for_line(&mismatched_line),
        Err(BedrockSpendError::InvalidModelId { row_number: 32 }),
    );
    let mismatched = aggregate_bedrock_spend(&[mismatched_line], &[None])
        .expect("unverified spend remains visible");
    assert!(!mismatched.is_complete());
    assert_eq!(mismatched.report().totals().len(), 1);
    assert_eq!(
        mismatched.report().totals()[0].key().model(),
        BedrockModel::Unknown,
    );
    assert_eq!(
        mismatched.report().totals()[0].spend(),
        Money::new(20_000_000_000, Currency::USD),
    );
}

#[test]
fn same_model_signed_spend_cancels_unrepresentable_prefixes() {
    let positive = "10000000000000000000000000000.0000000000";
    let negative = "-10000000000000000000000000000.0000000000";
    for amounts in [
        [positive, positive, negative, negative],
        [negative, negative, positive, positive],
    ] {
        let rows = amounts.map(|amount| {
            row(
                0,
                amount,
                "Amazon Bedrock",
                "123456789012",
                Some("anthropic.claude-3-haiku"),
            )
        });
        let inner_rows = rows
            .into_iter()
            .enumerate()
            .map(|(i, mut row)| {
                row.row_number = i + 1;
                if row.amount.is_some_and(|amount| amount.starts_with('-')) {
                    row.line_item_type = Some("Credit");
                    row.usage_amount = Some("-25");
                }
                row
            })
            .collect::<Vec<_>>();
        let lines = inner_rows.iter().map(adapt).collect::<Vec<_>>();
        let evidence = lines
            .iter()
            .map(|line| Some(known(line)))
            .collect::<Vec<_>>();
        let outcome = aggregate_bedrock_spend(&lines, &evidence)
            .expect("exactly cancelled spend remains representable");
        assert!(outcome.is_complete());
        assert_eq!(outcome.report().totals().len(), 1);
        let total = &outcome.report().totals()[0];
        assert_eq!(total.spend(), Money::new(0, Currency::USD));
        assert_eq!(
            total.usage_amount(),
            DecimalScaled::from_scaled(2_000_000_000_000)
        );
        assert_eq!(total.source_count(), 4);
        let first = row(
            1,
            positive,
            "Amazon Bedrock",
            "123456789012",
            Some("anthropic.claude-3-haiku"),
        );
        let second = row(
            2,
            positive,
            "Amazon Bedrock",
            "123456789012",
            Some("anthropic.claude-3-haiku"),
        );
        let overflow_lines = [adapt(&first), adapt(&second)];
        let overflow_evidence = [
            Some(known(&overflow_lines[0])),
            Some(known(&overflow_lines[1])),
        ];
        assert!(matches!(
            aggregate_bedrock_spend(&overflow_lines, &overflow_evidence),
            Err(BedrockSpendError::Spend {
                source: inventory_assessment::prices::p01::PriceError::Overflow,
                ..
            })
        ));
    }
}
