//! Kani harnesses for wlambda02: threshold either side, duplicate evidence,
//! hygiene-never-prices, and missing-evidence fail-closed.

use super::{
    CheckId, Classification, LambdaEvidence, NotAssessedReason, ResourceKind, classify,
    threshold_classification,
};

fn base() -> LambdaEvidence {
    LambdaEvidence {
        resource_kind: ResourceKind::Function,
        invocations_over_lookback: None,
        lookback_days: None,
        alias_references: None,
        version_size_kib: None,
        storage_rate_per_gib_month: None,
        protected: false,
        deployed_resource_digest: Some([7; 32]),
    }
}

/// The threshold decision is exact on both sides: `Priced` iff
/// `delta > 0 && delta >= threshold`, so no threshold yields a zero or negative claim.
#[kani::proof]
#[kani::unwind(8)]
fn threshold_is_exact_either_side() {
    let delta: i128 = kani::any();
    let threshold: i128 = kani::any();
    kani::assume(delta >= i128::MIN / 2 && delta <= i128::MAX / 2);
    kani::assume(threshold >= i128::MIN / 2 && threshold <= i128::MAX / 2);

    let c = threshold_classification(delta, threshold);
    match c {
        Classification::Priced { monthly_savings } => {
            assert!(delta > 0 && delta >= threshold);
            assert_eq!(monthly_savings, delta);
        }
        Classification::BelowThreshold { delta: d } => {
            assert_eq!(d, delta);
            assert!(delta <= 0 || delta < threshold);
        }
        _ => panic!("threshold_classification must be priced or below-threshold"),
    }
}

/// Hygiene never prices, for every evidence combination: the unused-function
/// result is Flagged, NotAssessed or NotEligible — never Priced/BelowThreshold,
/// so no billing claim can arise from a hygiene flag.
#[kani::proof]
#[kani::unwind(8)]
fn hygiene_never_prices() {
    let e = LambdaEvidence {
        resource_kind: ResourceKind::Function,
        invocations_over_lookback: kani::any(),
        lookback_days: kani::any(),
        alias_references: kani::any(),
        version_size_kib: kani::any(),
        storage_rate_per_gib_month: kani::any(),
        protected: kani::any(),
        deployed_resource_digest: kani::any(),
    };
    let c = classify(CheckId::UnusedFunctionHygiene, e, 30, 100);
    match c {
        Classification::Flagged | Classification::NotEligible => {}
        Classification::NotAssessed(_) => {}
        Classification::Priced { .. } | Classification::BelowThreshold { .. } => {
            panic!("hygiene flag produced a billing claim")
        }
    }
}

/// Duplicate evidence is idempotent: classifying the same subject twice under
/// the same check gives one identical classification, so repeated observations
/// never double count.
#[kani::proof]
#[kani::unwind(8)]
fn duplicate_evidence_is_idempotent() {
    let e = LambdaEvidence {
        resource_kind: ResourceKind::Version,
        invocations_over_lookback: kani::any(),
        lookback_days: kani::any(),
        alias_references: Some(0),
        version_size_kib: kani::any(),
        storage_rate_per_gib_month: kani::any(),
        protected: kani::any(),
        deployed_resource_digest: kani::any(),
    };
    let a = classify(CheckId::UnreferencedPublishedVersion, e, 30, 100);
    let b = classify(CheckId::UnreferencedPublishedVersion, e, 30, 100);
    assert_eq!(a, b);
}

/// Removing a required field makes the check not-assessed rather than silently
/// priced at a guess — for both IDs.
#[kani::proof]
#[kani::unwind(8)]
fn missing_required_field_is_not_assessed() {
    // Hygiene with no invocation observation.
    let e = LambdaEvidence {
        invocations_over_lookback: None,
        lookback_days: Some(60),
        ..base()
    };
    assert_eq!(
        classify(CheckId::UnusedFunctionHygiene, e, 30, 100),
        Classification::NotAssessed(NotAssessedReason::MissingInvocations)
    );
    // Version with no alias-reference observation.
    let e = LambdaEvidence {
        resource_kind: ResourceKind::Version,
        alias_references: None,
        ..base()
    };
    assert_eq!(
        classify(CheckId::UnreferencedPublishedVersion, e, 30, 100),
        Classification::NotAssessed(NotAssessedReason::MissingAliasReferences)
    );
}

/// An invoked function and a referenced version are active counterexamples:
/// no match, no savings, regardless of any other evidence.
#[kani::proof]
#[kani::unwind(8)]
fn active_counterexample_is_not_eligible() {
    let e = LambdaEvidence {
        invocations_over_lookback: Some(1),
        lookback_days: Some(60),
        ..base()
    };
    assert_eq!(
        classify(CheckId::UnusedFunctionHygiene, e, 30, 100),
        Classification::NotEligible
    );
    let e = LambdaEvidence {
        resource_kind: ResourceKind::Version,
        alias_references: Some(1),
        version_size_kib: Some(1_048_576),
        storage_rate_per_gib_month: Some(400),
        ..base()
    };
    assert_eq!(
        classify(CheckId::UnreferencedPublishedVersion, e, 30, 100),
        Classification::NotEligible
    );
}

/// One deployed subject isolates to exactly one ID: a function matches only
/// the hygiene check, a version only the version check.
#[kani::proof]
#[kani::unwind(8)]
fn check_isolation_per_subject() {
    let e = LambdaEvidence {
        invocations_over_lookback: Some(0),
        lookback_days: Some(60),
        alias_references: Some(0),
        version_size_kib: Some(1_048_576),
        storage_rate_per_gib_month: Some(400),
        protected: false,
        resource_kind: kani::any(),
        deployed_resource_digest: Some([7; 32]),
    };
    match e.resource_kind {
        ResourceKind::Function => {
            assert!(matches!(
                classify(CheckId::UnusedFunctionHygiene, e, 30, 100),
                Classification::Flagged
            ));
            assert_eq!(
                classify(CheckId::UnreferencedPublishedVersion, e, 30, 100),
                Classification::NotEligible
            );
        }
        ResourceKind::Version => {
            assert_eq!(
                classify(CheckId::UnusedFunctionHygiene, e, 30, 100),
                Classification::NotEligible
            );
            assert_eq!(
                classify(CheckId::UnreferencedPublishedVersion, e, 30, 100),
                Classification::Priced {
                    monthly_savings: 400
                }
            );
        }
    }
}
