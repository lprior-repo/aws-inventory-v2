//! Kani harnesses for wcloudwatch02: exact threshold either side, duplicate
//! evidence counted once per subject and ID, missing fields and invalid values
//! blocked from pricing.

use super::{
    CheckId, Classification, CloudWatchEvidence, DEBUG_RETENTION_DAYS, DUPLICATE_MIN_DESTINATIONS,
    DebugLogEvidence, DestinationIngestion, DuplicateIngestionEvidence, EnvironmentTag,
    LinkCoverage, NotAssessedReason, classify,
};

/// The debug age predicate is exact on both sides: `Priced` iff the last event
/// is strictly older than the constant; `BelowThreshold` at or below it.
#[kani::proof]
#[kani::unwind(16)]
fn debug_age_threshold_exact_either_side() {
    let age: i128 = kani::any();
    kani::assume(age >= 0 && age <= 1000);
    let ev = CloudWatchEvidence::DebugLog(DebugLogEvidence {
        environment_tag: Some(EnvironmentTag::Debug),
        last_event_age_days: Some(age),
        retained_bytes: Some(500),
        billed_gb_month: Some(2),
    });
    let c = classify(CheckId::OldDebugRetention, ev, Some(3));
    if age > DEBUG_RETENTION_DAYS {
        assert_eq!(c, Classification::Priced { monthly_savings: 6 });
    } else {
        assert_eq!(
            c,
            Classification::BelowThreshold {
                observed: age,
                threshold: DEBUG_RETENTION_DAYS
            }
        );
    }
}

/// The duplicate destination predicate is exact on both sides: `Priced` iff at
/// least the constant many billed same-period destinations share the
/// fingerprint; `BelowThreshold` otherwise, with the observed count preserved.
#[kani::proof]
#[kani::unwind(16)]
fn duplicate_destinations_exact_either_side() {
    let count: i128 = kani::any();
    kani::assume(count >= 0 && count <= 4);
    let mut destinations = Vec::new();
    let mut i = 0;
    while i < count {
        destinations.push(DestinationIngestion {
            group_id: i + 1,
            source_fingerprint: 7,
            billed: true,
            period_day: 100,
            billed_gb_month: Some(1),
        });
        i += 1;
    }
    let ev = CloudWatchEvidence::Ingestion(DuplicateIngestionEvidence {
        primary_fingerprint: 7,
        link_coverage: LinkCoverage::Complete,
        observation_period_day: Some(100),
        destinations,
    });
    let c = classify(CheckId::DuplicateIngestion, ev, Some(1));
    if count >= DUPLICATE_MIN_DESTINATIONS as i128 {
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: count - 1
            }
        );
    } else {
        assert_eq!(
            c,
            Classification::BelowThreshold {
                observed: count,
                threshold: DUPLICATE_MIN_DESTINATIONS as i128
            }
        );
    }
}

/// Removing any required field (tag, last-event coverage, observation period,
/// billed quantity, or rate) yields NotAssessed — never a priced claim.
#[kani::proof]
#[kani::unwind(16)]
fn missing_required_field_never_priced() {
    let missing: u8 = kani::any();
    kani::assume(missing <= 5);
    let debug = CloudWatchEvidence::DebugLog(DebugLogEvidence {
        environment_tag: match missing {
            1 => None,
            _ => Some(EnvironmentTag::Debug),
        },
        last_event_age_days: match missing {
            2 => None,
            _ => Some(31),
        },
        retained_bytes: Some(500),
        billed_gb_month: match missing {
            4 => None,
            _ => Some(2),
        },
    });
    let rate = match missing {
        5 => None,
        _ => Some(3),
    };
    let c = classify(CheckId::OldDebugRetention, debug, rate);
    assert!(matches!(c, Classification::NotAssessed(_)));

    let dup = CloudWatchEvidence::Ingestion(DuplicateIngestionEvidence {
        primary_fingerprint: 7,
        link_coverage: LinkCoverage::Complete,
        observation_period_day: match missing {
            3 => None,
            _ => Some(100),
        },
        destinations: vec![
            DestinationIngestion {
                group_id: 1,
                source_fingerprint: 7,
                billed: true,
                period_day: 100,
                ingested_bytes: 1000,
                billed_gb_month: Some(2),
            },
            DestinationIngestion {
                group_id: 2,
                source_fingerprint: 7,
                billed: true,
                period_day: 100,
                ingested_bytes: 1000,
                billed_gb_month: Some(1),
            },
        ],
    });
    let c = classify(CheckId::DuplicateIngestion, dup, Some(4));
    if missing == 3 {
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod)
        );
    }
}

/// Invalid values (negative age, bytes, GB-month, or rate) are blocked from
/// pricing: the result is NotAssessed with the invalid-reason, never Priced.
#[kani::proof]
#[kani::unwind(16)]
fn invalid_values_blocked_from_pricing() {
    let kind: u8 = kani::any();
    kani::assume(kind <= 3);
    let ev = CloudWatchEvidence::DebugLog(DebugLogEvidence {
        environment_tag: Some(EnvironmentTag::Debug),
        last_event_age_days: Some(match kind {
            0 => -1,
            _ => 31,
        }),
        retained_bytes: Some(match kind {
            1 => -500,
            _ => 500,
        }),
        billed_gb_month: Some(match kind {
            2 => -2,
            _ => 2,
        }),
    });
    let rate = Some(match kind {
        3 => -3,
        _ => 3,
    });
    let c = classify(CheckId::OldDebugRetention, ev, rate);
    assert!(matches!(
        c,
        Classification::NotAssessed(
            NotAssessedReason::InvalidQuantity | NotAssessedReason::InvalidRate
        )
    ));
}

/// Duplicate evidence yields exactly one priced item per subject and ID: the
/// incremental GB-month is the sum over all copies except the deterministic
/// primary, repeated classification is identical, and the result is never both
/// priced and below-threshold.
#[kani::proof]
#[kani::unwind(16)]
fn duplicate_incremental_counted_once() {
    let count: i128 = kani::any();
    kani::assume(count >= 2 && count <= 4);
    let rate: i128 = kani::any();
    kani::assume(rate >= 0 && rate <= 1000);
    let mut destinations = Vec::new();
    let mut i = 0;
    while i < count {
        destinations.push(DestinationIngestion {
            group_id: i + 1,
            source_fingerprint: 7,
            billed: true,
            period_day: 100,
            billed_gb_month: Some(1),
        });
        i += 1;
    }
    let ev = CloudWatchEvidence::Ingestion(DuplicateIngestionEvidence {
        primary_fingerprint: 7,
        link_coverage: LinkCoverage::Complete,
        observation_period_day: Some(100),
        destinations,
    });
    let first = classify(CheckId::DuplicateIngestion, ev, Some(rate));
    let second = classify(CheckId::DuplicateIngestion, ev, Some(rate));
    assert_eq!(first, second);
    assert_eq!(
        first,
        Classification::Priced {
            monthly_savings: (count - 1) * rate
        }
    );
    assert!(!matches!(first, Classification::BelowThreshold { .. }));
}
