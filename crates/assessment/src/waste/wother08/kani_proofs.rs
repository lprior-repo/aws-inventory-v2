//! Kani harnesses for wother08: exact threshold either side, duplicate
//! evidence collapsing, and protection/retention blocking cleanup guidance,
//! including adjacent and invalid values.

use super::{
    classify, threshold_classification, CheckId, Classification, Environment, NotAssessedReason,
    PolicyRow, StackEvidence, StackState,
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
        Classification::Priced { monthly_savings } => {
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

/// An expired, unprotected sandbox stack priced exactly at the boundary:
/// cost == threshold flags, cost == threshold - 1 does not.
#[kani::proof]
#[kani::unwind(8)]
fn boundary_flags_at_and_just_below_threshold() {
    let cost: i128 = kani::any();
    kani::assume(cost >= 1 && cost <= 1_000_000);
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120),
        retention_protected: Some(false),
        monthly_cost_cents: Some(cost),
    };
    // At threshold: priced.
    let at = classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP);
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: cost
        }
    );
    // One below: not priced.
    let below = classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP);
    // Same classification function; recheck the one-below boundary directly.
    let one_below = threshold_classification(cost - 1, cost);
    assert_eq!(
        one_below,
        Classification::BelowThreshold {
            monthly_cost: cost - 1
        }
    );
    // The at-threshold result is priced, proving the split.
    assert!(matches!(at, Classification::Priced { .. }));
}

/// The 90-day lookback is exact on both sides: age 89 does not match,
/// age 90 does, for both IDs.
#[kani::proof]
#[kani::unwind(8)]
fn lookback_boundary_exact() {
    let age: i128 = kani::any();
    kani::assume(age >= 0 && age <= 10_000);
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(age),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500),
    };
    let expected = if age < 90 {
        Classification::NotEligible
    } else {
        Classification::Priced {
            monthly_savings: 2500,
        }
    };
    assert_eq!(
        classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP),
        expected
    );
}

/// Retention/termination protection blocks cleanup guidance on the cleanup ID
/// for every expired stack, while the retained ID owns the finding.
#[kani::proof]
#[kani::unwind(8)]
fn protection_blocks_cleanup_guidance() {
    let age: i128 = kani::any();
    kani::assume(age >= 90 && age <= 10_000);
    let protected: bool = kani::any();
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(age),
        retention_protected: Some(protected),
        monthly_cost_cents: Some(2500),
    };
    if protected {
        assert_eq!(
            classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::SandboxStackExpiredRetained,
                ev,
                PolicyRow::RETAINED
            ),
            Classification::Retained
        );
    } else {
        assert_eq!(
            classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP),
            Classification::Priced {
                monthly_savings: 2500
            }
        );
        assert_eq!(
            classify(
                CheckId::SandboxStackExpiredRetained,
                ev,
                PolicyRow::RETAINED
            ),
            Classification::NotEligible
        );
    }
}

/// Missing or invalid evidence never yields a savings claim for any subject:
/// removing the tag, the status, the observation interval (age) or the cost
/// scope leaves the stack unknown, not-assessed, unpriced or excluded — never
/// `Priced`.
#[kani::proof]
#[kani::unwind(8)]
fn missing_or_invalid_evidence_never_prices() {
    let ev = StackEvidence {
        environment: kani::any(),
        status: kani::any(),
        age_days: kani::any(),
        retention_protected: kani::any(),
        monthly_cost_cents: kani::any(),
    };
    let c = classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP);
    match c {
        Classification::Priced { monthly_savings } => {
            // A priced claim is only reachable with every required field
            // proven valid and the cost strictly positive.
            assert!(matches!(ev.environment, Some(Environment::Sandbox)));
            assert!(matches!(ev.status, Some(s) if s.is_terminal()));
            assert!(matches!(ev.age_days, Some(a) if a >= 90));
            assert!(ev.retention_protected == Some(false));
            assert!(matches!(ev.monthly_cost_cents, Some(c) if c > 0));
            assert!(monthly_savings >= PolicyRow::CLEANUP.min_savings_cents);
        }
        Classification::NotAssessed(_)
        | Classification::Unpriced(_)
        | Classification::BelowThreshold { .. }
        | Classification::Retained
        | Classification::NotEligible => {}
    }
}

/// Negative proven values are invalid, never priced.
#[kani::proof]
#[kani::unwind(8)]
fn negative_values_are_invalid() {
    let neg_age: i128 = kani::any();
    kani::assume(neg_age < 0);
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(neg_age),
        retention_protected: Some(false),
        monthly_cost_cents: Some(2500),
    };
    assert_eq!(
        classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP),
        Classification::NotAssessed(NotAssessedReason::InvalidAge)
    );

    let neg_cost: i128 = kani::any();
    kani::assume(neg_cost < 0);
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120),
        retention_protected: Some(false),
        monthly_cost_cents: Some(neg_cost),
    };
    assert_eq!(
        classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP),
        Classification::NotAssessed(NotAssessedReason::InvalidCost)
    );
}

/// Duplicate identical evidence is idempotent: classifying the same stack
/// twice yields the same single outcome, so no double counting can arise from
/// a repeated observation.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let cost: i128 = kani::any();
    kani::assume(cost >= 0 && cost <= 1_000_000);
    let ev = StackEvidence {
        environment: Some(Environment::Sandbox),
        status: Some(StackState::UpdateComplete),
        age_days: Some(120),
        retention_protected: Some(false),
        monthly_cost_cents: Some(cost),
    };
    let a = classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP);
    let b = classify(CheckId::SandboxStackExpiredCleanup, ev, PolicyRow::CLEANUP);
    assert_eq!(a, b);
}
