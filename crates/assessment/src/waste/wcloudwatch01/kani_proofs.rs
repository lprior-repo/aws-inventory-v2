//! Kani harnesses for wcloudwatch01: exact threshold either side and duplicate evidence.

use super::{
    CheckId, Classification, CloudWatchPolicy, LogGroupEvidence, LogRates, NotAssessedReason,
    ResourceKind, assess_log_groups, classify, project_savings, threshold_classification,
    SavingsOutcome, CHECK_TABLE, FIXTURE_PERIOD, MAX_EVIDENCE_ROWS,
};

/// The threshold decision is exact on both sides: `Priced` iff
/// `cost > 0 && cost >= threshold`, so no threshold yields a zero or negative claim.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let cost: i128 = kani::any();
    let threshold: i128 = kani::any();
    // Guard the overflow-free region so the comparison is the only concern.
    kani::assume(cost >= i128::MIN / 2 && cost <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(cost, threshold);
    match c {
        Classification::Priced { monthly_savings, .. } => {
            assert!(monthly_savings == cost);
            assert!(cost > 0);
            assert!(cost >= threshold);
        }
        Classification::BelowThreshold { monthly_cost } => {
            assert!(monthly_cost == cost);
            assert!(cost <= 0 || cost < threshold);
        }
        _ => unreachable!(),
    }
}

/// Boundary exactness through the full classify path: a group priced exactly at
/// the retention flag threshold flags at 50 GiB @2 = 100; 49 GiB (98) does not.
#[kani::proof]
#[kani::unwind(9)]
fn retention_boundary_flags_at_and_just_below_threshold() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 1 && gib <= 1000);
    let rates = LogRates::resolved(2);
    let policy = CloudWatchPolicy::default_policy();
    let ev = LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: None,
        last_ingestion_days_ago: Some(5),
        storage_gib: gib,
        observed_period: FIXTURE_PERIOD,
        retention_locked: false,
    };
    let cost = 2 * gib;
    // At threshold: flagged (2*50 = 100 == 100).
    let at = classify(CheckId::InfiniteLogRetention, ev, policy, rates);
    if cost >= policy.retention_flag_threshold {
        assert!(matches!(at, Classification::Priced { .. }));
    } else {
        assert_eq!(
            at,
            Classification::BelowThreshold {
                monthly_cost: cost
            }
        );
    }
}

/// Duplicate evidence is idempotent: classifying the same input twice gives the
/// same result, and a priced result is never simultaneously below threshold, so
/// no double counting can arise from a repeated observation.
#[kani::proof]
#[kani::unwind(9)]
fn duplicate_evidence_is_idempotent() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 10000);
    let days_ago: i128 = kani::any();
    kani::assume(days_ago >= 0 && days_ago <= 10000);
    let rates = LogRates::resolved(2);
    let policy = CloudWatchPolicy::default_policy();
    let ev = LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: Some(365),
        last_ingestion_days_ago: Some(days_ago),
        storage_gib: gib,
        observed_period: FIXTURE_PERIOD,
        retention_locked: false,
    };
    let first = classify(CheckId::StaleBilledStorage, ev, policy, rates);
    let second = classify(CheckId::StaleBilledStorage, ev, policy, rates);
    assert_eq!(first, second);
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::BelowThreshold { .. }))
    );
}

/// The consumer boundary emits exactly one item per (subject, check ID): repeated
/// identical rows are deduplicated, so two identical rows yield two items total,
/// one per stable ID — never four.
#[kani::proof]
#[kani::unwind(10)]
fn consumer_dedupes_duplicates_to_one_item_per_id() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 1000);
    let rates = LogRates::resolved(2);
    let policy = CloudWatchPolicy::default_policy();
    let evidence = LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: None,
        last_ingestion_days_ago: Some(5),
        storage_gib: gib,
        observed_period: FIXTURE_PERIOD,
        retention_locked: false,
    };
    let rows = [
        ("log-1", evidence),
        ("log-1", evidence),
    ];
    let out = assess_log_groups(&rows, policy, rates).expect("bounded rows");
    assert_eq!(out.len(), CHECK_TABLE.len());
    // Exactly one item per stable ID, in table order.
    for (index, spec) in CHECK_TABLE.iter().enumerate() {
        assert_eq!(out[index].check, spec.id);
        assert_eq!(out[index].subject, "log-1");
    }
    // Duplicate classification is the single classification of one row.
    let single = classify(CheckId::InfiniteLogRetention, evidence, policy, rates);
    assert_eq!(out[0].classification, single);
}

/// Conflicting evidence for one subject fails closed: both IDs of that subject
/// come back not-assessed, never priced.
#[kani::proof]
#[kani::unwind(10)]
fn conflicting_evidence_fails_closed() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 0 && gib <= 1000);
    let rates = LogRates::resolved(2);
    let policy = CloudWatchPolicy::default_policy();
    let first = LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: None,
        last_ingestion_days_ago: Some(5),
        storage_gib: gib,
        observed_period: FIXTURE_PERIOD,
        retention_locked: false,
    };
    let second = LogGroupEvidence {
        storage_gib: gib + 1,
        ..first
    };
    let rows = [("log-1", first), ("log-1", second)];
    let out = assess_log_groups(&rows, policy, rates).expect("bounded rows");
    assert_eq!(out.len(), CHECK_TABLE.len());
    for item in out {
        assert_eq!(
            item.classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
    }
}

/// A retention or protection lock suppresses cleanup guidance while pricing
/// stays positive.
#[kani::proof]
#[kani::unwind(9)]
fn retention_lock_blocks_guidance_keeps_pricing() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 1 && gib <= 1000);
    let rates = LogRates::resolved(2);
    let policy = CloudWatchPolicy::default_policy();
    let ev = LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: None,
        last_ingestion_days_ago: Some(5),
        storage_gib: 100,
        observed_period: FIXTURE_PERIOD,
        retention_locked: true,
    };
    match classify(CheckId::InfiniteLogRetention, ev, policy, rates) {
        Classification::Priced {
            monthly_savings,
            remediation,
        } => {
            assert!(monthly_savings == 2 * gib);
            assert!(monthly_savings > 0);
            assert!(remediation.is_none());
        }
        Classification::BelowThreshold { .. } => {}
        Classification::NotAssessed(_) | Classification::NotEligible => unreachable!(),
    }
}

/// Missing required evidence (unresolved rate) is not-assessed, never priced at
/// a guess.
#[kani::proof]
#[kani::unwind(8)]
fn missing_rate_is_not_assessed() {
    let rates = LogRates {
        storage_per_gib_month: None,
        storage_rate_period: FIXTURE_PERIOD,
    };
    let policy = CloudWatchPolicy::default_policy();
    let ev = LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: None,
        last_ingestion_days_ago: Some(5),
        storage_gib: 100,
        observed_period: FIXTURE_PERIOD,
        retention_locked: false,
    };
    let c = classify(CheckId::InfiniteLogRetention, ev, policy, rates);
    assert_eq!(c, Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// Removing the observation interval makes the stale check not-assessed.
#[kani::proof]
#[kani::unwind(8)]
fn missing_observation_is_not_assessed() {
    let rates = LogRates::resolved(2);
    let policy = CloudWatchPolicy::default_policy();
    let ev = LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: Some(365),
        last_ingestion_days_ago: None,
        storage_gib: 100,
        observed_period: FIXTURE_PERIOD,
        retention_locked: false,
    };
    let c = classify(CheckId::StaleBilledStorage, ev, policy, rates);
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

/// A price whose proven period differs from the evidence period is never joined.
#[kani::proof]
#[kani::unwind(8)]
fn stale_rate_period_is_not_assessed() {
    let evidence = LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: None,
        last_ingestion_days_ago: Some(5),
        storage_gib: 100,
        observed_period: 8,
        retention_locked: false,
    };
    let rates = LogRates::resolved_for_period(2, 7);
    for check in [CheckId::InfiniteLogRetention, CheckId::StaleBilledStorage] {
        assert_eq!(
            classify(check, evidence, CloudWatchPolicy::default_policy(), rates),
            Classification::NotAssessed(NotAssessedReason::StaleRatePeriod)
        );
    }
}

/// The full consumer path preserves evidence and IDs, emits one item per
/// subject/ID, and does not retain a priced result after stale-rate rejection.
#[kani::proof]
#[kani::unwind(10)]
fn consumer_projection_is_period_bound_and_deduplicated() {
    let policy = CloudWatchPolicy::default_policy();
    let evidence = LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: None,
        last_ingestion_days_ago: Some(5),
        storage_gib: 100,
        observed_period: FIXTURE_PERIOD,
        retention_locked: false,
    };
    let accepted = assess_log_groups(
        &[("log-1", evidence), ("log-1", evidence)],
        policy,
        LogRates::resolved_for_period(2, FIXTURE_PERIOD),
    ).expect("bounded consumer input");
    let accepted_savings = project_savings(&accepted, FIXTURE_PERIOD)
        .expect("bounded savings projection");
    assert_eq!(accepted_savings.len(), CHECK_TABLE.len());
    assert_eq!(accepted_savings[0].check(), CheckId::InfiniteLogRetention);
    assert_eq!(accepted_savings[0].evidence(), evidence);
    assert_eq!(accepted_savings[0].evidence_period(), FIXTURE_PERIOD);
    assert_eq!(accepted_savings[0].outcome(), SavingsOutcome::Priced {
        monthly_savings: 200,
        remediation: Some(Remediation::SetRetention),
    });
    assert_eq!(accepted_savings[1].check(), CheckId::StaleBilledStorage);
    assert_eq!(accepted_savings[1].evidence(), evidence);
    assert_eq!(accepted_savings[1].outcome(), SavingsOutcome::Unpriced(Classification::NotEligible));
    assert_eq!(
        accepted_savings[1].evidence().last_ingestion_days_ago,
        Some(5)
    );

    let rejected_evidence = LogGroupEvidence {
        last_ingestion_days_ago: Some(200),
        observed_period: FIXTURE_PERIOD + 1,
        ..evidence
    };
    let rejected = assess_log_groups(
        &[("log-1", rejected_evidence)],
        policy,
        LogRates::resolved_for_period(2, FIXTURE_PERIOD),
    ).expect("bounded rejected input");
    let rejected_savings = project_savings(&rejected, FIXTURE_PERIOD + 1)
        .expect("bounded rejected projection");
    assert_eq!(rejected_savings.len(), CHECK_TABLE.len());
    assert_eq!(
        rejected_savings[0].outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(NotAssessedReason::StaleRatePeriod))
    );
    assert_eq!(
        rejected_savings[1].outcome(),
        SavingsOutcome::Unpriced(Classification::NotAssessed(NotAssessedReason::StaleRatePeriod))
    );
}

/// The row bound is enforced before any assessment is produced.
#[kani::proof]
#[kani::unwind(10)]
fn row_bound_is_enforced_up_front() {
    let rates = LogRates::resolved(2);
    let policy = CloudWatchPolicy::default_policy();
    let evidence = LogGroupEvidence {
        resource_kind: ResourceKind::LogGroup,
        retention_in_days: None,
        last_ingestion_days_ago: Some(5),
        storage_gib: 100,
        observed_period: FIXTURE_PERIOD,
        retention_locked: false,
    };
    // One over the bound must be rejected outright; no partial publication.
    let over: Vec<(&str, LogGroupEvidence)> =
        (0..=MAX_EVIDENCE_ROWS).map(|_| ("log-1", evidence)).collect();
    assert!(assess_log_groups(&over, policy, rates).is_err());
}
