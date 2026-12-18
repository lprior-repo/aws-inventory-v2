use super::calendar::{CalendarDate, MilestoneKind};
use super::maintenance_calendar::MAX_CALENDAR_ENTRIES;
use super::rds_lifecycle::{EngineId, EngineVersion, RdsMilestone};
use self::decision::{
    absence_asserted, date_on_or_before, date_precedes, date_within_horizon,
    lifecycle_unknown_reason, report_status, same_engine_version,
};
use inventory_core::inventory::{ResourceKey, ScopeOutcome};
use time::Duration;

#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;
#[cfg(kani)]
mod proofs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub enum RdsExposureStatus {
    #[cfg_attr(flux, flux::variant(RdsExposureStatus[0]))]
    Complete,
    #[cfg_attr(flux, flux::variant(RdsExposureStatus[1]))]
    Incomplete,
    #[cfg_attr(flux, flux::variant(RdsExposureStatus[2]))]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(reason: int))]
pub enum RdsExposureUnknownReason {
    #[cfg_attr(flux, flux::variant(RdsExposureUnknownReason[0]))]
    NoMatchingLifecycle,
    #[cfg_attr(flux, flux::variant(RdsExposureUnknownReason[1]))]
    AmbiguousMilestone,
    #[cfg_attr(flux, flux::variant(RdsExposureUnknownReason[2]))]
    InvalidSupportWindow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(issue: int))]
pub enum RdsExposureReportIssue {
    #[cfg_attr(flux, flux::variant(RdsExposureReportIssue[0]))]
    InputLimitExceeded,
    #[cfg_attr(flux, flux::variant(RdsExposureReportIssue[1]))]
    Allocation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum RdsDeploymentError {
    UnsupportedResourceKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct RdsDeployment<'a> {
    resource: &'a ResourceKey,
    engine: &'a EngineId,
    version: &'a EngineVersion,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> RdsDeployment<'a> {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        match result {
            Ok(deployment) => deployment.resource == resource
                && deployment.engine == engine
                && deployment.version == version,
            Err(RdsDeploymentError::UnsupportedResourceKind) =>
                !decision::supported_resource_kind(resource.kind.as_str()),
        },
    ))]
    pub fn new(
        resource: &'a ResourceKey,
        engine: &'a EngineId,
        version: &'a EngineVersion,
    ) -> Result<Self, RdsDeploymentError> {
        if decision::supported_resource_kind(resource.kind.as_str()) {
            Ok(Self {
                resource,
                engine,
                version,
            })
        } else {
            Err(RdsDeploymentError::UnsupportedResourceKind)
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.resource))]
    pub fn resource(&self) -> &'a ResourceKey {
        self.resource
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.engine))]
    pub fn engine(&self) -> &'a EngineId {
        self.engine
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.version))]
    pub fn version(&self) -> &'a EngineVersion {
        self.version
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsExposure<'resource, 'calendar> {
    pub resource: &'resource ResourceKey,
    pub engine: &'resource EngineId,
    pub version: &'resource EngineVersion,
    pub milestone_kind: MilestoneKind,
    pub milestone_date: CalendarDate,
    pub milestone_source_id: &'calendar str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsUnknownLifecycle<'resource> {
    pub resource: &'resource ResourceKey,
    pub engine: &'resource EngineId,
    pub version: &'resource EngineVersion,
    pub reason: RdsExposureUnknownReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(state: int, exposure_count: int, unknown_count: int, has_issue: bool, absence: bool))]
#[cfg_attr(flux, flux::invariant(0 <= state && state <= 2))]
#[cfg_attr(flux, flux::invariant((state == 2) == (unknown_count > 0 || has_issue)))]
#[cfg_attr(flux, flux::invariant(has_issue ==> exposure_count == 0))]
#[cfg_attr(flux, flux::invariant(unknown_count > 0 ==> exposure_count == 0))]
#[cfg_attr(flux, flux::invariant(absence == (state == 0 && exposure_count == 0)))]
pub struct RdsExposureReport<'resource, 'calendar> {
    #[cfg_attr(flux, flux::field(RdsExposureStatus[state]))]
    pub status: RdsExposureStatus,
    pub coverage: ScopeOutcome,
    #[cfg_attr(flux, flux::field(Vec<RdsExposure<'resource, 'calendar>>[exposure_count]))]
    pub exposures: Vec<RdsExposure<'resource, 'calendar>>,
    #[cfg_attr(flux, flux::field(Vec<RdsUnknownLifecycle<'resource>>[unknown_count]))]
    pub unknowns: Vec<RdsUnknownLifecycle<'resource>>,
    #[cfg_attr(flux, flux::field(Option<RdsExposureReportIssue>[has_issue]))]
    pub issue: Option<RdsExposureReportIssue>,
    #[cfg_attr(flux, flux::field(bool[absence]))]
    pub absence_asserted: bool,
}

#[cfg_attr(flux, flux::sig(fn(
    resources: &[RdsDeployment<'resource>],
    calendar: &[RdsMilestone],
    as_of: CalendarDate,
    horizon_days: u16,
    coverage: ScopeOutcome,
) -> RdsExposureReport<'resource, 'calendar>{
    v: v.state == if v.unknown_count > 0 || v.has_issue {
        2
    } else if coverage == ScopeOutcome::Complete {
        0
    } else {
        1
    }
}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.coverage == coverage,
    result.status == report_status(
        coverage,
        result.unknowns@.len() > 0,
        result.issue.is_some(),
    ),
    result.absence_asserted == absence_asserted(
        result.status,
        result.exposures@.len() == 0,
    ),
    result.issue.is_some() ==> result.exposures@.len() == 0,
    result.unknowns@.len() > 0 ==> result.exposures@.len() == 0,
    result.status == RdsExposureStatus::Complete ==>
        coverage == ScopeOutcome::Complete
        && result.unknowns@.len() == 0
        && result.issue.is_none(),
    result.status == RdsExposureStatus::Incomplete ==>
        coverage != ScopeOutcome::Complete
        && result.unknowns@.len() == 0
        && result.issue.is_none(),
    coverage != ScopeOutcome::Complete ==> !result.absence_asserted,
))]
pub fn assess_rds_exposure<'resource, 'calendar>(
    resources: &'resource [RdsDeployment<'resource>],
    calendar: &'calendar [RdsMilestone],
    as_of: CalendarDate,
    horizon_days: u16,
    coverage: ScopeOutcome,
) -> RdsExposureReport<'resource, 'calendar> {
    if resources.len() > MAX_CALENDAR_ENTRIES || calendar.len() > MAX_CALENDAR_ENTRIES {
        return report_with_issue(coverage, RdsExposureReportIssue::InputLimitExceeded);
    }

    let horizon_end = as_of.checked_add(Duration::days(i64::from(horizon_days)));
    let mut exposures = Vec::new();
    let mut unknowns = Vec::new();

    for deployment in resources {
        let mut standard = None;
        let mut extended = None;
        let mut duplicate = false;
        for milestone in calendar {
            if !same_engine_version(
                deployment.engine.as_str(),
                deployment.version.as_str(),
                milestone.engine().as_str(),
                milestone.version().as_str(),
            ) {
                continue;
            }
            match milestone.kind() {
                MilestoneKind::StandardSupportEnd => {
                    if standard.is_some() {
                        duplicate = true;
                    } else {
                        standard = Some(milestone);
                    }
                }
                MilestoneKind::ExtendedSupportEnd => {
                    if extended.is_some() {
                        duplicate = true;
                    } else {
                        extended = Some(milestone);
                    }
                }
                MilestoneKind::Deprecation | MilestoneKind::Block => {}
            }
        }

        let support_window_valid = standard.zip(extended).is_some_and(|(start, end)| {
            let start_date = start.date();
            let end_date = end.date();
            date_precedes(
                start_date.year(),
                start_date.ordinal(),
                end_date.year(),
                end_date.ordinal(),
            )
        });
        let reason = lifecycle_unknown_reason(
            duplicate,
            standard.is_some(),
            extended.is_some(),
            support_window_valid,
        );

        if let Some(reason) = reason {
            if unknowns.try_reserve(1).is_err() {
                return report_with_issue(coverage, RdsExposureReportIssue::Allocation);
            }
            unknowns.push(RdsUnknownLifecycle {
                resource: deployment.resource,
                engine: deployment.engine,
                version: deployment.version,
                reason,
            });
            continue;
        }

        if let Some(milestone) = standard
            && let Some(exposure) = exposure_for_milestone(
                deployment,
                milestone,
                as_of,
                horizon_end,
            )
        {
            if exposures.try_reserve(1).is_err() {
                return report_with_issue(coverage, RdsExposureReportIssue::Allocation);
            }
            exposures.push(exposure);
        }
        if let Some(milestone) = extended
            && let Some(exposure) = exposure_for_milestone(
                deployment,
                milestone,
                as_of,
                horizon_end,
            )
        {
            if exposures.try_reserve(1).is_err() {
                return report_with_issue(coverage, RdsExposureReportIssue::Allocation);
            }
            exposures.push(exposure);
        }
    }

    let has_unknowns = !unknowns.is_empty();
    if has_unknowns {
        exposures.clear();
    }
    let status = report_status(coverage, has_unknowns, false);
    let no_exposures = exposures.is_empty();
    RdsExposureReport {
        status,
        coverage,
        exposures,
        unknowns,
        issue: None,
        absence_asserted: absence_asserted(status, no_exposures),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match horizon_end {
        Some(end) => date_on_or_before(
            as_of.year(),
            as_of.ordinal(),
            milestone_date.year(),
            milestone_date.ordinal(),
        ) && date_on_or_before(
            milestone_date.year(),
            milestone_date.ordinal(),
            end.year(),
            end.ordinal(),
        ),
        None => date_on_or_before(
            as_of.year(),
            as_of.ordinal(),
            milestone_date.year(),
            milestone_date.ordinal(),
        ),
    },
))]
fn milestone_in_horizon(
    as_of: CalendarDate,
    horizon_end: Option<CalendarDate>,
    milestone_date: CalendarDate,
) -> bool {
    match horizon_end {
        Some(end) => date_within_horizon(
            as_of.year(),
            as_of.ordinal(),
            milestone_date.year(),
            milestone_date.ordinal(),
            end.year(),
            end.ordinal(),
        ),
        None => date_on_or_before(
            as_of.year(),
            as_of.ordinal(),
            milestone_date.year(),
            milestone_date.ordinal(),
        ),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.resource == deployment.resource,
    result.engine == deployment.engine,
    result.version == deployment.version,
    result.milestone_kind == milestone.kind(),
    result.milestone_date == milestone.date(),
    result.milestone_source_id@ == milestone.source_id()@,
))]
#[cfg_attr(flux, flux::sig(fn(
    deployment: &RdsDeployment<'resource>,
    milestone: &RdsMilestone,
) -> RdsExposure<'resource, 'calendar>))]
fn exposure_for<'resource, 'calendar>(
    deployment: &'resource RdsDeployment<'resource>,
    milestone: &'calendar RdsMilestone,
) -> RdsExposure<'resource, 'calendar> {
    RdsExposure {
        resource: deployment.resource,
        engine: deployment.engine,
        version: deployment.version,
        milestone_kind: milestone.kind(),
        milestone_date: milestone.date(),
        milestone_source_id: milestone.source_id(),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (
        same_engine_version(
            deployment.engine.as_str(),
            deployment.version.as_str(),
            milestone.engine().as_str(),
            milestone.version().as_str(),
        )
        && milestone_in_horizon(as_of, horizon_end, milestone.date())
    ),
    match result {
        Some(exposure) => exposure.resource == deployment.resource
            && exposure.engine == deployment.engine
            && exposure.version == deployment.version
            && exposure.milestone_kind == milestone.kind()
            && exposure.milestone_date == milestone.date()
            && exposure.milestone_source_id@ == milestone.source_id()@,
        None => true,
    },
))]
#[cfg_attr(flux, flux::sig(fn(
    deployment: &RdsDeployment<'resource>,
    milestone: &RdsMilestone,
    as_of: CalendarDate,
    horizon_end: Option<CalendarDate>,
) -> Option<RdsExposure<'resource, 'calendar>>[
    same_engine_version(
        deployment.engine().as_str(),
        deployment.version().as_str(),
        milestone.engine().as_str(),
        milestone.version().as_str(),
    ) && milestone_in_horizon(as_of, horizon_end, milestone.date())
]))]
fn exposure_for_milestone<'resource, 'calendar>(
    deployment: &'resource RdsDeployment<'resource>,
    milestone: &'calendar RdsMilestone,
    as_of: CalendarDate,
    horizon_end: Option<CalendarDate>,
) -> Option<RdsExposure<'resource, 'calendar>> {
    if same_engine_version(
        deployment.engine.as_str(),
        deployment.version.as_str(),
        milestone.engine().as_str(),
        milestone.version().as_str(),
    ) && milestone_in_horizon(as_of, horizon_end, milestone.date())
    {
        Some(exposure_for(deployment, milestone))
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.coverage == coverage,
    result.status == RdsExposureStatus::Unknown,
    result.issue == Some(issue),
    result.exposures@.len() == 0,
    result.unknowns@.len() == 0,
    !result.absence_asserted,
))]
fn report_with_issue<'resource, 'calendar>(
    coverage: ScopeOutcome,
    issue: RdsExposureReportIssue,
) -> RdsExposureReport<'resource, 'calendar> {
    let status = report_status(coverage, false, true);
    RdsExposureReport {
        status,
        coverage,
        exposures: Vec::new(),
        unknowns: Vec::new(),
        issue: Some(issue),
        absence_asserted: absence_asserted(status, true),
    }
}
