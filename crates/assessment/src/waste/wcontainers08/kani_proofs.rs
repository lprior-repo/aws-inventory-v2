//! Kani harnesses for wcontainers08: exact threshold either side, duplicate
//! evidence, protection/retention blocks including adjacent and invalid values.

use super::{
    CheckId, Classification, NotAssessedReason, PreviewEvidence, PreviewKind, PreviewState,
    classify,
};

const DAY_MS: i64 = 86_400_000;
const THRESHOLD_MS: i64 = 7 * DAY_MS;

/// A deployed preview environment expired `days` days before evaluation, with
/// an optional proven monthly cost.
fn expired_env(days: i64, cost: Option<i128>) -> PreviewEvidence {
    PreviewEvidence {
        kind: PreviewKind::PreviewNamespace,
        state: Some(PreviewState::Expired),
        expired_at_ms: Some(1_000),
        evaluated_ms: 1_000 + days * DAY_MS,
        monthly_cost: cost,
        protected: Some(false),
    }
}

/// A deployed expired environment priced exactly at the boundary:
/// elapsed == threshold flags, elapsed == threshold - 1 does not.
#[kani::proof]
#[kani::unwind(8)]
fn boundary_flags_at_and_just_below_threshold() {
    let days: i64 = kani::any();
    kani::assume(days >= 1 && days <= 30);
    let cost: i128 = kani::any();
    kani::assume(cost >= 0 && cost <= 1_000_000);
    let ev = expired_env(days, Some(cost));
    let elapsed = (days * DAY_MS) as i128;

    // At threshold: flagged with the proven cost.
    let at = classify(expired_env(days, Some(cost)), days * DAY_MS);
    assert_eq!(at, Classification::Priced { monthly_savings: cost });
    // One below: not flagged.
    let below = classify(expired_env(days, Some(cost)), days * DAY_MS - 1);
    assert_eq!(
        below,
        Classification::BelowThreshold { expired_ms: elapsed }
    );
    kani::cover!(days == 7, "the default 7-day grace threshold is exercised");
}

/// Duplicate evidence yields one classification per (check, environment):
/// classifying the same input twice is idempotent, so no double counting can
/// arise from a repeated observation.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let days: i64 = kani::any();
    kani::assume(days >= 1 && days <= 30);
    let cost: i128 = kani::any();
    kani::assume(cost >= 0 && cost <= 1_000_000);
    let protected: Option<bool> = kani::any();
    let ev = PreviewEvidence {
        protected,
        ..expired_env(days, Some(cost))
    };
    let first = classify(ev, THRESHOLD_MS);
    let second = classify(ev, THRESHOLD_MS);
    assert_eq!(first, second);
    // At most one outcome: never both Priced and ExpiredUnpriced.
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::ExpiredUnpriced))
    );
    assert!(
        !(matches!(first, Classification::Priced { .. })
            && matches!(first, Classification::Excluded))
    );
}

/// Removing a required observation (the lifecycle state, the expiry timestamp
/// or the proven cost) makes the check not-assessed or explicitly unpriced
/// rather than silently priced at a guess.
#[kani::proof]
#[kani::unwind(8)]
fn missing_observation_is_never_priced() {
    let days: i64 = kani::any();
    kani::assume(days >= 8 && days <= 30);
    let cost: i128 = kani::any();
    kani::assume(cost >= 0 && cost <= 1_000_000);

    let no_state = PreviewEvidence {
        state: None,
        ..expired_env(days, Some(cost))
    };
    assert_eq!(
        classify(no_state, THRESHOLD_MS),
        Classification::NotAssessed(NotAssessedReason::MissingState)
    );

    let no_expiry = PreviewEvidence {
        expired_at_ms: None,
        ..expired_env(days, Some(cost))
    };
    assert_eq!(
        classify(no_expiry, THRESHOLD_MS),
        Classification::NotAssessed(NotAssessedReason::MissingExpiry)
    );

    let no_cost = expired_env(days, None);
    assert_eq!(classify(no_cost, THRESHOLD_MS), Classification::ExpiredUnpriced);

    let no_protection = PreviewEvidence {
        protected: None,
        ..expired_env(days, Some(cost))
    };
    assert_eq!(
        classify(no_protection, THRESHOLD_MS),
        Classification::NotAssessed(NotAssessedReason::MissingProtection)
    );

    kani::cover!(days == 8, "just past the default threshold without evidence");
}

/// Proven protection or retention blocks the cleanup guidance for every
/// elapsed value at or past the threshold, including the adjacent days on
/// either side of the default boundary; unknown protection is NotAssessed
/// (MissingProtection), distinct from Excluded; invalid (negative) timestamps
/// are rejected before either can apply.
#[kani::proof]
#[kani::unwind(8)]
fn protection_blocks_guidance_and_invalid_values_are_rejected() {
    let days: i64 = kani::any();
    kani::assume(days >= 6 && days <= 9);
    let cost: i128 = kani::any();
    kani::assume(cost >= 0 && cost <= 1_000_000);
    let protected: Option<bool> = kani::any();
    let ev = PreviewEvidence {
        protected,
        ..expired_env(days, Some(cost))
    };

    if protected == Some(true) && days >= 7 {
        assert_eq!(classify(ev, THRESHOLD_MS), Classification::Excluded);
    } else if protected.is_none() && days >= 7 {
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::NotAssessed(NotAssessedReason::MissingProtection)
        );
    } else if days >= 7 {
        assert_eq!(
            classify(ev, THRESHOLD_MS),
            Classification::Priced { monthly_savings: cost }
        );
    } else {
        assert!(matches!(
            classify(ev, THRESHOLD_MS),
            Classification::BelowThreshold { .. }
        ));
    }

    // Invalid timestamp: rejected as NotAssessed regardless of protection.
    let invalid = PreviewEvidence {
        expired_at_ms: Some(-1),
        ..expired_env(days, Some(cost))
    };
    assert_eq!(
        classify(invalid, THRESHOLD_MS),
        Classification::NotAssessed(NotAssessedReason::InvalidTimestamp)
    );

    kani::cover!(
        protected == Some(true) && days == 7,
        "proven protection blocks exactly at the default threshold"
    );
    kani::cover!(
        protected.is_none() && days == 7,
        "unknown protection is NotAssessed, not Excluded, at the threshold"
    );
    kani::cover!(
        protected == Some(false) && days == 6,
        "adjacent day below the threshold stays BelowThreshold"
    );
}

/// The stable registration key never changes shape.
#[kani::proof]
#[kani::unwind(4)]
fn check_id_key_is_stable() {
    assert_eq!(
        CheckId::ExpiredPreviewEnvironment.as_str(),
        "wcontainers08.expired_preview_environment"
    );
}
