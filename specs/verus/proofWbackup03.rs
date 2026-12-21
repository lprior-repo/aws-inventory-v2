#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup03.rs"]
mod wbackup03;

use vstd::prelude::*;
use wbackup03::*;

verus! {
    /// Deployed stale-AMI executable: exactly 90 days old is waste.
    fn witness_stale_ami_accepted_actual_output() {
        assert(classify_stale_ami(
            Observed::Known(20000 - 90),
            Observed::Known(19316),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::Waste { age_days: 90 });
    }

    /// The other side of the stale-AMI threshold is not a waste finding.
    fn witness_stale_ami_adverse_actual_output() {
        assert(classify_stale_ami(
            Observed::Known(20000 - 89),
            Observed::Known(19316),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::BelowAgeThreshold { newest_age_days: 89 });
    }

    /// An empty chain uses the observed window age, not a fabricated snapshot.
    fn witness_stale_ami_empty_chain_actual_output() {
        assert(classify_stale_ami(
            Observed::Known(20000),
            Observed::Known(19316),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::Waste { age_days: 684 });
    }

    /// Checked age arithmetic rejects a difference that cannot fit in i64.
    fn witness_stale_ami_arithmetic_overflow_actual_output() {
        assert(classify_stale_ami(
            Observed::Known(i64::MIN),
            Observed::Known(0),
            Observed::Known(i64::MAX),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::ArithmeticOverflow);
    }

    /// A fully observed 89-day AMI interval is not assessed as a 90-day policy finding.
    fn witness_stale_ami_short_lookback_actual_output() {
        assert(classify_stale_ami(
            Observed::Known(20000 - 90),
            Observed::Known(20000 - 89),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::IncompleteChainCoverage { window_end_epoch_day: 20000 });
    }

    /// Missing required evidence closes the stale-AMI check.
    fn witness_stale_ami_missing_actual_output() {
        assert(classify_stale_ami(
            Observed::Known(20000 - 90),
            Observed::Known(19316),
            Observed::Known(20000),
            Observed::Missing,
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingChainCompleteness);
        assert(classify_stale_ami(
            Observed::Known(20000 - 90),
            Observed::Known(19316),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingNewestSnapshot);
        assert(classify_stale_ami(
            Observed::Known(20000 - 90),
            Observed::Known(19316),
            Observed::Missing,
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingChainWindowEnd);
        assert(classify_stale_ami(
            Observed::Missing,
            Observed::Known(19316),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingNewestSnapshot);
        assert(classify_stale_ami(
            Observed::Known(20000 - 90),
            Observed::Known(19316),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Missing,
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingChainEntries);
    }

    /// An incomplete observation interval is not silently treated as complete.
    fn witness_stale_ami_incomplete_actual_output() {
        assert(classify_stale_ami(
            Observed::Known(20000 - 90),
            Observed::Known(19316),
            Observed::Known(20000),
            Observed::Known(false),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::IncompleteChainCoverage { window_end_epoch_day: 20000 });
    }

    /// Deployed duplicate-schedules executable: two occurrences are waste.
    fn witness_duplicate_accepted_actual_output() {
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::Waste { age_days: 0 });
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(3),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::Waste { age_days: 0 });
    }

    /// A short observation interval cannot prove duplicated schedule occurrence.
    fn witness_duplicate_short_window_actual_output() {
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 29),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::IncompletePlanCoverage { window_end_epoch_day: 20000 });
        assert(classify_duplicate_schedules(
            Observed::Missing,
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingPlanWindowStart);
    }

    /// One occurrence is an active counterexample, not a savings claim.
    fn witness_duplicate_adverse_actual_output() {
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(1),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::UniqueSchedule { occurrence_count: 1 });
    }

    /// The deployed duplicate classifier matches its linked policy specification.
    fn proof_duplicate_classifier_matches_spec() {
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == classify_duplicate_schedules_spec(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ));
    }

    /// A complete rule set with distinct pairs is an active counterexample.
    fn witness_duplicate_nonmatching_actual_output() {
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::DistinctScheduleValue);
    }

    /// Missing schedule dependency scope closes the duplicate-schedules check.
    fn witness_duplicate_missing_actual_output() {
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Missing,
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingScheduleValue);
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Missing,
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingBackupPlanWindowEnd);
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Missing,
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingBackupPlanEntries);
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Missing,
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingBackupPlanSchedules);
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Missing,
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingDuplicateCount);
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Partial,
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingDuplicateCount);
    }

    /// Incomplete plan and schedule coverage are not-assessed outcomes.
    fn witness_duplicate_incomplete_actual_output() {
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(false),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::IncompletePlanCoverage { window_end_epoch_day: 20000 });
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::IncompleteScheduleCoverage { window_end_epoch_day: 20000 });
    }

    /// Out-of-window observations and invalid counts remain invalid.
    fn witness_active_counterexample_actual_output() {
        assert(classify_stale_ami(
            Observed::Known(20001),
            Observed::Known(19316),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::InvalidObservation {
            newest_epoch_day: 20001,
            lookback_epoch_day: 19316,
        });
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(0),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::InvalidObservation {
            newest_epoch_day: 0,
            lookback_epoch_day: 1,
        });
    }

    /// Protection produces an exclusion on both deployed classifiers.
    fn witness_protection_actual_output() {
        assert(classify_stale_ami(
            Observed::Known(20000 - 90 - 1),
            Observed::Known(19316),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(ProtectionState::LegalHold),
        ) == CoreOutcome::ExclusionProtected { state: ProtectionState::LegalHold });
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::RetainedPolicy),
        ) == CoreOutcome::ExclusionProtected { state: ProtectionState::RetainedPolicy });
    }

    /// Missing collection endpoints never establish either policy's lookback.
    fn witness_missing_interval_actual_output() {
        assert(classify_stale_ami(
            Observed::Known(20000 - 90),
            Observed::Known(19316),
            Observed::Missing,
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingChainWindowEnd);
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Missing,
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingBackupPlanWindowEnd);
        assert(classify_duplicate_schedules(
            Observed::Missing,
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingPlanWindowStart);
    }

    /// Missing protection is never interpreted as unprotected.
    fn witness_missing_protection_actual_output() {
        assert(classify_stale_ami(
            Observed::Known(20000 - 90 - 1),
            Observed::Known(19316),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Missing,
        ) == CoreOutcome::MissingProtectionState);
        assert(classify_duplicate_schedules(
            Observed::Known(20000 - 30),
            Observed::Known(20000),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(2),
            Observed::Partial,
        ) == CoreOutcome::MissingProtectionState);
    }
}
