use vstd::prelude::*;

use super::{
    CoreOutcome, DUPLICATE_SCHEDULE_COUNT, DUPLICATE_SCHEDULE_LOOKBACK_DAYS, Observed,
    ProtectionState, STALE_AMI_AGE_DAYS,
};

verus! {

pub open spec fn age_from_spec(day: i64, window_end: i64) -> Option<i64> {
    let age = window_end as int - day as int;
    if age >= 0 && age <= i64::MAX as int {
        Some(age as i64)
    } else {
        None
    }
}

pub open spec fn classify_empty_chain_spec(
    start: i64,
    end: i64,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match protection {
        Observed::Known(ProtectionState::Unprotected) => match age_from_spec(start, end) {
            Some(age) => CoreOutcome::Waste { age_days: age },
            None => CoreOutcome::ArithmeticOverflow,
        },
        Observed::Known(state) => CoreOutcome::ExclusionProtected { state },
        Observed::Missing | Observed::Partial => CoreOutcome::MissingProtectionState,
    }
}

pub open spec fn classify_newest_known_spec(
    day: i64,
    start: i64,
    end: i64,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    if day > end {
        CoreOutcome::InvalidObservation {
            newest_epoch_day: day,
            lookback_epoch_day: start,
        }
    } else {
        match age_from_spec(day, end) {
            Some(age) => match protection {
                Observed::Known(ProtectionState::Unprotected)
                    if age >= STALE_AMI_AGE_DAYS =>
                {
                    CoreOutcome::Waste { age_days: age }
                }
                Observed::Known(ProtectionState::Unprotected) => {
                    CoreOutcome::BelowAgeThreshold { newest_age_days: age }
                }
                Observed::Known(state) => CoreOutcome::ExclusionProtected { state },
                Observed::Missing | Observed::Partial => CoreOutcome::MissingProtectionState,
            },
            None => CoreOutcome::ArithmeticOverflow,
        }
    }
}

pub open spec fn classify_newest_snapshot_spec(
    newest: Observed<i64>,
    start: i64,
    end: i64,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match newest {
        Observed::Known(day) => classify_newest_known_spec(day, start, end, protection),
        Observed::Missing | Observed::Partial => CoreOutcome::MissingNewestSnapshot,
    }
}

pub open spec fn classify_complete_chain_spec(
    newest: Observed<i64>,
    start: i64,
    end: i64,
    nonempty: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match nonempty {
        Observed::Known(false) => classify_empty_chain_spec(start, end, protection),
        Observed::Known(true) => {
            classify_newest_snapshot_spec(newest, start, end, protection)
        }
        Observed::Missing | Observed::Partial => CoreOutcome::MissingChainEntries,
    }
}

pub open spec fn classify_stale_ami_spec(
    newest_epoch_day: Observed<i64>,
    window_start: Observed<i64>,
    window_end: Observed<i64>,
    chain_complete: Observed<bool>,
    chain_nonempty: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match (window_start, window_end) {
        (Observed::Known(start), Observed::Known(end)) if start <= end => {
            if end as int - start as int < STALE_AMI_AGE_DAYS as int {
                return CoreOutcome::IncompleteChainCoverage { window_end_epoch_day: end };
            }
            match chain_complete {
                Observed::Known(true) => classify_complete_chain_spec(
                    newest_epoch_day,
                    start,
                    end,
                    chain_nonempty,
                    protection,
                ),
                Observed::Known(false) => CoreOutcome::IncompleteChainCoverage {
                    window_end_epoch_day: end,
                },
                Observed::Missing | Observed::Partial => CoreOutcome::MissingChainCompleteness,
            }
        }
        (Observed::Known(start), Observed::Known(end)) => {
            CoreOutcome::InvalidObservation {
                newest_epoch_day: start,
                lookback_epoch_day: end,
            }
        }
        (Observed::Missing | Observed::Partial, _) => return CoreOutcome::MissingChainWindowStart,
        (_, Observed::Missing | Observed::Partial) => return CoreOutcome::MissingChainWindowEnd,
    }
}

pub open spec fn classify_duplicate_schedules_spec(
    window_start: Observed<i64>,
    window_end: Observed<i64>,
    entries_complete: Observed<bool>,
    schedules_complete: Observed<bool>,
    schedule_value: Observed<bool>,
    occurrence_count: Observed<i64>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    let (start, end) = match (window_start, window_end) {
        (Observed::Known(start), Observed::Known(end)) if start <= end => (start, end),
        (Observed::Known(start), Observed::Known(end)) => return CoreOutcome::InvalidObservation {
            newest_epoch_day: start,
            lookback_epoch_day: end,
        },
        (Observed::Missing | Observed::Partial, _) => return CoreOutcome::MissingPlanWindowStart,
        (_, Observed::Missing | Observed::Partial) => return CoreOutcome::MissingBackupPlanWindowEnd,
    };
    if end as int - start as int < DUPLICATE_SCHEDULE_LOOKBACK_DAYS as int {
        return CoreOutcome::IncompletePlanCoverage { window_end_epoch_day: end };
    }
    match entries_complete {
        Observed::Missing | Observed::Partial => CoreOutcome::MissingBackupPlanEntries,
        Observed::Known(false) => CoreOutcome::IncompletePlanCoverage { window_end_epoch_day: end },
        Observed::Known(true) => match schedules_complete {
            Observed::Missing | Observed::Partial => CoreOutcome::MissingBackupPlanSchedules,
            Observed::Known(false) => CoreOutcome::IncompleteScheduleCoverage { window_end_epoch_day: end },
            Observed::Known(true) => match schedule_value {
                Observed::Missing | Observed::Partial => CoreOutcome::MissingScheduleValue,
                Observed::Known(false) => CoreOutcome::DistinctScheduleValue,
                Observed::Known(true) => match occurrence_count {
                    Observed::Missing | Observed::Partial => CoreOutcome::MissingDuplicateCount,
                    Observed::Known(n) if n < 1 => CoreOutcome::InvalidObservation {
                        newest_epoch_day: n,
                        lookback_epoch_day: 1,
                    },
                    Observed::Known(n) if n < DUPLICATE_SCHEDULE_COUNT => {
                        CoreOutcome::UniqueSchedule { occurrence_count: n }
                    },
                    Observed::Known(_) => match protection {
                        Observed::Missing | Observed::Partial => CoreOutcome::MissingProtectionState,
                        Observed::Known(ProtectionState::Unprotected) => CoreOutcome::Waste { age_days: 0 },
                        Observed::Known(state) => CoreOutcome::ExclusionProtected { state },
                    },
                },
            },
        },
    }
}

} // verus!
