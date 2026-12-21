#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wml02.rs"]
mod wml02;

use vstd::prelude::*;
use wml02::*;

verus! {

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
        lookback_hours: Some(744),
        retention_guard: false,
    }
}

spec fn notebook_evidence(spend: i128, usage: Option<i128>) -> MlEvidence {
    MlEvidence { kind: MlKind::SageMakerNotebook, ..bedrock_evidence(spend, usage) }
}

/// Deployed Bedrock example: provisioned throughput commitment with proven
/// spend 50,000,000 micros and zero observed usage over the 744h lookback =>
/// Priced(50,000,000), the unused-throughput ID only.
fn witness_bedrock_priced() {
    proof {
        reveal(bedrock_evidence);
    }
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        bedrock_evidence(50_000_000, Some(0)),
        100,
    ) == Classification::Priced { monthly_savings: 50_000_000 });
}

/// Deployed notebook example: inactive SageMaker notebook with proven spend
/// 12,340,000 micros and zero observed usage => Priced(12,340,000), the
/// inactive-notebook ID only.
fn witness_notebook_priced() {
    proof {
        reveal(bedrock_evidence);
        reveal(notebook_evidence);
    }
    assert(classify_spec(CheckId::InactiveNotebook, notebook_evidence(12_340_000, Some(0)), 100)
        == Classification::Priced { monthly_savings: 12_340_000 });
}

/// ID isolation: a notebook is NotEligible for the Bedrock check and a
/// provisioned throughput resource is NotEligible for the notebook check.
fn witness_id_isolation() {
    proof {
        reveal(bedrock_evidence);
        reveal(notebook_evidence);
    }
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        notebook_evidence(12_340_000, Some(0)),
        100,
    ) == Classification::NotEligible);
    assert(classify_spec(CheckId::InactiveNotebook, bedrock_evidence(50_000_000, Some(0)), 100)
        == Classification::NotEligible);
}

/// Removing the usage observation makes the check NotAssessed — unknown is
/// never zero and never a savings claim.
fn witness_missing_usage_not_assessed() {
    proof {
        reveal(bedrock_evidence);
    }
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        bedrock_evidence(50_000_000, None),
        100,
    ) == Classification::NotAssessed(NotAssessedReason::MissingUsageObservation));
}

/// Removing the observation interval is NotAssessed with MissingLookback.
fn witness_missing_lookback_not_assessed() {
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
            committed_spend_usd_micros: Some(50_000_000),
            observed_usage_events: Some(0),
            lookback_hours: None,
            retention_guard: false,
        },
        100,
    ) == Classification::NotAssessed(NotAssessedReason::MissingLookback));
}

fn witness_zero_lookback_not_assessed() {
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
            committed_spend_usd_micros: Some(50_000_000),
            observed_usage_events: Some(0),
            lookback_hours: Some(0),
            retention_guard: false,
        },
        100,
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

/// Removing the proven committed spend is NotAssessed with
/// MissingCommittedSpend — no billing claim from a hygiene flag.
fn witness_missing_spend_not_assessed() {
    assert(classify_spec(
        CheckId::InactiveNotebook,
        MlEvidence {
            kind: MlKind::SageMakerNotebook,
            deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
            committed_spend_usd_micros: None,
            observed_usage_events: Some(0),
            lookback_hours: Some(744),
            retention_guard: false,
        },
        100,
    ) == Classification::NotAssessed(NotAssessedReason::MissingCommittedSpend));
}

/// Removing the deployed identity is NotAssessed with MissingDeployedIdentity.
fn witness_missing_identity_not_assessed() {
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            deployed_resource_digest: None,
            committed_spend_usd_micros: Some(50_000_000),
            observed_usage_events: Some(0),
            lookback_hours: Some(744),
            retention_guard: false,
        },
        100,
    ) == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity));
}

/// Active counterexample: a notebook with proven usage does not match the
/// inactive-notebook check — no waste finding for a demonstrably active
/// resource, and no stale or invented savings.
fn witness_active_counterexample_not_eligible() {
    proof {
        reveal(bedrock_evidence);
        reveal(notebook_evidence);
    }
    assert(classify_spec(CheckId::InactiveNotebook, notebook_evidence(12_340_000, Some(42)), 100)
        == Classification::NotEligible);
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        bedrock_evidence(50_000_000, Some(1)),
        100,
    ) == Classification::NotEligible);
}

/// Retention/protection blocks cleanup guidance even with full evidence.
fn witness_retention_guard_blocks_guidance() {
    assert(classify_spec(
        CheckId::UnusedProvisionedBedrockThroughput,
        MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            deployed_resource_digest: Some(DEPLOYED_DIGEST_7),
            committed_spend_usd_micros: Some(50_000_000),
            observed_usage_events: Some(0),
            lookback_hours: Some(744),
            retention_guard: true,
        },
        100,
    ) == Classification::NotAssessed(NotAssessedReason::RetentionProtected));
}

/// Core either-side invariant, proven symbolically for every delta/threshold
/// pair: Priced iff delta > 0 and delta >= threshold, savings == delta;
/// BelowThreshold otherwise.
proof fn witness_threshold_either_side_symbolic(delta: i128, threshold: i128)
    ensures
        either_side_spec(delta, threshold),
{
    assert(either_side_spec(delta, threshold));
}

/// Boundary exactness on concrete values: == flags, one below does not.
fn witness_threshold_boundary() {
    assert(threshold_classification_spec(100, 100) == Classification::Priced {
        monthly_savings: 100,
    });
    assert(threshold_classification_spec(99, 100) == Classification::BelowThreshold { delta: 99 });
    assert(threshold_classification_spec(101, 100) == Classification::Priced {
        monthly_savings: 101,
    });
}

/// A non-positive threshold never turns a zero delta into a savings claim.
fn witness_zero_delta_zero_threshold() {
    assert(threshold_classification_spec(0, 0) == Classification::BelowThreshold { delta: 0 });
    assert(threshold_classification_spec(-5i128, -10i128) == Classification::BelowThreshold {
        delta: -5i128,
    });
}

/// A priced result always equals the proven committed spend, so the priced
/// component is a proven quantity joined from the bill, never a rate guess.
proof fn priced_equals_proven_spend(e: MlEvidence, threshold: i128)
    requires
        classify_spec(CheckId::UnusedProvisionedBedrockThroughput, e, threshold) == (
        Classification::Priced { monthly_savings: e.committed_spend_usd_micros.unwrap_or(0) }),
    ensures
        e.committed_spend_usd_micros.is_some(),
        e.committed_spend_usd_micros.unwrap_or(0) > 0,
        e.committed_spend_usd_micros.unwrap_or(0) >= threshold,
        e.observed_usage_events == Some(0),
{
    reveal_with_fuel(classify_spec, 1);
    reveal_with_fuel(threshold_classification_spec, 1);
    reveal_with_fuel(unused_delta_spec, 1);
    reveal(quantities_valid_spec);
    reveal(opt_nonneg_spec);
}

/// The real consumer quantity contract links classifier output, evidence,
/// the immutable finding amount and independently established monthly evidence.
/// Adverse and repeated observations cannot reuse a prior price; recovery
/// requires a new valid evidence quantity. Lookback spend is never scaled.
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
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        end,
        rate,
        spend,
        DEPLOYED_DIGEST_7,
        source_row_number,
        source_row_digest,
    )
}

spec fn monthly_witness(spend: i128, rate: i128) -> consumer::MonthlyEvidence {
    monthly_witness_with_parts(
        DEPLOYED_DIGEST_7,
        spend,
        rate,
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        1,
        DEPLOYED_DIGEST_7,
    )
}

proof fn witness_consumer_adverse_rejection_and_recovery() {
    reveal(classify_spec);
    reveal(threshold_classification_spec);
    reveal(unused_delta_spec);
    reveal(quantities_valid_spec);
    reveal(opt_nonneg_spec);
    reveal(bedrock_evidence);
    reveal(notebook_evidence);
    reveal(consumer::priced_quantity_spec);
    reveal(consumer::finding_period_matches_spec);
    reveal(consumer::monthly_range_valid_spec);
    reveal(consumer::monthly_boundary_valid_spec);
    reveal(monthly_witness_with_parts);
    reveal(monthly_witness);

    consumer::MonthlyBoundary::from_parts_projections(2026, 1, 1, 0, 0, 0);
    consumer::MonthlyBoundary::from_parts_projections(2026, 2, 1, 0, 0, 0);
    consumer::MonthlyEvidence::from_parts_projections(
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
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        7,
        12_340_001,
        DEPLOYED_DIGEST_7,
        1,
        DEPLOYED_DIGEST_7,
    );
    consumer::MonthlyEvidence::from_parts_projections(
        DEPLOYED_DIGEST_8,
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
        DEPLOYED_DIGEST_7,
        2026,
        1,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        0,
        12_340_000,
        DEPLOYED_DIGEST_7,
        1,
        DEPLOYED_DIGEST_7,
    );
    consumer::MonthlyEvidence::from_parts_projections(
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

    let evidence = notebook_evidence(12_340_000, Some(0));
    let valid = classify_spec(CheckId::InactiveNotebook, evidence, 100);
    let monthly = monthly_witness(12_340_000, 12_340_000);
    assert(consumer::priced_quantity_spec(valid, evidence, 12_340_000, 202601, Some(monthly))
        == Some(12_340_000));
    assert(consumer::priced_quantity_spec(valid, evidence, 12_340_000, 202601, None) == None);

    // Monthly evidence is independent: a different true month amount and rate
    // are accepted rather than forced to equal lookback/finding spend.
    let distinct_monthly = monthly_witness(12_340_001, 7);
    assert(consumer::priced_quantity_spec(
        valid,
        evidence,
        12_340_000,
        202601,
        Some(distinct_monthly),
    ) == Some(12_340_001));

    let adverse_evidence = notebook_evidence(12_340_000, None);
    let adverse = classify_spec(CheckId::InactiveNotebook, adverse_evidence, 100);
    assert(consumer::priced_quantity_spec(
        adverse,
        adverse_evidence,
        12_340_000,
        202601,
        Some(monthly),
    ) == None);

    let recovered_evidence = notebook_evidence(12_340_000, Some(0));
    let recovered = classify_spec(CheckId::InactiveNotebook, recovered_evidence, 100);
    assert(consumer::priced_quantity_spec(
        recovered,
        recovered_evidence,
        12_340_000,
        202601,
        Some(monthly),
    ) == Some(12_340_000));

    let forged_quantity = classify_spec(CheckId::InactiveNotebook, evidence, 100);
    assert(consumer::priced_quantity_spec(forged_quantity, evidence, 1, 202601, Some(monthly))
        == None);

    let wrong_subject = monthly_witness_with_parts(
        DEPLOYED_DIGEST_8,
        12_340_000,
        12_340_000,
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        1,
        DEPLOYED_DIGEST_7,
    );
    assert(consumer::priced_quantity_spec(valid, evidence, 12_340_000, 202601, Some(wrong_subject))
        == None);

    let bad_range = monthly_witness_with_parts(
        DEPLOYED_DIGEST_7,
        12_340_000,
        12_340_000,
        consumer::MonthlyBoundary::from_parts_spec(2026, 1, 1, 0, 0, 0),
        1,
        DEPLOYED_DIGEST_7,
    );
    assert(consumer::priced_quantity_spec(valid, evidence, 12_340_000, 202601, Some(bad_range))
        == None);
    let zero_rate = monthly_witness(12_340_000, 0);
    assert(consumer::priced_quantity_spec(valid, evidence, 12_340_000, 202601, Some(zero_rate))
        == None);
    let no_source_row = monthly_witness_with_parts(
        DEPLOYED_DIGEST_7,
        12_340_000,
        12_340_000,
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        0,
        DEPLOYED_DIGEST_7,
    );
    let zero_source_digest = monthly_witness_with_parts(
        DEPLOYED_DIGEST_7,
        12_340_000,
        12_340_000,
        consumer::MonthlyBoundary::from_parts_spec(2026, 2, 1, 0, 0, 0),
        1,
        [0u8;32],
    );
    assert(consumer::priced_quantity_spec(valid, evidence, 12_340_000, 202602, Some(monthly))
        == None);
    assert(consumer::priced_quantity_spec(
        valid,
        evidence,
        12_340_000,
        202601,
        Some(zero_source_digest),
    ) == None);
    assert(consumer::priced_quantity_spec(valid, evidence, 12_340_000, 202601, Some(no_source_row))
        == None);
}

fn main() {
}

} // verus!
