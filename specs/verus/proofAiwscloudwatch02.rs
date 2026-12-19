#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wcloudwatch02.rs"]
mod wcloudwatch02;

use vstd::prelude::*;
use wcloudwatch02::*;

verus! {
    pub open spec fn debug_ev(tag: Option<EnvironmentTag>, age: Option<int>, bytes: Option<int>, gb: Option<int>) -> CloudWatchEvidence {
        CloudWatchEvidence::DebugLog(DebugLogEvidence {
            environment_tag: tag,
            last_event_age_days: age,
            retained_bytes: bytes,
            billed_gb_month: gb,
        })
    }

    pub open spec fn dest(group_id: i128, fp: i128, billed: bool, period: i128, bytes: int, gb: Option<int>) -> DestinationIngestion {
        DestinationIngestion {
            group_id,
            source_fingerprint: fp,
            billed,
            period_day: period,
            ingested_bytes: bytes,
            billed_gb_month: gb,
        }
    }

    pub open spec fn dup_ev(period: Option<i128>, coverage: LinkCoverage, dests: Seq<DestinationIngestion>) -> CloudWatchEvidence {
        CloudWatchEvidence::Ingestion(DuplicateIngestionEvidence {
            primary_fingerprint: 7,
            link_coverage: coverage,
            observation_period_day: period,
            destinations: dests,
        })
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

    /// The symbolic either-side invariant for every age/threshold pair:
    /// Priced iff age > threshold; BelowThreshold at or below it.
    fn witness_debug_either_side_symbolic() {
        assert(forall|age: int| debug_either_side(age) == (age <= 30));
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

    /// Two billed same-period destinations on fingerprint 7 => incremental
    /// savings (2 - 1) * rate, counted once per subject and ID.
    fn witness_duplicate_priced_incremental_once() {
        assert(classify(
            CheckId::DuplicateIngestion,
            dup_ev(
                Some(100),
                LinkCoverage::Complete,
                seq![dest(1i128, 7, true, 100, 1000, Some(2)), dest(2i128, 7, true, 100, 1000, Some(1))],
            ),
            Some(4),
        ) == Classification::Priced { monthly_savings: 4 });
    }

    /// Exact either-side on the duplicate threshold: one matching destination
    /// is below, two flag with the incremental GB-month priced once.
    fn witness_duplicate_threshold_either_side() {
        assert(classify(
            CheckId::DuplicateIngestion,
            dup_ev(
                Some(100),
                LinkCoverage::Complete,
                seq![dest(1i128, 7, true, 100, 1000, Some(2))],
            ),
            Some(4),
        ) == Classification::BelowThreshold { observed: 1, threshold: 2 });
        assert(classify(
            CheckId::DuplicateIngestion,
            dup_ev(
                Some(100),
                LinkCoverage::Complete,
                seq![dest(1i128, 7, true, 100, 1000, Some(2)), dest(2i128, 7, true, 100, 1000, Some(1))],
            ),
            Some(4),
        ) == Classification::Priced { monthly_savings: 4 });
    }

    /// The symbolic duplicate threshold invariant: priced iff matching count
    /// is at least the minimum; below otherwise.
    fn witness_duplicate_either_side_symbolic() {
        assert(forall|count: int| duplicate_either_side(count) == (count < 2));
    }

    /// A different fingerprint never matches: below threshold, no pricing.
    fn witness_distinct_fingerprint_below() {
        assert(classify(
            CheckId::DuplicateIngestion,
            dup_ev(
                Some(100),
                LinkCoverage::Complete,
                seq![dest(1i128, 7, true, 100, 1000, Some(2)), dest(2i128, 8, true, 100, 1000, Some(1))],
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
                seq![dest(1i128, 7, true, 100, 1000, Some(2)), dest(2i128, 7, true, 100, 1000, Some(1))],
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
                seq![dest(1i128, 7, true, 100, 1000, Some(2)), dest(2i128, 7, true, 100, 1000, Some(1))],
            ),
            Some(4),
        ) == Classification::NotAssessed(NotAssessedReason::MissingSourceLinkage));
    }

    /// Missing rate is NotAssessed: no savings fabricated at a placeholder.
    fn witness_missing_rate_not_assessed() {
        assert(classify(
            CheckId::OldDebugRetention,
            debug_ev(Some(EnvironmentTag::Debug), Some(31), Some(500), Some(2)),
            None,
        ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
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
                seq![dest(1i128, 7, true, 100, 1000, Some(2)), dest(2i128, 7, true, 100, 1000, Some(1))],
            ),
            Some(4),
        ) == Classification::NotEligible);
    }

    fn main() {}
}