use super::{RdsExposureStatus, RdsExposureUnknownReason};
use inventory_core::inventory::ScopeOutcome;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) enum LifecycleProjectionState<Date> {
    Observed { date: Date },
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct ResourceLifecycleProjection<Resource, Date> {
    pub(super) resource: Resource,
    pub(super) state: LifecycleProjectionState<Date>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.resource == resource,
    match (date, result.state) {
        (Some(expected_date), LifecycleProjectionState::Observed { date: observed_date }) =>
            observed_date == expected_date,
        (None, LifecycleProjectionState::Unknown) => true,
        _ => false,
    },
))]
pub(super) fn project_lifecycle<Resource, Date>(
    resource: Resource,
    date: Option<Date>,
) -> ResourceLifecycleProjection<Resource, Date> {
    let state = match date {
        Some(date) => LifecycleProjectionState::Observed { date },
        None => LifecycleProjectionState::Unknown,
    };
    ResourceLifecycleProjection { resource, state }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (kind@ == "AWS::RDS::DBInstance"@ || kind@ == "AWS::RDS::DBCluster"@),
))]
pub(super) fn supported_resource_kind(kind: &str) -> bool {
    kind == "AWS::RDS::DBInstance" || kind == "AWS::RDS::DBCluster"
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (left_engine@ == right_engine@ && left_version@ == right_version@),
))]
pub(super) fn same_engine_version(
    left_engine: &str,
    left_version: &str,
    right_engine: &str,
    right_version: &str,
) -> bool {
    left_engine == right_engine && left_version == right_version
}

#[cfg_attr(
    flux,
    flux::sig(fn(left_year: i32, left_ordinal: u16, right_year: i32, right_ordinal: u16)
        -> bool[left_year < right_year || (left_year == right_year && left_ordinal < right_ordinal)])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (left_year < right_year || (left_year == right_year && left_ordinal < right_ordinal)),
))]
pub(super) fn date_precedes(
    left_year: i32,
    left_ordinal: u16,
    right_year: i32,
    right_ordinal: u16,
) -> bool {
    left_year < right_year || (left_year == right_year && left_ordinal < right_ordinal)
}

#[cfg_attr(
    flux,
    flux::sig(fn(left_year: i32, left_ordinal: u16, right_year: i32, right_ordinal: u16)
        -> bool[left_year < right_year || (left_year == right_year && left_ordinal <= right_ordinal)])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (left_year < right_year || (left_year == right_year && left_ordinal <= right_ordinal)),
))]
pub(super) fn date_on_or_before(
    left_year: i32,
    left_ordinal: u16,
    right_year: i32,
    right_ordinal: u16,
) -> bool {
    left_year < right_year || (left_year == right_year && left_ordinal <= right_ordinal)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    as_of_year: i32,
    as_of_ordinal: u16,
    milestone_year: i32,
    milestone_ordinal: u16,
    horizon_year: i32,
    horizon_ordinal: u16,
) -> bool[
    (as_of_year < milestone_year
        || (as_of_year == milestone_year && as_of_ordinal <= milestone_ordinal))
        && (milestone_year < horizon_year
            || (milestone_year == horizon_year && milestone_ordinal <= horizon_ordinal))
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (
        (as_of_year < milestone_year
            || (as_of_year == milestone_year && as_of_ordinal <= milestone_ordinal))
        && (milestone_year < horizon_year
            || (milestone_year == horizon_year && milestone_ordinal <= horizon_ordinal))
    ),
))]
pub(super) fn date_within_horizon(
    as_of_year: i32,
    as_of_ordinal: u16,
    milestone_year: i32,
    milestone_ordinal: u16,
    horizon_year: i32,
    horizon_ordinal: u16,
) -> bool {
    date_on_or_before(as_of_year, as_of_ordinal, milestone_year, milestone_ordinal)
        && date_on_or_before(
            milestone_year,
            milestone_ordinal,
            horizon_year,
            horizon_ordinal,
        )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    duplicate: bool,
    has_standard: bool,
    has_extended: bool,
    support_window_valid: bool,
) -> Option<RdsExposureUnknownReason[if duplicate { 1 } else if !has_standard && !has_extended { 0 } else { 2 }]>
    [duplicate || (!has_standard && !has_extended) || !has_standard || !has_extended || !support_window_valid]
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Some(RdsExposureUnknownReason::NoMatchingLifecycle) =>
            !duplicate && !has_standard && !has_extended,
        Some(RdsExposureUnknownReason::AmbiguousMilestone) => duplicate,
        Some(RdsExposureUnknownReason::InvalidSupportWindow) =>
            !duplicate && (has_standard || has_extended)
                && (!has_standard || !has_extended || !support_window_valid),
        None => !duplicate && has_standard && has_extended && support_window_valid,
    },
))]
pub(super) fn lifecycle_unknown_reason(
    duplicate: bool,
    has_standard: bool,
    has_extended: bool,
    support_window_valid: bool,
) -> Option<RdsExposureUnknownReason> {
    if duplicate {
        Some(RdsExposureUnknownReason::AmbiguousMilestone)
    } else if !has_standard && !has_extended {
        Some(RdsExposureUnknownReason::NoMatchingLifecycle)
    } else if !has_standard || !has_extended || !support_window_valid {
        Some(RdsExposureUnknownReason::InvalidSupportWindow)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    coverage: ScopeOutcome[@scope],
    has_unknowns: bool,
    has_issue: bool,
) -> RdsExposureStatus[
    if has_unknowns || has_issue { 2 } else if scope == ScopeOutcome::Complete { 0 } else { 1 }
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        RdsExposureStatus::Unknown => has_unknowns || has_issue,
        RdsExposureStatus::Complete =>
            coverage == ScopeOutcome::Complete && !has_unknowns && !has_issue,
        RdsExposureStatus::Incomplete =>
            coverage != ScopeOutcome::Complete && !has_unknowns && !has_issue,
    },
))]
pub(super) fn report_status(
    coverage: ScopeOutcome,
    has_unknowns: bool,
    has_issue: bool,
) -> RdsExposureStatus {
    if has_unknowns || has_issue {
        RdsExposureStatus::Unknown
    } else if matches!(coverage, ScopeOutcome::Complete) {
        RdsExposureStatus::Complete
    } else {
        RdsExposureStatus::Incomplete
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(status: RdsExposureStatus[@state], no_exposures: bool) -> bool[
    state == 0 && no_exposures
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (status == RdsExposureStatus::Complete && no_exposures),
))]
pub(super) fn absence_asserted(
    status: RdsExposureStatus,
    no_exposures: bool,
) -> bool {
    match status {
        RdsExposureStatus::Complete => no_exposures,
        RdsExposureStatus::Incomplete | RdsExposureStatus::Unknown => false,
    }
}

