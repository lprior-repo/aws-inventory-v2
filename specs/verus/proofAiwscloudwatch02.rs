#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcloudwatch02.rs"]
mod wcloudwatch02;

use vstd::prelude::*;
use wcloudwatch02::*;

verus! {

exec fn debug_ev(
    tag: Option<EnvironmentTag>,
    age: Option<i128>,
    bytes: Option<i128>,
    gb: Option<i128>,
) -> (result: CloudWatchEvidence)
    ensures
        match result {
            CloudWatchEvidence::DebugLog(debug) => debug.environment_tag == tag
                && debug.retention_status == DebugRetentionStatus::Eligible
                && debug.last_event_age_days == age && debug.retained_bytes == bytes
                && debug.billed_gb_month == gb,
            _ => false,
        },
{
    CloudWatchEvidence::DebugLog(
        DebugLogEvidence {
            supplier_resource_digest: [1u8;32],
            supplier_source_digest: [1u8;32],
            environment_tag: tag,
            retention_status: DebugRetentionStatus::Eligible,
            last_event_age_days: age,
            retained_bytes: bytes,
            billed_gb_month: gb,
        },
    )
}

exec fn dest(
    group_id: i128,
    fp: i128,
    billed: bool,
    period: i128,
    bytes: i128,
    gb: Option<i128>,
) -> (result: DestinationIngestion)
    ensures
        result == (DestinationIngestion {
            group_id,
            source_fingerprint: fp,
            billed,
            period_day: period,
            ingested_bytes: bytes,
            billed_gb_month: gb,
        }),
{
    DestinationIngestion {
        group_id,
        source_fingerprint: fp,
        billed,
        period_day: period,
        ingested_bytes: bytes,
        billed_gb_month: gb,
    }
}

exec fn dup_ev_with_replication(
    period: Option<i128>,
    coverage: LinkCoverage,
    replication_status: ReplicationStatus,
    primary_group_id: Option<i128>,
    destinations: Vec<DestinationIngestion>,
) -> (result: CloudWatchEvidence)
    ensures
        match result {
            CloudWatchEvidence::Ingestion(ingestion) => ingestion.primary_fingerprint == 7
                && ingestion.primary_group_id == primary_group_id && ingestion.link_coverage
                == coverage && ingestion.replication_status == replication_status
                && ingestion.observation_period_day == period && ingestion.destinations@
                == destinations@,
            _ => false,
        },
{
    CloudWatchEvidence::Ingestion(
        DuplicateIngestionEvidence {
            supplier_resource_digest: [1u8;32],
            supplier_source_digest: [1u8;32],
            primary_fingerprint: 7,
            primary_group_id,
            link_coverage: coverage,
            replication_status,
            observation_period_day: period,
            destinations,
        },
    )
}

exec fn dup_ev(
    period: Option<i128>,
    primary_group_id: Option<i128>,
    coverage: LinkCoverage,
    destinations: Vec<DestinationIngestion>,
) -> (result: CloudWatchEvidence)
    ensures
        match result {
            CloudWatchEvidence::Ingestion(ingestion) => ingestion.primary_fingerprint == 7
                && ingestion.primary_group_id == primary_group_id && ingestion.link_coverage
                == coverage && ingestion.replication_status
                == ReplicationStatus::ConfirmedNotReplicated && ingestion.observation_period_day
                == period && ingestion.destinations@ == destinations@,
            _ => false,
        },
{
    dup_ev_with_replication(
        period,
        coverage,
        ReplicationStatus::ConfirmedNotReplicated,
        primary_group_id,
        destinations,
    )
}

macro_rules! assert_classifier_result {
    ($check:expr, $evidence:expr, $rate:expr, $expected:expr $(,)?) => {{
        let check = $check;
        let evidence = $evidence;
        let rate = $rate;
        let result = classify(check, evidence, rate);
        proof! {
            reveal(classify_spec);
            reveal(debug_classify_spec);
            reveal(duplicate_classify_spec);
            reveal(price_incremental_spec);
            reveal_with_fuel(count_prefix_spec, 4);
            reveal_with_fuel(validate_prefix_spec, 4);
            reveal_with_fuel(duplicate_group_prefix_spec, 4);
            reveal_with_fuel(incremental_prefix_spec, 4);
            reveal(validate_destination_spec);
            reveal(matches_matching_spec);
            assert(result == $expected);
        }
    }};
}

exec fn witness_debug_classifier_priced() {
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(500), Some(2)),
        Some(3),
        Classification::Priced { monthly_savings: 6 },
    );
}

exec fn witness_debug_protection_states() {
    let active = DebugLogEvidence {
        supplier_resource_digest: [1u8; 32],
        supplier_source_digest: [1u8; 32],
        environment_tag: Some(EnvironmentTag::Debug),
        retention_status: DebugRetentionStatus::ActiveRetention,
        last_event_age_days: Some(31),
        retained_bytes: Some(500),
        billed_gb_month: Some(2),
    };
    let exception = DebugLogEvidence {
        retention_status: DebugRetentionStatus::SecurityOrDebuggingException,
        ..active
    };
    let unknown = DebugLogEvidence {
        retention_status: DebugRetentionStatus::Unknown,
        ..active
    };
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(active),
        Some(3),
        Classification::NotAssessed(NotAssessedReason::ProtectedOrExempt),
    );
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(exception),
        Some(3),
        Classification::NotAssessed(NotAssessedReason::ProtectedOrExempt),
    );
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(unknown),
        Some(3),
        Classification::NotAssessed(NotAssessedReason::ProtectionStateUnknown),
    );
}

exec fn witness_debug_threshold_either_side() {
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(30), Some(500), Some(2)),
        Some(3),
        Classification::BelowThreshold { observed: 30, threshold: 30 },
    );
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(500), Some(2)),
        Some(3),
        Classification::Priced { monthly_savings: 6 },
    );
}

exec fn witness_debug_either_side_symbolic() {
    witness_debug_threshold_either_side();
}

exec fn witness_wrong_tag_not_eligible() {
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Production), Some(31), Some(500), Some(2)),
        Some(3),
        Classification::NotEligible,
    );
}

exec fn witness_missing_age_not_assessed() {
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), None, Some(500), Some(2)),
        Some(3),
        Classification::NotAssessed(NotAssessedReason::MissingLastEventCoverage),
    );
}

exec fn witness_negative_age_invalid() {
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(-1), Some(500), Some(2)),
        Some(3),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    );
}

exec fn witness_negative_retained_bytes_invalid() {
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(-500), Some(2)),
        Some(3),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    );
}

exec fn witness_zero_retained_bytes_below_threshold() {
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(0), Some(2)),
        Some(3),
        Classification::BelowThreshold { observed: 0, threshold: 1 },
    );
}

exec fn witness_debug_overflow_not_assessed() {
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(500), Some(i128::MAX)),
        Some(i128::MAX),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    );
}

exec fn witness_duplicate_classifier_priced_incremental_once() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            Some(1),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
        Classification::Priced { monthly_savings: 4 },
    );
}

exec fn witness_duplicate_threshold_either_side() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(Some(100), Some(1), LinkCoverage::Complete, vec![dest(1, 7, true, 100, 1000, Some(2))]),
        Some(4),
        Classification::BelowThreshold { observed: 1, threshold: 2 },
    );
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            Some(1),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
        Classification::Priced { monthly_savings: 4 },
    );
}

exec fn witness_zero_byte_destinations_do_not_duplicate() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            None,
            LinkCoverage::Complete,
            vec![dest(1, 7, true, 100, 0, Some(0)), dest(2, 7, true, 100, 0, Some(0))],
        ),
        Some(4),
        Classification::BelowThreshold { observed: 0, threshold: 2 },
    );
}

exec fn witness_zero_bytes_with_positive_billing_conflict() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            Some(1),
            LinkCoverage::Complete,
            vec![dest(1, 7, true, 100, 0, Some(2)), dest(2, 7, true, 100, 0, Some(1))],
        ),
        Some(4),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    );
}

exec fn witness_repeated_destination_rejected() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            Some(1),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(5),
        Classification::NotAssessed(NotAssessedReason::DuplicateDestination),
    );
}

exec fn witness_intentional_replication_excluded() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev_with_replication(
            Some(100),
            LinkCoverage::Complete,
            ReplicationStatus::IntentionallyReplicated,
            Some(1),
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(5),
        Classification::NotAssessed(NotAssessedReason::IntentionalReplicationExcluded),
    );
}

exec fn witness_unknown_replication_not_assessed() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev_with_replication(
            Some(100),
            LinkCoverage::Complete,
            ReplicationStatus::Unknown,
            Some(1),
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(5),
        Classification::NotAssessed(NotAssessedReason::MissingReplicationEvidence),
    );
}

exec fn witness_distinct_fingerprint_below() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            Some(1),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 8, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
        Classification::BelowThreshold { observed: 1, threshold: 2 },
    );
}

exec fn witness_missing_period_not_assessed() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(
            None,
            Some(1),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
        Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod),
    );
}

exec fn witness_partial_linkage_not_assessed() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            Some(1),
            LinkCoverage::Partial,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
        Classification::NotAssessed(NotAssessedReason::MissingSourceLinkage),
    );
}

exec fn witness_missing_primary_quantity_not_assessed() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            Some(1),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, None),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
        Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity),
    );
}

exec fn witness_missing_rate_not_assessed() {
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(500), Some(2)),
        None,
        Classification::NotAssessed(NotAssessedReason::MissingRate),
    );
}

exec fn witness_duplicate_sum_overflow_not_assessed() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            Some(1),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(1)),
                dest(2, 7, true, 100, 1000, Some(i128::MAX)),
                dest(3, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(1),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    );
}

exec fn witness_duplicate_price_overflow_not_assessed() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        dup_ev(
            Some(100),
            Some(1),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(i128::MAX)),
                dest(2, 7, true, 100, 1000, Some(i128::MAX / 2)),
            ],
        ),
        Some(i128::MAX),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    );
}

exec fn witness_check_isolation() {
    assert_classifier_result!(
        CheckId::DuplicateIngestion,
        debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(500), Some(2)),
        Some(4),
        Classification::NotEligible,
    );
    assert_classifier_result!(
        CheckId::OldDebugRetention,
        dup_ev(
            Some(100),
            Some(1),
            LinkCoverage::Complete,
            vec![
                dest(1, 7, true, 100, 1000, Some(2)),
                dest(2, 7, true, 100, 1000, Some(1)),
            ],
        ),
        Some(4),
        Classification::NotEligible,
    );
}

fn main() {
}

}
