#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wml02.rs"]
mod wml02;

use vstd::prelude::*;
use wml02::*;

verus! {

const LOOKBACK_HOURS: i128 = 30 * 24;

const DEPLOYED_DIGEST_7: [u8; 32] = [
    7u8,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
    7,
];

const DEPLOYED_DIGEST_8: [u8; 32] = [
    8u8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
    8,
];

spec fn bedrock_evidence(spend: i128, usage: Option<i128>) -> MlEvidence {
    MlEvidence {
        kind: MlKind::BedrockProvisionedThroughput,
        deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
        committed_spend_usd_micros: Some(spend),
        observed_usage_events: usage,
        usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
        usage_lookback_hours: Some(LOOKBACK_HOURS),
        usage_window_start: Some(1),
        usage_window_end: Some(721),
        spend_window_start: Some(1),
        spend_window_end: Some(721),
        lookback_hours: Some(LOOKBACK_HOURS),
        provisioned_unit_hours: Some(1),
        reserved_or_dr_capacity: Some(false),
        notebook_stopped: Some(true),
        attached_storage_resource_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_owner_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_byte_hours: Some(1),
        retention_guard: false,
    }
}

spec fn notebook_evidence(spend: i128, usage: Option<i128>) -> MlEvidence {
    MlEvidence {
        kind: MlKind::SageMakerNotebook,
        deployed_resource_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_resource_digest: Some(DEPLOYED_DIGEST_7),
        usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_8),
        ..bedrock_evidence(spend, usage)
    }
}

fn production_bedrock_evidence(spend: i128, usage: Option<i128>) -> (e: MlEvidence)
    ensures
        e == bedrock_evidence(spend, usage),
{
    MlEvidence {
        kind: MlKind::BedrockProvisionedThroughput,
        deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
        committed_spend_usd_micros: Some(spend),
        observed_usage_events: usage,
        usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
        usage_lookback_hours: Some(LOOKBACK_HOURS),
        usage_window_start: Some(1),
        usage_window_end: Some(721),
        spend_window_start: Some(1),
        spend_window_end: Some(721),
        lookback_hours: Some(LOOKBACK_HOURS),
        provisioned_unit_hours: Some(1),
        reserved_or_dr_capacity: Some(false),
        notebook_stopped: Some(true),
        attached_storage_resource_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_owner_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_byte_hours: Some(1),
        retention_guard: false,
    }
}

fn production_notebook_evidence(spend: i128, usage: Option<i128>) -> (e: MlEvidence)
    ensures
        e == notebook_evidence(spend, usage),
{
    MlEvidence {
        kind: MlKind::SageMakerNotebook,
        deployed_resource_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_resource_digest: Some(DEPLOYED_DIGEST_7),
        committed_spend_usd_micros: Some(spend),
        observed_usage_events: usage,
        usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_8),
        usage_lookback_hours: Some(LOOKBACK_HOURS),
        usage_window_start: Some(1),
        usage_window_end: Some(721),
        spend_window_start: Some(1),
        spend_window_end: Some(721),
        lookback_hours: Some(LOOKBACK_HOURS),
        provisioned_unit_hours: Some(1),
        reserved_or_dr_capacity: Some(false),
        notebook_stopped: Some(true),
        attached_storage_owner_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_byte_hours: Some(1),
        retention_guard: false,
    }
}

fn witness_bedrock_candidate_from_supplied_usage() {
    let evidence = production_bedrock_evidence(50_000_000, Some(0));
    let result = classify(CheckId::UnusedProvisionedBedrockThroughput, evidence);
    assert(classify_spec(CheckId::UnusedProvisionedBedrockThroughput, evidence) == result);
    assert(result == Classification::Candidate { lookback_spend_usd_micros: 50_000_000 });
    let unbound = MlEvidence {
        usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_8),
        ..evidence
    };
    let unbound_result = classify(CheckId::UnusedProvisionedBedrockThroughput, unbound);
    assert(unbound_result == Classification::NotAssessed(
        NotAssessedReason::MissingUsageObservation,
    ));
    let wrong_period = MlEvidence {
        spend_window_start: Some(2),
        spend_window_end: Some(722),
        lookback_hours: Some(LOOKBACK_HOURS),
        ..evidence
    };
    let wrong_period_result = classify(
        CheckId::UnusedProvisionedBedrockThroughput,
        wrong_period,
    );
    assert(wrong_period_result == Classification::NotAssessed(
        NotAssessedReason::MissingUsageObservation,
    ));
    let wrong_window = MlEvidence {
        usage_window_start: Some(2),
        usage_window_end: Some(722),
        ..evidence
    };
    let wrong_window_result = classify(CheckId::UnusedProvisionedBedrockThroughput, wrong_window);
    assert(classify_spec(CheckId::UnusedProvisionedBedrockThroughput, wrong_window)
        == wrong_window_result);
    assert(wrong_window_result == Classification::NotAssessed(
        NotAssessedReason::MissingUsageObservation,
    ));
    let incomplete_window = MlEvidence { usage_window_end: None, ..evidence };
    let incomplete_window_result = classify(CheckId::UnusedProvisionedBedrockThroughput, incomplete_window);
    assert(classify_spec(CheckId::UnusedProvisionedBedrockThroughput, incomplete_window)
        == incomplete_window_result);
    assert(incomplete_window_result == Classification::NotAssessed(
        NotAssessedReason::MissingUsageObservation,
    ));
    let shifted_window = MlEvidence {
        usage_window_start: Some(3),
        usage_window_end: Some(723),
        ..evidence
    };
    let shifted_result = classify(CheckId::UnusedProvisionedBedrockThroughput, shifted_window);
    assert(classify_spec(CheckId::UnusedProvisionedBedrockThroughput, shifted_window)
        == shifted_result);
    assert(shifted_result == Classification::NotAssessed(
        NotAssessedReason::MissingUsageObservation,
    ));
}

fn witness_notebook_candidate_from_supplied_usage() {
    let evidence = production_notebook_evidence(12_340_000, Some(0));
    let result = classify(CheckId::InactiveNotebook, evidence);
    assert(result == Classification::Candidate { lookback_spend_usd_micros: 12_340_000 });
}

fn witness_id_isolation() {
    let notebook = production_notebook_evidence(12_340_000, Some(0));
    let bedrock = production_bedrock_evidence(50_000_000, Some(0));
    let notebook_for_bedrock = classify(CheckId::UnusedProvisionedBedrockThroughput, notebook);
    assert(classify_spec(CheckId::UnusedProvisionedBedrockThroughput, notebook)
        == notebook_for_bedrock);
    assert(notebook_for_bedrock == Classification::NotEligible);
    let bedrock_for_notebook = classify(CheckId::InactiveNotebook, bedrock);
    assert(classify_spec(CheckId::InactiveNotebook, bedrock) == bedrock_for_notebook);
    assert(bedrock_for_notebook == Classification::NotEligible);
}

fn witness_missing_usage_not_assessed() {
    let evidence = production_bedrock_evidence(50_000_000, None);
    let result = classify(CheckId::UnusedProvisionedBedrockThroughput, evidence);
    assert(classify_spec(CheckId::UnusedProvisionedBedrockThroughput, evidence) == result);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingUsageObservation));

    let missing_usage_identity = MlEvidence {
        observed_usage_events: Some(0),
        usage_deployed_resource_digest: None,
        ..production_bedrock_evidence(50_000_000, Some(0))
    };
    let missing_identity_result = classify(
        CheckId::UnusedProvisionedBedrockThroughput,
        missing_usage_identity,
    );
    assert(classify_spec(CheckId::UnusedProvisionedBedrockThroughput, missing_usage_identity)
        == missing_identity_result);
    assert(missing_identity_result == Classification::NotAssessed(
        NotAssessedReason::MissingUsageObservation,
    ));
}

fn witness_missing_lookback_not_assessed() {
    let evidence = MlEvidence {
        kind: MlKind::BedrockProvisionedThroughput,
        deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
        committed_spend_usd_micros: Some(50_000_000),
        observed_usage_events: Some(0),
        usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
        usage_lookback_hours: None,
        usage_window_start: None,
        usage_window_end: None,
        spend_window_start: None,
        spend_window_end: None,
        lookback_hours: None,
        provisioned_unit_hours: None,
        reserved_or_dr_capacity: None,
        notebook_stopped: None,
        attached_storage_resource_digest: None,
        attached_storage_owner_digest: None,
        attached_storage_byte_hours: None,
        retention_guard: false,
    };
    let result = classify(CheckId::UnusedProvisionedBedrockThroughput, evidence);
    assert(classify_spec(CheckId::UnusedProvisionedBedrockThroughput, evidence) == result);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingLookback));
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
            committed_spend_usd_micros: Some(50_000_000),
            observed_usage_events: Some(0),
            usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
            usage_lookback_hours: None,
            usage_window_start: None,
            usage_window_end: None,
            spend_window_start: None,
            spend_window_end: None,
            lookback_hours: None,
            provisioned_unit_hours: None,
            reserved_or_dr_capacity: None,
            notebook_stopped: None,
            attached_storage_resource_digest: None,
            attached_storage_owner_digest: None,
            attached_storage_byte_hours: None,
            retention_guard: false,
        },
    ) == Classification::NotAssessed(NotAssessedReason::MissingLookback));
}

fn witness_zero_lookback_not_assessed() {
    let evidence = MlEvidence {
        kind: MlKind::BedrockProvisionedThroughput,
        deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
        committed_spend_usd_micros: Some(50_000_000),
        observed_usage_events: Some(0),
        usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
        usage_lookback_hours: Some(0),
        usage_window_start: Some(1),
        usage_window_end: Some(1),
        spend_window_start: Some(1),
        spend_window_end: Some(1),
        lookback_hours: Some(0),
        provisioned_unit_hours: None,
        reserved_or_dr_capacity: None,
        notebook_stopped: None,
        attached_storage_resource_digest: None,
        attached_storage_owner_digest: None,
        attached_storage_byte_hours: None,
        retention_guard: false,
    };
    let result = classify(CheckId::UnusedProvisionedBedrockThroughput, evidence);
    assert(classify_spec(CheckId::UnusedProvisionedBedrockThroughput, evidence) == result);
    assert(result == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
            committed_spend_usd_micros: Some(50_000_000),
            observed_usage_events: Some(0),
            usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
            usage_lookback_hours: Some(0),
            usage_window_start: Some(1),
            usage_window_end: Some(1),
            spend_window_start: Some(1),
            spend_window_end: Some(1),
            lookback_hours: Some(0),
            provisioned_unit_hours: None,
            reserved_or_dr_capacity: None,
            notebook_stopped: None,
            attached_storage_resource_digest: None,
            attached_storage_owner_digest: None,
            attached_storage_byte_hours: None,
            retention_guard: false,
        },
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

fn witness_missing_spend_not_assessed() {
    let evidence = MlEvidence {
        kind: MlKind::SageMakerNotebook,
        deployed_resource_digest: Some(DEPLOYED_DIGEST_8),
        committed_spend_usd_micros: None,
        observed_usage_events: Some(0),
        usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_8),
        usage_lookback_hours: Some(LOOKBACK_HOURS),
        usage_window_start: Some(1),
        usage_window_end: Some(721),
        spend_window_start: Some(1),
        spend_window_end: Some(721),
        lookback_hours: Some(LOOKBACK_HOURS),
        provisioned_unit_hours: Some(1),
        reserved_or_dr_capacity: Some(false),
        notebook_stopped: Some(true),
        attached_storage_resource_digest: Some(DEPLOYED_DIGEST_7),
        attached_storage_owner_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_byte_hours: Some(1),
        retention_guard: false,
    };
    let result = classify(CheckId::InactiveNotebook, evidence);
    assert(classify_spec(CheckId::InactiveNotebook, evidence) == result);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingCommittedSpend));
    assert(classify_spec(
        CheckId::InactiveNotebook,
        MlEvidence {
            kind: MlKind::SageMakerNotebook,
            deployed_resource_digest: Some(DEPLOYED_DIGEST_8),
            committed_spend_usd_micros: None,
            observed_usage_events: Some(0),
            usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_8),
            usage_lookback_hours: Some(LOOKBACK_HOURS),
            usage_window_start: Some(1),
            usage_window_end: Some(721),
            spend_window_start: Some(1),
            spend_window_end: Some(721),
            lookback_hours: Some(LOOKBACK_HOURS),
            provisioned_unit_hours: None,
            reserved_or_dr_capacity: None,
            notebook_stopped: None,
            attached_storage_resource_digest: None,
            attached_storage_owner_digest: None,
            attached_storage_byte_hours: None,
            retention_guard: false,
        },
    ) == Classification::NotAssessed(NotAssessedReason::MissingCommittedSpend));
}

fn witness_bedrock_synthetic_classification_fixture() {
    let evidence = MlEvidence {
        kind: MlKind::BedrockProvisionedThroughput,
        deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
        committed_spend_usd_micros: Some(50_000_000),
        observed_usage_events: Some(0),
        usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
        usage_lookback_hours: Some(LOOKBACK_HOURS),
        usage_window_start: Some(1),
        usage_window_end: Some(721),
        spend_window_start: Some(1),
        spend_window_end: Some(721),
        lookback_hours: Some(LOOKBACK_HOURS),
        provisioned_unit_hours: Some(1),
        reserved_or_dr_capacity: Some(false),
        notebook_stopped: Some(true),
        attached_storage_resource_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_owner_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_byte_hours: Some(1),
        retention_guard: false,
    };
    let result = classify(CheckId::UnusedProvisionedBedrockThroughput, evidence);
    assert(classify_spec(CheckId::UnusedProvisionedBedrockThroughput, evidence) == result);
    assert(result == Classification::Candidate { lookback_spend_usd_micros: 50_000_000 });
}

fn witness_notebook_synthetic_classification_fixture() {
    let evidence = MlEvidence {
        kind: MlKind::SageMakerNotebook,
        deployed_resource_digest: Some(DEPLOYED_DIGEST_8),
        committed_spend_usd_micros: Some(12_340_000),
        observed_usage_events: Some(0),
        usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_8),
        usage_lookback_hours: Some(LOOKBACK_HOURS),
        usage_window_start: Some(1),
        usage_window_end: Some(721),
        spend_window_start: Some(1),
        spend_window_end: Some(721),
        lookback_hours: Some(LOOKBACK_HOURS),
        provisioned_unit_hours: Some(1),
        reserved_or_dr_capacity: Some(false),
        notebook_stopped: Some(true),
        attached_storage_resource_digest: Some(DEPLOYED_DIGEST_7),
        attached_storage_owner_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_byte_hours: Some(1),
        retention_guard: false,
    };
    let result = classify(CheckId::InactiveNotebook, evidence);
    assert(classify_spec(CheckId::InactiveNotebook, evidence) == result);
    assert(result == Classification::Candidate { lookback_spend_usd_micros: 12_340_000 });
}

fn witness_missing_identity_not_assessed() {
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            deployed_resource_digest: None,
            committed_spend_usd_micros: Some(50_000_000),
            observed_usage_events: Some(0),
            usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
            usage_lookback_hours: Some(LOOKBACK_HOURS),
            usage_window_start: Some(1),
            usage_window_end: Some(721),
            spend_window_start: Some(1),
            spend_window_end: Some(721),
            lookback_hours: Some(LOOKBACK_HOURS),
            provisioned_unit_hours: None,
            reserved_or_dr_capacity: None,
            notebook_stopped: None,
            attached_storage_resource_digest: None,
            attached_storage_owner_digest: None,
            attached_storage_byte_hours: None,
            retention_guard: false,
        },
    ) == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
}

fn witness_active_counterexample_not_eligible() {
    let active_notebook_evidence = production_notebook_evidence(12_340_000, Some(42));
    let active_notebook = classify(CheckId::InactiveNotebook, active_notebook_evidence);
    assert(classify_spec(CheckId::InactiveNotebook, active_notebook_evidence)
        == active_notebook);
    assert(active_notebook == Classification::NotEligible);
    let active_bedrock_evidence = production_bedrock_evidence(50_000_000, Some(1));
    let active_bedrock = classify(CheckId::UnusedProvisionedBedrockThroughput, active_bedrock_evidence);
    assert(classify_spec(CheckId::UnusedProvisionedBedrockThroughput, active_bedrock_evidence)
        == active_bedrock);
    assert(active_bedrock == Classification::NotEligible);
    let recovered_notebook_evidence = production_notebook_evidence(12_340_000, Some(0));
    let recovered_notebook = classify(CheckId::InactiveNotebook, recovered_notebook_evidence);
    assert(classify_spec(CheckId::InactiveNotebook, recovered_notebook_evidence)
        == recovered_notebook);
    assert(recovered_notebook == Classification::Candidate {
        lookback_spend_usd_micros: 12_340_000,
    });
}

fn witness_retention_guard_blocks_guidance() {
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
            committed_spend_usd_micros: Some(50_000_000),
            observed_usage_events: Some(0),
            usage_deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
            usage_lookback_hours: Some(LOOKBACK_HOURS),
            usage_window_start: Some(1),
            usage_window_end: Some(721),
            spend_window_start: Some(1),
            spend_window_end: Some(721),
        lookback_hours: Some(LOOKBACK_HOURS),
        provisioned_unit_hours: Some(1),
        reserved_or_dr_capacity: Some(false),
        notebook_stopped: Some(true),
        attached_storage_resource_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_owner_digest: Some(DEPLOYED_DIGEST_8),
        attached_storage_byte_hours: Some(1),
        retention_guard: true,
        },
    ) == Classification::NotAssessed(NotAssessedReason::RetentionProtected));
}


fn witness_positive_spend_boundary() {
    let zero = positive_spend_classification(0);
    let negative = positive_spend_classification(-1i128);
    let positive = positive_spend_classification(1);
    assert(zero == Classification::BelowThreshold { delta: 0 });
    assert(negative == Classification::BelowThreshold { delta: -1i128 });
    assert(positive == Classification::Candidate { lookback_spend_usd_micros: 1 });
    assert(positive_spend_classification_spec(0) == zero);
    assert(positive_spend_classification_spec(-1i128) == negative);
    assert(positive_spend_classification_spec(1) == positive);
}

fn witness_zero_spend_is_not_a_candidate() {
    assert(positive_spend_classification_spec(0) == Classification::BelowThreshold { delta: 0 });
    let candidate = positive_spend_classification(0);
    assert(candidate == Classification::BelowThreshold { delta: 0 });
    assert(positive_spend_classification_spec(0) == candidate);
}

proof fn candidate_equals_supplied_spend(e: MlEvidence)
    requires
        classify_spec(CheckId::UnusedProvisionedBedrockThroughput, e) == (
        Classification::Candidate {
            lookback_spend_usd_micros: match e.committed_spend_usd_micros {
                Some(spend) => spend,
                None => 0,
            },
        }),
    ensures
        e.committed_spend_usd_micros.is_some(),
        match e.committed_spend_usd_micros {
            Some(spend) => spend > 0,
            None => false,
        },
        e.observed_usage_events == Some(0i128),
{
    reveal_with_fuel(classify_spec, 1);
    reveal_with_fuel(positive_spend_classification_spec, 1);
    reveal_with_fuel(unused_delta_spec, 1);
    reveal(quantities_valid_spec);
    reveal(opt_nonneg_spec);
}

spec fn monthly_witness_with_parts(
    digest: [u8; 32],
    spend: i128,
    rate: i128,
    end: consumer::MonthlyBoundary,
    source_row_number: usize,
    source_row_digest: [u8; 32],
) -> consumer::MonthlyEvidence {
    consumer::MonthlyEvidence::from_parts_spec(
        digest,
        digest,
        digest,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        end,
        rate,
        spend,
        digest,
        source_row_number,
        source_row_digest,
    )
}

spec fn monthly_witness(spend: i128, rate: i128) -> consumer::MonthlyEvidence {
    monthly_witness_with_parts(
        DEPLOYED_DIGEST_8,
        spend,
        rate,
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        1,
        DEPLOYED_DIGEST_8,
    )
}

fn witness_consumer_adverse_rejection_and_recovery() {
    let valid_evidence = production_notebook_evidence(12_340_000, Some(0));
    let valid_result = classify(CheckId::InactiveNotebook, valid_evidence);
    assert(valid_result == Classification::Candidate { lookback_spend_usd_micros: 12_340_000 });
    let adverse_quantity = consumer::candidate_quantity(
        valid_result,
        valid_evidence,
        12_340_000,
        202601,
        None,
    );
    assert(adverse_quantity == None::<i128>);
    let adverse_evidence = production_notebook_evidence(12_340_000, None);
    let adverse_result = classify(CheckId::InactiveNotebook, adverse_evidence);
    assert(adverse_result == Classification::NotAssessed(
        NotAssessedReason::MissingUsageObservation,
    ));
    let adverse_monthly = consumer::MonthlyEvidence {
        deployed_resource_digest: DEPLOYED_DIGEST_8,
        billed_resource_digest: DEPLOYED_DIGEST_8,
        billed_owner_digest: DEPLOYED_DIGEST_8,
        period_year: 2026,
        period_month: 1,
        range_start: consumer::MonthlyBoundary {
            year: 2026,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
        },
        range_end: consumer::MonthlyBoundary {
            year: 2026,
            month: 2,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
        },
        usage_rate_usd_micros: 12_340_000,
        monthly_spend_usd_micros: 12_340_000,
        source_checksum: DEPLOYED_DIGEST_8,
        source_row_number: 1,
        source_row_digest: DEPLOYED_DIGEST_8,
    };
    let adverse_quantity_with_monthly = consumer::candidate_quantity(
        adverse_result,
        adverse_evidence,
        12_340_000,
        202601,
        Some(adverse_monthly),
    );
    assert(adverse_quantity_with_monthly == None::<i128>);
    let recovered_evidence = production_notebook_evidence(12_340_000, Some(0));
    let recovered_result = classify(CheckId::InactiveNotebook, recovered_evidence);
    assert(recovered_result == Classification::Candidate { lookback_spend_usd_micros: 12_340_000 });
}

proof fn consumer_quantity_spec_adverse_rejection_and_recovery() {
    reveal(classify_spec);
    reveal(positive_spend_classification_spec);
    reveal(unused_delta_spec);
    reveal(quantities_valid_spec);
    reveal(opt_nonneg_spec);
    reveal(bedrock_evidence);
    reveal(notebook_evidence);
    reveal(consumer::finding_period_matches_spec);
    reveal(consumer::monthly_range_valid_spec);
    reveal(consumer::monthly_boundary_valid_spec);
    reveal(monthly_witness_with_parts);
    reveal(monthly_witness);

    consumer::MonthlyBoundary::from_parts_projections(2026, 1, 1, 0, 0, 0);
    consumer::MonthlyBoundary::from_parts_projections(2026, 2, 1, 0, 0, 0);
    reveal(monthly_witness_with_parts);
    reveal(monthly_witness);

    consumer::MonthlyBoundary::from_parts_projections(2026, 1, 1, 0, 0, 0);
    consumer::MonthlyBoundary::from_parts_projections(2026, 2, 1, 0, 0, 0);
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        12_340_000,
        12_340_000,
        DEPLOYED_DIGEST_8,
        1,
        DEPLOYED_DIGEST_8,
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        7,
        12_340_001,
        DEPLOYED_DIGEST_8,
        1,
        DEPLOYED_DIGEST_8,
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        12_340_000,
        12_340_000,
        DEPLOYED_DIGEST_8,
        0,
        DEPLOYED_DIGEST_8,
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        12_340_000,
        12_340_000,
        DEPLOYED_DIGEST_8,
        1,
        consumer::zero_digest_32_spec(),
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        12_340_000,
        12_340_000,
        DEPLOYED_DIGEST_8,
        1,
        DEPLOYED_DIGEST_8,
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        7,
        12_340_001,
        DEPLOYED_DIGEST_8,
        1,
        DEPLOYED_DIGEST_8,
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_7,
        DEPLOYED_DIGEST_7,
        DEPLOYED_DIGEST_7,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        12_340_000,
        12_340_000,
        DEPLOYED_DIGEST_7,
        1,
        DEPLOYED_DIGEST_7,
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_7,
        DEPLOYED_DIGEST_7,
        DEPLOYED_DIGEST_7,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        12_340_000,
        12_340_000,
        DEPLOYED_DIGEST_7,
        1,
        DEPLOYED_DIGEST_7,
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        0,
        12_340_000,
        DEPLOYED_DIGEST_8,
        1,
        DEPLOYED_DIGEST_8,
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        12_340_000,
        12_340_000,
        DEPLOYED_DIGEST_8,
        0,
        DEPLOYED_DIGEST_8,
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_7,
        DEPLOYED_DIGEST_7,
        DEPLOYED_DIGEST_7,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        12_340_000,
        12_340_000,
        DEPLOYED_DIGEST_7,
        1,
        consumer::zero_digest_32_spec(),
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_8,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        12_340_000,
        12_340_000,
        DEPLOYED_DIGEST_8,
        1,
        consumer::zero_digest_32_spec(),
    );

    let evidence = notebook_evidence(12_340_000, Some(0));
    let missing_usage_identity = MlEvidence { usage_deployed_resource_digest: None, ..evidence };
    assert(classify_spec(CheckId::InactiveNotebook, missing_usage_identity)
        == Classification::NotAssessed(NotAssessedReason::MissingUsageObservation));
    let valid = classify_spec(CheckId::InactiveNotebook, evidence);
    let monthly = consumer::MonthlyEvidence::from_parts_spec(
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_7,
        DEPLOYED_DIGEST_8,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        12_340_000,
        12_340_000,
        DEPLOYED_DIGEST_8,
        1,
        DEPLOYED_DIGEST_8,
    );
    let result = consumer::candidate_quantity_spec(
        valid,
        evidence,
        12_340_000,
        202601,
        Some(monthly),
    );
    assert(result == Some(12_340_000i128));
    let missing_monthly = consumer::candidate_quantity_spec(
        valid,
        evidence,
        12_340_000,
        202601,
        None,
    );
    assert(missing_monthly == None::<i128>);

    let distinct_monthly = monthly_witness_with_parts(
        DEPLOYED_DIGEST_8,
        12_340_001,
        7,
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        1,
        DEPLOYED_DIGEST_8,
    );
    assert(consumer::candidate_quantity_spec(
        valid,
        evidence,
        12_340_000,
        202601,
        Some(distinct_monthly),
    ) == None::<i128>);

    let adverse_evidence = notebook_evidence(12_340_000, None);
    let adverse = classify_spec(CheckId::InactiveNotebook, adverse_evidence);
    let rejected = consumer::candidate_quantity_spec(
        adverse,
        adverse_evidence,
        12_340_000,
        202601,
        Some(monthly),
    );
    assert(rejected == None::<i128>);

    let recovered_evidence = notebook_evidence(12_340_000, Some(0));
    let recovered = classify_spec(CheckId::InactiveNotebook, recovered_evidence);
    assert(consumer::candidate_quantity_spec(
        recovered,
        recovered_evidence,
        12_340_000,
        202601,
        Some(monthly),
    ) == Some(12_340_000i128));

    let forged_quantity = classify_spec(CheckId::InactiveNotebook, evidence);
    assert(consumer::candidate_quantity_spec(forged_quantity, evidence, 1, 202601, Some(monthly))
        == None::<i128>);

    let wrong_subject = monthly_witness_with_parts(
        DEPLOYED_DIGEST_7,
        12_340_000,
        12_340_000,
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        1,
        DEPLOYED_DIGEST_7,
    );
    assert(consumer::candidate_quantity_spec(
        valid,
        evidence,
        12_340_000,
        202601,
        Some(wrong_subject),
    ) == None::<i128>);

    let bad_range = monthly_witness_with_parts(
        DEPLOYED_DIGEST_7,
        12_340_000,
        12_340_000,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        1,
        DEPLOYED_DIGEST_7,
    );
    assert(consumer::candidate_quantity_spec(valid, evidence, 12_340_000, 202601, Some(bad_range))
        == None::<i128>);
    let zero_rate = consumer::MonthlyEvidence::from_parts_spec(
        DEPLOYED_DIGEST_8,
        DEPLOYED_DIGEST_7,
        DEPLOYED_DIGEST_8,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        0,
        12_340_000,
        DEPLOYED_DIGEST_8,
        1,
        DEPLOYED_DIGEST_8,
    );
    assert(consumer::candidate_quantity_spec(valid, evidence, 12_340_000, 202601, Some(zero_rate))
        == Some(12_340_000i128));
    let no_source_row = monthly_witness_with_parts(
        DEPLOYED_DIGEST_8,
        12_340_000,
        12_340_000,
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        0,
        DEPLOYED_DIGEST_8,
    );
    let zero_source_digest = monthly_witness_with_parts(
        DEPLOYED_DIGEST_7,
        12_340_000,
        12_340_000,
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        1,
        consumer::zero_digest_32_spec(),
    );
    assert(consumer::candidate_quantity_spec(valid, evidence, 12_340_000, 202602, Some(monthly))
        == None::<i128>);
    assert(consumer::candidate_quantity_spec(
        valid,
        evidence,
        12_340_000,
        202601,
        Some(zero_source_digest),
    ) == None::<i128>);
    assert(consumer::candidate_quantity_spec(
        valid,
        evidence,
        12_340_000,
        202601,
        Some(no_source_row),
    ) == None::<i128>);
}

fn production_notebook_billing_row_contracts() {
    assert(wml02::consumer::notebook_billing_row_matches_spec(
        true, true, true, true, true, true, true,
    ));
    assert(!wml02::consumer::notebook_billing_row_matches_spec(
        false, true, true, true, true, true, true,
    ));
    assert(!wml02::consumer::notebook_billing_row_matches_spec(
        true, false, true, true, true, true, true,
    ));
    assert(!wml02::consumer::notebook_billing_row_matches_spec(
        true, true, false, true, true, true, true,
    ));
    assert(!wml02::consumer::notebook_billing_row_matches_spec(
        true, true, true, false, true, true, true,
    ));
    assert(!wml02::consumer::notebook_billing_row_matches_spec(
        true, true, true, true, false, true, true,
    ));
    assert(!wml02::consumer::notebook_billing_row_matches_spec(
        true, true, true, true, true, false, true,
    ));
    assert(!wml02::consumer::notebook_billing_row_matches_spec(
        true, true, true, true, true, true, false,
    ));
    assert(wml02::consumer::notebook_usage_encoding_matches_spec(true, true, true));
    assert(wml02::consumer::notebook_usage_encoding_matches_spec(true, false, false));
    assert(!wml02::consumer::notebook_usage_encoding_matches_spec(false, false, false));
    assert(!wml02::consumer::notebook_usage_encoding_matches_spec(true, true, false));
}

fn main() {
}

}
