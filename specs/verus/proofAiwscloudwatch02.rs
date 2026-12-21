#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcloudwatch02.rs"]
mod wcloudwatch02;

use vstd::prelude::*;
use wcloudwatch02::*;

// These witnesses prove the pure rate-based evidence classifier only. Typed
// PriceIndex lookup, USD/GB-Mo binding, freshness and deployed batch consumers
// are intentionally outside this Verus module and have integration coverage.
verus! {

pub open spec fn debug_ev(
    tag: Option<EnvironmentTag>,
    age: Option<i128>,
    bytes: Option<i128>,
    gb: Option<i128>,
) -> CloudWatchEvidence {
    CloudWatchEvidence::DebugLog(
        DebugLogEvidence {
            environment_tag: tag,
            last_event_age_days: age,
            retained_bytes: bytes,
            billed_gb_month: gb,
        },
    )
}

pub open spec fn dest(
    group_id: i128,
    fp: i128,
    billed: bool,
    period: i128,
    bytes: i128,
    gb: Option<i128>,
) -> DestinationIngestion {
    DestinationIngestion {
        group_id,
        source_fingerprint: fp,
        billed,
        period_day: period,
        ingested_bytes: bytes,
        billed_gb_month: gb,
    }
}

pub open spec fn dup_ev_with_replication(
    period: Option<i128>,
    coverage: LinkCoverage,
    replication_status: ReplicationStatus,
    destinations: Vec<DestinationIngestion>,
) -> DuplicateIngestionEvidence {
    DuplicateIngestionEvidence {
        primary_fingerprint: 7,
        link_coverage: coverage,
        replication_status,
        observation_period_day: period,
        destinations,
    }
}

pub open spec fn dup_ev(
    period: Option<i128>,
    coverage: LinkCoverage,
    destinations: Vec<DestinationIngestion>,
) -> CloudWatchEvidence {
    CloudWatchEvidence::Ingestion(
        dup_ev_with_replication(
            period,
            coverage,
            ReplicationStatus::ConfirmedNotReplicated,
            destinations,
        ),
    )
}

/// Debug evidence with tag Debug, age 31 (> 30), 500 bytes, 2 GB-month,
/// rate 3 => Priced(6), the debug ID only.
fn witness_debug_priced() {
    assert(classify(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(500), Some(2)),
        Some(3),
    ) == Classification::Priced { monthly_savings: 6 });
}

/// Exact either-side on the retention threshold: age 30 does not flag,
/// age 31 flags with savings gb * rate.
fn witness_debug_threshold_either_side() {
    assert(classify(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(30), Some(500), Some(2)),
        Some(3),
    ) == Classification::BelowThreshold { observed: 30, threshold: 30 });
    assert(classify(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(500), Some(2)),
        Some(3),
    ) == Classification::Priced { monthly_savings: 6 });
}

pub open spec fn debug_either_side(age: i128) -> bool {
    match debug_classify_spec(
        DebugLogEvidence {
            environment_tag: Some(EnvironmentTag::Debug),
            last_event_age_days: Some(age),
            retained_bytes: Some(500),
            billed_gb_month: Some(2),
        },
        Some(3),
    ) {
        Classification::BelowThreshold { .. } => true,
        _ => false,
    }
}

/// For every valid age, only the non-negative threshold side is below.
proof fn witness_debug_either_side_symbolic() {
    assert(forall|age: i128|
        debug_either_side(age) == (0 <= age && age <= DEBUG_RETENTION_THRESHOLD_DAYS));
}

/// Production tag never prices: not eligible, no savings fabricated.
fn witness_wrong_tag_not_eligible() {
    assert(classify(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Production), Some(31), Some(500), Some(2)),
        Some(3),
    ) == Classification::NotEligible);
}

/// Missing last-event coverage is NotAssessed, never priced.
fn witness_missing_age_not_assessed() {
    assert(classify(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), None, Some(500), Some(2)),
        Some(3),
    ) == Classification::NotAssessed(NotAssessedReason::MissingLastEventCoverage));
}

/// Negative age is invalid quantity, never a priced claim.
fn witness_negative_age_invalid() {
    assert(classify(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(-1), Some(500), Some(2)),
        Some(3),
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

/// Negative retained bytes are invalid quantity, never a zero-below-threshold result.
fn witness_negative_retained_bytes_invalid() {
    assert(classify(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(-500), Some(2)),
        Some(3),
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

/// Zero retained bytes remain below threshold, distinct from negative quantities.
fn witness_zero_retained_bytes_below_threshold() {
    assert(classify(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(0), Some(2)),
        Some(3),
    ) == Classification::BelowThreshold { observed: 0, threshold: 1 });
}

/// Checked multiplication failure is unknown, never a fabricated saving.
fn witness_debug_overflow_not_assessed() {
    assert(classify(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(500), Some(i128::MAX)),
        Some(i128::MAX),
    ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

/// Two billed same-period destinations on fingerprint 7 => incremental
/// savings (2 - 1) * rate, counted once per subject and ID.
fn witness_duplicate_priced_incremental_once() {
    assert(classify(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
    ) == Classification::Priced { monthly_savings: 4 });
}

/// Exact either-side on the duplicate threshold: one matching destination
/// is below, two flag with the incremental GB-month priced once.
fn witness_duplicate_threshold_either_side() {
    assert(classify(
        CheckId::DuplicateIngestion,
        dup_ev(Some(100), LinkCoverage::Complete, vec![dest(1, 7, true, 100, 1000, Some(2))]),
        Some(4),
    ) == Classification::BelowThreshold { observed: 1, threshold: 2 });
    assert(classify(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
    ) == Classification::Priced { monthly_savings: 4 });
}

/// Repeated rows for one billed group are conflicting copies, not independent
/// destinations; reject them before any savings can be priced.
fn witness_repeated_destination_rejected() {
    assert(classify(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(5),
    ) == Classification::NotAssessed(NotAssessedReason::DuplicateDestination));
}

/// Confirmed intentional replication is excluded before any quantity can be priced.
fn witness_intentional_replication_excluded() {
    let evidence = dup_ev_with_replication(
        Some(100),
        LinkCoverage::Complete,
        ReplicationStatus::IntentionallyReplicated,
        vec![
            dest(1, 7, true, 100, 1000, Some(2)),
            dest(2, 7, true, 100, 1000, Some(1)),
        ],
    );
    assert(classify(CheckId::DuplicateIngestion, CloudWatchEvidence::Ingestion(evidence), Some(5))
        == Classification::NotAssessed(NotAssessedReason::IntentionalReplicationExcluded));
}

/// Missing replication evidence cannot support a duplicate-ingestion claim.
fn witness_unknown_replication_not_assessed() {
    let evidence = dup_ev_with_replication(
        Some(100),
        LinkCoverage::Complete,
        ReplicationStatus::Unknown,
        vec![
            dest(1, 7, true, 100, 1000, Some(2)),
            dest(2, 7, true, 100, 1000, Some(1)),
        ],
    );
    assert(classify(CheckId::DuplicateIngestion, CloudWatchEvidence::Ingestion(evidence), Some(5))
        == Classification::NotAssessed(NotAssessedReason::MissingReplicationEvidence));
}

/// A different fingerprint never matches: below threshold, no pricing.
fn witness_distinct_fingerprint_below() {
    assert(classify(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 8, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
    ) == Classification::BelowThreshold { observed: 1, threshold: 2 });
}

/// Missing observation period is NotAssessed, never priced.
fn witness_missing_period_not_assessed() {
    assert(classify(
        CheckId::DuplicateIngestion,
        dup_ev(
            None,
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
    ) == Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod));
}

/// Partial linkage is NotAssessed: duplicates without proven source
/// linkage are never priced.
fn witness_partial_linkage_not_assessed() {
    assert(classify(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            LinkCoverage::Partial,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
    ) == Classification::NotAssessed(NotAssessedReason::MissingSourceLinkage));
}

/// A missing quantity on any matching destination, including the primary,
/// makes the ID unknown rather than silently dropping that destination.
fn witness_missing_primary_quantity_not_assessed() {
    assert(classify(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, None),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
    ) == Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity));
}

/// Missing rate is NotAssessed: no savings fabricated at a placeholder.
fn witness_missing_rate_not_assessed() {
    assert(classify(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(500), Some(2)),
        None,
    ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

/// Checked addition failure while combining non-primary copies is unknown.
fn witness_duplicate_sum_overflow_not_assessed() {
    assert(classify(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(1)),
                dest(2, 7, true, 100, 1000, Some(i128::MAX)),
                dest(3, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(1),
    ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

/// Checked multiplication failure after duplicate aggregation is unknown.
fn witness_duplicate_price_overflow_not_assessed() {
    assert(classify(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(i128::MAX)),
                dest(2, 7, true, 100, 1000, Some(i128::MAX / 2)),
            ],
        ),
        Some(i128::MAX),
    ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

/// Cross-check isolation: debug evidence under the ingestion check is
/// NotEligible, ingestion evidence under the debug check is NotEligible.
fn witness_check_isolation() {
    assert(classify(
        CheckId::DuplicateIngestion,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(500), Some(2)),
        Some(4),
    ) == Classification::NotEligible);
    assert(classify(
        CheckId::OldDebugRetention,
        dup_ev(
            Some(100),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
    ) == Classification::NotEligible);
}

fn main() {
}

} // verus!
