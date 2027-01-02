use self::decision::{
    absence_asserted, date_on_or_before, date_precedes, date_within_horizon,
    lifecycle_unknown_reason, report_status, same_engine_version,
};
use super::calendar::{CalendarDate, MilestoneKind};
use super::maintenance_calendar::MAX_CALENDAR_ENTRIES;
use super::o24::{
    AssessmentInputError, ConditionalReason, ExtendedSupportAssessment, ExtendedSupportRequest,
    assess_extended_support,
};
use super::rds_lifecycle::{EngineId, EngineVersion, RdsMilestone};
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
    #[must_use]
    pub fn resource(&self) -> &'a ResourceKey {
        self.resource
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.engine))]
    #[must_use]
    pub fn engine(&self) -> &'a EngineId {
        self.engine
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.version))]
    #[must_use]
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

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct RdsCostReport<'a> {
        lifecycle: RdsExposureReport<'a, 'a> => const_borrow &RdsExposureReport<'a, 'a>,
        extended_support: ExtendedSupportAssessment<'a> => const_borrow &ExtendedSupportAssessment<'a>,
        calendar: Vec<&'a RdsMilestone>,
    }
}

impl<'a> RdsCostReport<'a> {
    pub fn lifecycle_milestones(&self) -> impl ExactSizeIterator<Item = &'a RdsMilestone> + '_ {
        self.calendar.iter().copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RdsCostReportError {
    #[error("extended support request refers to a different RDS deployment")]
    DeploymentMismatch,
    #[error(transparent)]
    Assessment(#[from] AssessmentInputError),
    #[error("RDS cost report allocation failed")]
    Allocation,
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
    forall|ei: int| 0 <= ei < result.exposures@.len() ==>
        exists|ri: int, mi: int|
            0 <= ri < resources@.len()
            && 0 <= mi < calendar@.len()
            && decision::exposure_matches_input(
                &result.exposures@[ei],
                &resources@[ri],
                &calendar@[mi],
                as_of,
                horizon_end(as_of, horizon_days),
            ),
    (result.issue.is_none() && result.unknowns@.len() == 0) ==>
        forall|ri: int, mi: int|
            (0 <= ri < resources@.len()
                && 0 <= mi < calendar@.len()
                && decision::milestone_is_exposure_candidate(
                    &resources@[ri],
                    &calendar@[mi],
                    as_of,
                    horizon_end(as_of, horizon_days),
                ))
            ==> exists|ei: int| 0 <= ei < result.exposures@.len()
                && decision::exposure_matches_input(
                    &result.exposures@[ei],
                    &resources@[ri],
                    &calendar@[mi],
                    as_of,
                    horizon_end(as_of, horizon_days),
                ),
))]
#[must_use]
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

    let indexed_calendar = match index_calendar(calendar) {
        Ok(indexed) => indexed,
        Err(issue) => return report_with_issue(coverage, issue),
    };
    let horizon_end = horizon_end(as_of, horizon_days);
    let mut accumulated = ExposureAccumulation::default();
    for deployment in resources {
        if let Err(issue) = assess_deployment(
            deployment,
            &indexed_calendar,
            as_of,
            horizon_end,
            &mut accumulated,
        ) {
            return report_with_issue(coverage, issue);
        }
    }
    finish_report(coverage, &mut accumulated)
}

#[derive(Default)]
struct ExposureAccumulation<'resource, 'calendar> {
    exposures: Vec<RdsExposure<'resource, 'calendar>>,
    unknowns: Vec<RdsUnknownLifecycle<'resource>>,
}

fn index_calendar(
    calendar: &[RdsMilestone],
) -> Result<Vec<decision::LifecycleIndex<'_>>, RdsExposureReportIssue> {
    let mut sorted_calendar: Vec<(&RdsMilestone, usize)> = Vec::new();
    sorted_calendar
        .try_reserve(calendar.len())
        .map_err(|_| RdsExposureReportIssue::Allocation)?;
    sorted_calendar.extend(
        calendar
            .iter()
            .enumerate()
            .map(|(index, milestone)| (milestone, index)),
    );
    sorted_calendar.sort_unstable_by(|(left, left_index), (right, right_index)| {
        decision::compare_engine_version(
            left.engine().as_str(),
            left.version().as_str(),
            right.engine().as_str(),
            right.version().as_str(),
        )
        .then_with(|| left_index.cmp(right_index))
    });
    let mut indexed_calendar: Vec<decision::LifecycleIndex<'_>> = Vec::new();
    indexed_calendar
        .try_reserve(calendar.len())
        .map_err(|_| RdsExposureReportIssue::Allocation)?;
    for (milestone, _) in sorted_calendar {
        if let Some(indexed) = indexed_calendar.last_mut()
            && decision::same_engine_version(
                indexed.engine.as_str(),
                indexed.version.as_str(),
                milestone.engine().as_str(),
                milestone.version().as_str(),
            )
        {
            indexed.milestones.record(milestone);
        } else {
            let mut milestones = decision::LifecycleMilestones::default();
            milestones.record(milestone);
            indexed_calendar.push(decision::LifecycleIndex {
                engine: milestone.engine(),
                version: milestone.version(),
                milestones,
            });
        }
    }
    Ok(indexed_calendar)
}

fn lifecycle_milestones<'calendar>(
    indexed_calendar: &[decision::LifecycleIndex<'calendar>],
    deployment: &RdsDeployment<'_>,
) -> decision::LifecycleMilestones<'calendar> {
    indexed_calendar
        .binary_search_by(|indexed| {
            decision::compare_engine_version(
                indexed.engine.as_str(),
                indexed.version.as_str(),
                deployment.engine.as_str(),
                deployment.version.as_str(),
            )
        })
        .ok()
        .and_then(|index| indexed_calendar.get(index))
        .map_or_else(decision::LifecycleMilestones::default, |indexed| {
            indexed.milestones
        })
}

fn assess_deployment<'resource, 'calendar>(
    deployment: &'resource RdsDeployment<'resource>,
    indexed_calendar: &[decision::LifecycleIndex<'calendar>],
    as_of: CalendarDate,
    horizon_end: Option<CalendarDate>,
    accumulated: &mut ExposureAccumulation<'resource, 'calendar>,
) -> Result<(), RdsExposureReportIssue> {
    let milestones = lifecycle_milestones(indexed_calendar, deployment);
    let standard = milestones.standard;
    let extended = milestones.extended;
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
        milestones.duplicate,
        standard.is_some(),
        extended.is_some(),
        support_window_valid,
    );

    if let Some(present_reason) = reason {
        accumulated
            .unknowns
            .try_reserve(1)
            .map_err(|_| RdsExposureReportIssue::Allocation)?;
        let projection = decision::project_lifecycle(deployment.resource, None::<CalendarDate>);
        if let decision::LifecycleProjectionState::Unknown = projection.state {
            accumulated.unknowns.push(RdsUnknownLifecycle {
                resource: projection.resource,
                engine: deployment.engine,
                version: deployment.version,
                reason: present_reason,
            });
        }
        return Ok(());
    }

    for milestone in [standard, extended].into_iter().flatten() {
        if let Some(exposure) = exposure_for_milestone(deployment, milestone, as_of, horizon_end) {
            accumulated
                .exposures
                .try_reserve(1)
                .map_err(|_| RdsExposureReportIssue::Allocation)?;
            accumulated.exposures.push(exposure);
        }
    }
    Ok(())
}

fn finish_report<'resource, 'calendar>(
    coverage: ScopeOutcome,
    accumulated: &mut ExposureAccumulation<'resource, 'calendar>,
) -> RdsExposureReport<'resource, 'calendar> {
    let ExposureAccumulation {
        exposures,
        unknowns,
    } = accumulated;
    let mut exposures = std::mem::take(exposures);
    let unknowns = std::mem::take(unknowns);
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
fn horizon_end(as_of: CalendarDate, horizon_days: u16) -> Option<CalendarDate> {
    as_of.checked_add(Duration::days(i64::from(horizon_days)))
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
            (as_of.year(), as_of.ordinal()),
            (milestone_date.year(), milestone_date.ordinal()),
            (end.year(), end.ordinal()),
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
    let date = if same_engine_version(
        deployment.engine.as_str(),
        deployment.version.as_str(),
        milestone.engine().as_str(),
        milestone.version().as_str(),
    ) && milestone_in_horizon(as_of, horizon_end, milestone.date())
    {
        Some(milestone.date())
    } else {
        None
    };
    let projection = decision::project_lifecycle(deployment.resource, date);
    match projection.state {
        decision::LifecycleProjectionState::Observed { date: matched_date } => Some(RdsExposure {
            resource: projection.resource,
            engine: deployment.engine,
            version: deployment.version,
            milestone_kind: milestone.kind(),
            milestone_date: matched_date,
            milestone_source_id: milestone.source_id(),
        }),
        decision::LifecycleProjectionState::Unknown => None,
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

pub fn assess_rds_cost_report<'a>(
    deployment: &'a RdsDeployment<'a>,
    request: ExtendedSupportRequest<'a>,
    as_of: CalendarDate,
    horizon_days: u16,
    coverage: ScopeOutcome,
) -> Result<RdsCostReport<'a>, RdsCostReportError> {
    if request.lifecycle.len() > MAX_CALENDAR_ENTRIES {
        return Err(AssessmentInputError::TooManyItems.into());
    }
    if !same_deployment(deployment, request.deployment) {
        return Err(RdsCostReportError::DeploymentMismatch);
    }
    let lifecycle = assess_rds_exposure(
        std::slice::from_ref(deployment),
        request.lifecycle,
        as_of,
        horizon_days,
        coverage,
    );
    let report_horizon = horizon_end(as_of, horizon_days);
    let mut milestones: Vec<&'a RdsMilestone> = Vec::new();
    if lifecycle.issue.is_none() {
        let count = request
            .lifecycle
            .iter()
            .filter(|milestone| {
                same_engine_version(
                    deployment.engine().as_str(),
                    deployment.version().as_str(),
                    milestone.engine().as_str(),
                    milestone.version().as_str(),
                ) && milestone_in_horizon(as_of, report_horizon, milestone.date())
            })
            .count();
        milestones
            .try_reserve_exact(count)
            .map_err(|_| RdsCostReportError::Allocation)?;
        milestones.extend(request.lifecycle.iter().filter(|milestone| {
            same_engine_version(
                deployment.engine().as_str(),
                deployment.version().as_str(),
                milestone.engine().as_str(),
                milestone.version().as_str(),
            ) && milestone_in_horizon(as_of, report_horizon, milestone.date())
        }));
    }
    milestones.sort_unstable_by(|left, right| compare_milestones(left, right));
    let enrollment_source_id = request.enrollment.source_id();
    let extended_support = assess_extended_support(request)?;
    let inner_extended_support = match (lifecycle.status, extended_support) {
        (RdsExposureStatus::Unknown, ExtendedSupportAssessment::Charged(_)) => {
            ExtendedSupportAssessment::Conditional {
                reason: ConditionalReason::LifecycleUnavailable,
                source_id: enrollment_source_id,
            }
        }
        (_, assessment) => assessment,
    };
    Ok(RdsCostReport {
        lifecycle,
        extended_support: inner_extended_support,
        calendar: milestones,
    })
}

fn compare_milestones(left: &RdsMilestone, right: &RdsMilestone) -> std::cmp::Ordering {
    left.date()
        .cmp(&right.date())
        .then_with(|| milestone_kind_order(left.kind()).cmp(&milestone_kind_order(right.kind())))
        .then_with(|| left.source_id().cmp(right.source_id()))
}

fn milestone_kind_order(kind: MilestoneKind) -> u8 {
    match kind {
        MilestoneKind::StandardSupportEnd => 0,
        MilestoneKind::ExtendedSupportEnd => 1,
        MilestoneKind::Deprecation => 2,
        MilestoneKind::Block => 3,
    }
}

fn same_deployment(left: &RdsDeployment<'_>, right: &RdsDeployment<'_>) -> bool {
    left.resource() == right.resource()
        && left.engine().as_str() == right.engine().as_str()
        && left.version().as_str() == right.version().as_str()
}
