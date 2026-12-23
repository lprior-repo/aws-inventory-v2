//! Kani harnesses for EC2 memory and accelerator classification.

use super::{
    CheckId, Classification, Exclusion, InstanceEvidence, InstanceKind, NotAssessedReason,
    ObservationEvidence, Wec202Config, classify,
};

fn memory_instance(peak: Option<i128>, exclusion: Option<Exclusion>) -> InstanceEvidence {
    InstanceEvidence {
        kind: InstanceKind::MemoryOptimized,
        provisioned_memory_gib: 128,
        observed_peak_memory_gib: peak,
        accelerator_count: 0,
        observed_peak_accelerator_pct: None,
        observation: ObservationEvidence {
            lookback_days: Some(30),
            required_min_days: 14,
        },
        monthly_cost_cents: Some(10_000),
        target_monthly_cost_cents: Some(2_000),
        resource_identity_digest: None,
        instance_type_digest: None,
        exclusion,
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn missing_memory_observation_fails_closed() {
    let result = classify(
        CheckId::OversizedMemory,
        memory_instance(None, None),
        Wec202Config::default(),
    );
    assert_eq!(
        result,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn protection_exclusion_blocks_pricing() {
    let result = classify(
        CheckId::OversizedMemory,
        memory_instance(Some(1), Some(Exclusion::Protection)),
        Wec202Config::default(),
    );
    assert_eq!(result, Classification::Excluded(Exclusion::Protection));
}

#[kani::proof]
#[kani::unwind(8)]
fn positive_savings_requires_threshold() {
    let delta: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume((-1_000_000..=1_000_000).contains(&delta));
    kani::assume((-1_000_000..=1_000_000).contains(&threshold));
    let result = super::threshold_classification(delta, threshold);
    match result {
        Classification::Priced { monthly_savings } => {
            assert_eq!(monthly_savings, delta);
            assert!(delta > 0 && delta >= threshold);
        }
        Classification::BelowThreshold { delta: observed } => {
            assert_eq!(observed, delta);
            assert!(delta <= 0 || delta < threshold);
        }
        _ => unreachable!(),
    }
}
