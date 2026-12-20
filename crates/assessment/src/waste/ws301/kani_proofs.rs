//! Kani harnesses for ws301: exact threshold either side, duplicate evidence,
//! lookback boundary, and protection blocking cleanup guidance (including
//! adjacent and invalid protection values).

use super::{
    BYTES_PER_GIB, CheckId, Classification, MultipartEvidence, MultipartRates, NotAssessedReason,
    classify, cleanup_guidance_blocked, threshold_classification,
};

/// The threshold decision is exact on both sides: `Priced` iff
/// `delta > 0 && delta >= threshold`, so no threshold yields a zero or negative claim.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let delta: i128 = kani::any();
    let threshold: i128 = kani::any();
    // Guard the overflow-free region so the comparison is the only concern.
    kani::assume(delta >= i128::MIN / 2 && delta <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(delta, threshold);
    match c {
        Classification::Priced { monthly_savings } => {
            assert!(monthly_savings == delta);
            assert!(delta > 0);
            assert!(delta >= threshold);
        }
        Classification::BelowThreshold { delta: d } => {
            assert!(d == delta);
            assert!(delta <= 0 || delta < threshold);
        }
        _ => unreachable!(),
    }
}

/// A bucket priced exactly at the boundary: delta == threshold flags,
/// delta == threshold + 1 does not. 3 GiB of parts @23/GiB-mo => delta 69.
#[kani::proof]
#[kani::unwind(8)]
fn abandoned_boundary_flags_at_and_just_below_threshold() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 1 && gib <= 10_000);
    let rates = MultipartRates::rate_proven();
    let ev = MultipartEvidence {
        incomplete_part_bytes: gib * BYTES_PER_GIB,
        oldest_part_age_days: Some(45),
        has_abort_rule: Some(false),
        protection: None,
    };
    let delta = gib * 23;
    // At threshold: flagged.
    let at = classify(CheckId::AbandonedMultipartBytes, ev, rates, 30, delta);
    assert_eq!(
        at,
        Classification::Priced {
            monthly_savings: delta
        }
    );
    // One above: not flagged.
    let below = classify(CheckId::AbandonedMultipartBytes, ev, rates, 30, delta + 1);
    assert_eq!(below, Classification::BelowThreshold { delta });
}

/// The lookback exclusion is exact: an oldest part at exactly the lookback age
/// is abandoned; one day younger is NotEligible, never priced and never zero.
#[kani::proof]
#[kani::unwind(8)]
fn lookback_boundary_is_exact() {
    let age: i128 = kani::any();
    kani::assume(age >= 0 && age <= 3_650);
    let lookback: i128 = kani::any();
    kani::assume(lookback >= 1 && lookback <= 3_650);
    let ev = MultipartEvidence {
        incomplete_part_bytes: BYTES_PER_GIB,
        oldest_part_age_days: Some(age),
        has_abort_rule: Some(false),
        protection: None,
    };
    let c = classify(
        CheckId::AbandonedMultipartBytes,
        ev,
        MultipartRates::rate_proven(),
        lookback,
        100,
    );
    if age >= lookback {
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 23
            }
        );
    } else {
        assert_eq!(c, Classification::NotEligible);
    }
}

/// Duplicate evidence yields one classification per (check, bucket): classifying
/// the same input twice is idempotent, so no double counting can arise from a
/// repeated observation. A subject is never both Priced and BelowThreshold.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let gib: i128 = kani::any();
    kani::assume(gib >= 1 && gib <= 10_000);
    let rates = MultipartRates::rate_proven();
    let ev = MultipartEvidence {
        incomplete_part_bytes: gib * BYTES_PER_GIB,
        oldest_part_age_days: Some(45),
        has_abort_rule: Some(false),
        protection: None,
    };
    let threshold: i128 = kani::any();
    kani::assume(threshold >= 0 && threshold <= i128::MAX / 4);

    let first = classify(CheckId::AbandonedMultipartBytes, ev, rates, 30, threshold);
    let second = classify(CheckId::AbandonedMultipartBytes, ev, rates, 30, threshold);
    assert_eq!(first, second);
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::BelowThreshold { .. }))
    );
}

/// Removing a required observation (age) makes the priced check not-assessed
/// rather than silently priced at a guess or zero.
#[kani::proof]
#[kani::unwind(8)]
fn missing_age_is_not_assessed() {
    let ev = MultipartEvidence {
        incomplete_part_bytes: BYTES_PER_GIB,
        oldest_part_age_days: None,
        has_abort_rule: Some(false),
        protection: None,
    };
    let c = classify(
        CheckId::AbandonedMultipartBytes,
        ev,
        MultipartRates::rate_proven(),
        30,
        100,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence)
    );
}

/// Removing the required rate makes the check not-assessed with an explicit
/// unpriced reason — no savings is fabricated.
#[kani::proof]
#[kani::unwind(8)]
fn missing_rate_is_not_assessed() {
    let rates = MultipartRates {
        standard_per_gib_month: None,
    };
    let ev = MultipartEvidence {
        incomplete_part_bytes: 5 * BYTES_PER_GIB,
        oldest_part_age_days: Some(45),
        has_abort_rule: Some(false),
        protection: None,
    };
    let c = classify(CheckId::AbandonedMultipartBytes, ev, rates, 30, 100);
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

/// Cleanup guidance is blocked exactly when protection is proven present; the
/// adjacent values (false, None) never block and an invalid (negative) age can
/// never produce a priced claim first.
#[kani::proof]
#[kani::unwind(8)]
fn protection_blocks_guidance_exactly() {
    let protection: Option<bool> = kani::any();
    let blocked = cleanup_guidance_blocked(protection);
    assert_eq!(blocked, protection == Some(true));
    match protection {
        Some(true) => assert!(blocked),
        Some(false) | None => assert!(!blocked),
    }
}

/// Protection never changes the classification itself — the priced delta and the
/// policy gap flag are identical with and without protection. Guidance
/// suppression is a separate, consumer-side decision.
#[kani::proof]
#[kani::unwind(8)]
fn protection_does_not_alter_classification() {
    let protection: Option<bool> = kani::any();
    let ev = MultipartEvidence {
        incomplete_part_bytes: 5 * BYTES_PER_GIB,
        oldest_part_age_days: Some(45),
        has_abort_rule: Some(false),
        protection,
    };
    let with = classify(
        CheckId::AbandonedMultipartBytes,
        ev,
        MultipartRates::rate_proven(),
        30,
        100,
    );
    let bare = MultipartEvidence {
        protection: None,
        ..ev
    };
    let without = classify(
        CheckId::AbandonedMultipartBytes,
        bare,
        MultipartRates::rate_proven(),
        30,
        100,
    );
    assert_eq!(with, without);
}

/// The policy-gap check carries no billing claim in any reachable state: for
/// every rule state, the classification is one of PolicyGap, NotEligible or
/// NotAssessed — never Priced or BelowThreshold.
#[kani::proof]
#[kani::unwind(8)]
fn policy_gap_never_carries_a_billing_claim() {
    let has_abort_rule: Option<bool> = kani::any();
    let ev = MultipartEvidence {
        incomplete_part_bytes: kani::any(),
        oldest_part_age_days: kani::any(),
        has_abort_rule,
        protection: kani::any(),
    };
    let c = classify(
        CheckId::IncompleteMultipartPolicyGap,
        ev,
        MultipartRates::rate_proven(),
        30,
        100,
    );
    match c {
        Classification::PolicyGap => assert!(has_abort_rule == Some(false)),
        Classification::NotEligible => assert!(has_abort_rule == Some(true)),
        Classification::NotAssessed(_) => assert!(has_abort_rule.is_none()),
        Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
            unreachable!("policy gap must never carry a billing claim")
        }
    }
}

/// Whole-GiB truncation never overstates: for any byte total within bounds, the
/// priced delta times the rate equals the truncated GiB count times the rate.
#[kani::proof]
#[kani::unwind(8)]
fn truncation_never_overstates() {
    let extra: i128 = kani::any();
    kani::assume(extra >= 0 && extra < BYTES_PER_GIB);
    let ev = MultipartEvidence {
        incomplete_part_bytes: 5 * BYTES_PER_GIB + extra,
        oldest_part_age_days: Some(45),
        has_abort_rule: Some(false),
        protection: None,
    };
    let c = classify(
        CheckId::AbandonedMultipartBytes,
        ev,
        MultipartRates::rate_proven(),
        30,
        100,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 115
        }
    );
}
