#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup01.rs"]
mod wbackup01;

use vstd::prelude::*;
use wbackup01::*;

verus! {
    /// Exact boundary on the shipped exec core: age exactly 91 flags waste,
    /// age 90 does not.
    fn witness_old_manual_exact_threshold_both_sides() {
        assert(classify_old_manual_exec(
            Observed::Known(0),
            Observed::Known(91),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::Waste { age_days: 91 });
        assert(classify_old_manual_exec(
            Observed::Known(1),
            Observed::Known(91),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::BelowAgeThreshold { observed_age_days: 90 });
        assert(threshold_symbolic_either_side());
    }

    /// The exec core equals the spec core for arbitrary observations, so the
    /// symbolic threshold invariant applies to the shipped logic.
    fn witness_exec_matches_spec_symbolically(
        c: i64,
        w: i64,
        m: Observed<bool>,
        p: Observed<ProtectionState>,
    ) {
        assert(classify_old_manual_exec(c, w, m, p) == classify_old_manual_spec(c, w, m, p));
    }

    /// EBS core: exact threshold both sides and reference exclusion.
    fn witness_ebs_exact_threshold_and_references() {
        assert(classify_unreferenced_ebs_exec(
            Observed::Known(0),
            Observed::Known(91),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(false),
        ) == CoreOutcome::Waste { age_days: 91 });
        assert(classify_unreferenced_ebs_exec(
            Observed::Known(1),
            Observed::Known(91),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(false),
        ) == CoreOutcome::BelowAgeThreshold { observed_age_days: 90 });
        assert(classify_unreferenced_ebs_exec(
            Observed::Known(0),
            Observed::Known(120),
            Observed::Known(true),
            Observed::Known(true),
            Observed::Known(false),
        ) == CoreOutcome::AmIReferenced);
        assert(classify_unreferenced_ebs_exec(
            Observed::Known(0),
            Observed::Known(120),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(true),
        ) == CoreOutcome::VolumeReferenced);
        assert(threshold_symbolic_either_side());
    }

    /// Out-of-range ages (created after window end) are invalid observations,
    /// never waste and never a zero-cost claim.
    fn witness_invalid_age_is_invalid_observation() {
        assert(classify_old_manual_exec(
            Observed::Known(100),
            Observed::Known(90),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::InvalidObservation {
            created_at_epoch_day: 100,
            window_end_epoch_day: 90,
        });
        assert(threshold_exact_created(100, 90));
        assert(threshold_exact_ebs(100, 90));
    }

    /// Protection produces an exclusion, never cleanup guidance.
    fn witness_protection_is_exclusion() {
        assert(classify_old_manual_exec(
            Observed::Known(0),
            Observed::Known(120),
            Observed::Known(true),
            Observed::Known(ProtectionState::LegalHold),
        ) == CoreOutcome::ExclusionProtected { state: ProtectionState::LegalHold });
        assert(classify_old_manual_exec(
            Observed::Known(0),
            Observed::Known(120),
            Observed::Known(true),
            Observed::Known(ProtectionState::VaultLock),
        ) == CoreOutcome::ExclusionProtected { state: ProtectionState::VaultLock });
    }

    /// Missing creation time is a distinct not-assessed outcome, never waste.
    fn witness_missing_creation_time_is_not_waste() {
        assert(classify_old_manual_exec(
            Observed::Missing,
            Observed::Known(120),
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingCreationTime);
        assert(classify_unreferenced_ebs_exec(
            Observed::Missing,
            Observed::Known(120),
            Observed::Known(true),
            Observed::Known(false),
            Observed::Known(false),
        ) == CoreOutcome::MissingCreationTime);
        assert(classify_old_manual_exec(
            Observed::Known(0),
            Observed::Missing,
            Observed::Known(true),
            Observed::Known(ProtectionState::Unprotected),
        ) == CoreOutcome::MissingWindowEnd);
    }
}