//! Kani harnesses for abandoned S3 multipart upload classification.

use super::{
    AgeQualifiedBytes, BYTES_PER_GIB, CheckId, Classification, MultipartEvidence, MultipartRates,
    NotAssessedReason, classify,
};

#[kani::proof]
#[kani::unwind(8)]
fn multipart_policy_gap_does_not_make_savings_claim() {
    let has_abort_rule: Option<bool> = kani::any();
    let evidence = MultipartEvidence {
        incomplete_part_bytes: 0,
        age_qualified_bytes: None,
        standard_storage: None,
        has_abort_rule,
        protection: None,
    };
    let result = classify(
        CheckId::IncompleteMultipartPolicyGap,
        evidence,
        MultipartRates::test_rate(23),
        30,
        1,
    );
    match has_abort_rule {
        None => assert_eq!(
            result,
            Classification::NotAssessed(NotAssessedReason::MissingPolicyEvidence)
        ),
        Some(true) => assert_eq!(result, Classification::NotEligible),
        Some(false) => assert_eq!(result, Classification::PolicyGap),
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn abandoned_bytes_use_age_qualified_quantity() {
    let gib: i128 = kani::any();
    kani::assume((1..=10).contains(&gib));
    let bytes = gib * BYTES_PER_GIB;
    let evidence = MultipartEvidence {
        incomplete_part_bytes: bytes,
        age_qualified_bytes: Some(AgeQualifiedBytes {
            bytes,
            aggregate_bytes: bytes,
            lookback_days: 30,
        }),
        standard_storage: Some(true),
        has_abort_rule: Some(false),
        protection: Some(false),
    };
    let result = classify(
        CheckId::AbandonedMultipartBytes,
        evidence,
        MultipartRates::test_rate(23),
        30,
        1,
    );
    assert_eq!(
        result,
        Classification::Priced {
            monthly_savings: gib * 23
        }
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn missing_age_evidence_fails_closed() {
    let evidence = MultipartEvidence {
        incomplete_part_bytes: BYTES_PER_GIB,
        age_qualified_bytes: None,
        standard_storage: Some(true),
        has_abort_rule: Some(false),
        protection: Some(false),
    };
    let result = classify(
        CheckId::AbandonedMultipartBytes,
        evidence,
        MultipartRates::test_rate(23),
        30,
        1,
    );
    assert_eq!(
        result,
        Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence)
    );
}
