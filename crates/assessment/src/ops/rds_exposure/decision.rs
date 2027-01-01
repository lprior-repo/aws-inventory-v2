#[cfg(inventory_verus)]
use super::{CalendarDate, RdsDeployment, RdsExposure};
use super::{MilestoneKind, RdsExposureStatus, RdsExposureUnknownReason, RdsMilestone};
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
        Some(present_date) => LifecycleProjectionState::Observed { date: present_date },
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

#[derive(Clone, Copy, Default)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct LifecycleMilestones<'calendar> {
    pub(super) standard: Option<&'calendar RdsMilestone>,
    pub(super) extended: Option<&'calendar RdsMilestone>,
    pub(super) duplicate: bool,
}

impl<'calendar> LifecycleMilestones<'calendar> {
    pub(super) fn record(&mut self, milestone: &'calendar RdsMilestone) {
        match milestone.kind() {
            MilestoneKind::StandardSupportEnd => {
                if self.standard.is_some() {
                    self.duplicate = true;
                } else {
                    self.standard = Some(milestone);
                }
            }
            MilestoneKind::ExtendedSupportEnd => {
                if self.extended.is_some() {
                    self.duplicate = true;
                } else {
                    self.extended = Some(milestone);
                }
            }
            MilestoneKind::Deprecation | MilestoneKind::Block => {}
        }
    }
}

#[derive(Clone, Copy)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct LifecycleIndex<'calendar> {
    pub(super) engine: &'calendar super::EngineId,
    pub(super) version: &'calendar super::EngineVersion,
    pub(super) milestones: LifecycleMilestones<'calendar>,
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (
        same_engine_version(
            deployment.engine.as_str(),
            deployment.version.as_str(),
            milestone.engine().as_str(),
            milestone.version().as_str(),
        )
        && super::milestone_in_horizon(as_of, horizon_end, milestone.date())
        && (milestone.kind() == MilestoneKind::StandardSupportEnd
            || milestone.kind() == MilestoneKind::ExtendedSupportEnd)
    ),
))]
pub(super) fn milestone_is_exposure_candidate(
    deployment: &RdsDeployment<'_>,
    milestone: &RdsMilestone,
    as_of: CalendarDate,
    horizon_end: Option<CalendarDate>,
) -> bool {
    same_engine_version(
        deployment.engine.as_str(),
        deployment.version.as_str(),
        milestone.engine().as_str(),
        milestone.version().as_str(),
    ) && super::milestone_in_horizon(as_of, horizon_end, milestone.date())
        && (milestone.kind() == MilestoneKind::StandardSupportEnd
            || milestone.kind() == MilestoneKind::ExtendedSupportEnd)
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (
        milestone_is_exposure_candidate(deployment, milestone, as_of, horizon_end)
        && exposure.resource == deployment.resource
        && exposure.engine == deployment.engine
        && exposure.version == deployment.version
        && exposure.milestone_kind == milestone.kind()
        && exposure.milestone_date == milestone.date()
        && exposure.milestone_source_id@ == milestone.source_id()@
    ),
))]
pub(super) fn exposure_matches_input(
    exposure: &RdsExposure<'_, '_>,
    deployment: &RdsDeployment<'_>,
    milestone: &RdsMilestone,
    as_of: CalendarDate,
    horizon_end: Option<CalendarDate>,
) -> bool {
    milestone_is_exposure_candidate(deployment, milestone, as_of, horizon_end)
        && exposure.resource == deployment.resource
        && exposure.engine == deployment.engine
        && exposure.version == deployment.version
        && exposure.milestone_kind == milestone.kind()
        && exposure.milestone_date == milestone.date()
        && exposure.milestone_source_id == milestone.source_id()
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

pub(super) fn compare_engine_version(
    left_engine: &str,
    left_version: &str,
    right_engine: &str,
    right_version: &str,
) -> std::cmp::Ordering {
    left_engine
        .cmp(right_engine)
        .then_with(|| left_version.cmp(right_version))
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
pub(super) fn absence_asserted(status: RdsExposureStatus, no_exposures: bool) -> bool {
    match status {
        RdsExposureStatus::Complete => no_exposures,
        RdsExposureStatus::Incomplete | RdsExposureStatus::Unknown => false,
    }
}
