use super::{RdsExposureStatus, RdsExposureUnknownReason};
use inventory_core::inventory::ScopeOutcome;

#[cfg(inventory_verus)]
use super::{RdsDeployment, exposure_for_milestone, milestone_in_horizon, same_engine_version};
#[cfg(inventory_verus)]
use crate::ops::calendar::CalendarDate;
#[cfg(inventory_verus)]
use crate::ops::rds_lifecycle::RdsMilestone;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(kind: &str) -> bool[kind == "AWS::RDS::DBInstance" || kind == "AWS::RDS::DBCluster"]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (kind@ == "AWS::RDS::DBInstance"@ || kind@ == "AWS::RDS::DBCluster"@),
))]
pub(super) fn supported_resource_kind(kind: &str) -> bool {
    kind == "AWS::RDS::DBInstance" || kind == "AWS::RDS::DBCluster"
}

#[cfg_attr(flux, flux::sig(fn(
    left_engine: &str,
    left_version: &str,
    right_engine: &str,
    right_version: &str,
) -> bool[left_engine == right_engine && left_version == right_version]))]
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
    coverage: ScopeOutcome,
    has_unknowns: bool,
    has_issue: bool,
) -> RdsExposureStatus[
    if has_unknowns || has_issue { 2 } else if coverage == ScopeOutcome::Complete { 0 } else { 1 }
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
    } else if coverage == ScopeOutcome::Complete {
        RdsExposureStatus::Complete
    } else {
        RdsExposureStatus::Incomplete
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(status: RdsExposureStatus, no_exposures: bool) -> bool[
    status == RdsExposureStatus::Complete && no_exposures
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (status == RdsExposureStatus::Complete && no_exposures),
))]
pub(super) fn absence_asserted(
    status: RdsExposureStatus,
    no_exposures: bool,
) -> bool {
    status == RdsExposureStatus::Complete && no_exposures
}

#[cfg(inventory_verus)]
verus! {
    proof fn lifecycle_classification_is_exhaustive(
        duplicate: bool,
        has_standard: bool,
        has_extended: bool,
        support_window_valid: bool,
    ) {
        let reason = lifecycle_unknown_reason(
            duplicate,
            has_standard,
            has_extended,
            support_window_valid,
        );
        if duplicate {
            assert(reason == Some(RdsExposureUnknownReason::AmbiguousMilestone));
        } else if !has_standard && !has_extended {
            assert(reason == Some(RdsExposureUnknownReason::NoMatchingLifecycle));
        } else if !has_standard || !has_extended || !support_window_valid {
            assert(reason == Some(RdsExposureUnknownReason::InvalidSupportWindow));
        } else {
            assert(reason.is_none());
        }
    }

    proof fn exact_engine_and_version_are_both_required() {
        assert(same_engine_version("mysql", "8.4", "mysql", "8.4"));
        assert(!same_engine_version("mysql", "8.4", "mysql", "8.0"));
        assert(!same_engine_version("mysql", "8.4", "postgres", "8.4"));
    }

    proof fn horizon_boundaries_are_inclusive() {
        assert(date_within_horizon(2031, 95, 2031, 95, 2031, 125));
        assert(date_within_horizon(2031, 95, 2031, 125, 2031, 125));
        assert(!date_within_horizon(2031, 95, 2031, 126, 2031, 125));
        assert(!date_within_horizon(2031, 95, 2031, 94, 2031, 125));
    }

    proof fn matching_milestone_publishes_resource_and_date<'resource, 'calendar>(
        deployment: &'resource RdsDeployment<'resource>,
        milestone: &'calendar RdsMilestone,
        as_of: CalendarDate,
        horizon_end: Option<CalendarDate>,
    )
        requires
            same_engine_version(
                deployment.engine().as_str(),
                deployment.version().as_str(),
                milestone.engine().as_str(),
                milestone.version().as_str(),
            ),
            milestone_in_horizon(as_of, horizon_end, milestone.date()),
        ensures
            match exposure_for_milestone(deployment, milestone, as_of, horizon_end) {
                Some(exposure) => exposure.resource == deployment.resource()
                    && exposure.engine == deployment.engine()
                    && exposure.version == deployment.version()
                    && exposure.milestone_kind == milestone.kind()
                    && exposure.milestone_date == milestone.date()
                    && exposure.milestone_source_id@ == milestone.source_id()@,
                None => false,
            },
    {
        let exposure = exposure_for_milestone(deployment, milestone, as_of, horizon_end);
        match exposure {
            Some(exposure) => {
                assert(exposure.resource == deployment.resource());
                assert(exposure.engine == deployment.engine());
                assert(exposure.version == deployment.version());
                assert(exposure.milestone_kind == milestone.kind());
                assert(exposure.milestone_date == milestone.date());
                assert(exposure.milestone_source_id@ == milestone.source_id()@);
            }
            None => assert(false),
        }
    }

    proof fn incomplete_coverage_never_asserts_absence() {
        let status = report_status(ScopeOutcome::Partial, false, false);
        assert(status == RdsExposureStatus::Incomplete);
        assert(!absence_asserted(status, true));
    }

    proof fn unknown_lifecycle_never_asserts_absence() {
        let status = report_status(ScopeOutcome::Complete, true, false);
        assert(status == RdsExposureStatus::Unknown);
        assert(!absence_asserted(status, true));
    }

    proof fn missing_lifecycle_is_unknown() {
        let reason = lifecycle_unknown_reason(false, false, false, true);
        assert(reason == Some(RdsExposureUnknownReason::NoMatchingLifecycle));
        let status = report_status(ScopeOutcome::Complete, reason.is_some(), false);
        assert(status == RdsExposureStatus::Unknown);
    }
}
