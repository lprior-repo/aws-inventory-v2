use crate::ops::calendar::{CalendarDate, MilestoneKind};
use crate::ops::lambda_lifecycle::{LambdaMilestone, RuntimeId};
use crate::ops::maintenance_calendar::MAX_CALENDAR_ENTRIES;
use crate::snapshot::s18::{
    CompleteInventory, ReferenceIndex, ReferenceResult, Resolution, SnapshotError,
};
use inventory_core::inventory::{ResourceKey, ScopeOutcome};
use inventory_core::record::{FieldId, ValueRef};

#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;
#[cfg(kani)]
mod proofs;

pub const MAX_LAMBDA_EXPOSURE_INPUT_ENTRIES: usize = MAX_CALENDAR_ENTRIES;
pub const MAX_LAMBDA_EXPOSURE_COMPARISONS: usize = MAX_CALENDAR_ENTRIES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub enum LambdaLifecycleState {
    #[cfg_attr(flux, flux::variant(LambdaLifecycleState[0]))]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub enum LambdaExposureStatus {
    #[cfg_attr(flux, flux::variant(LambdaExposureStatus[0]))]
    Complete,
    #[cfg_attr(flux, flux::variant(LambdaExposureStatus[1]))]
    Incomplete,
    #[cfg_attr(flux, flux::variant(LambdaExposureStatus[2]))]
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LambdaFunctionIdentity<'a> {
    pub name: &'a str,
    pub qualifier: Option<&'a str>,
}

pub(crate) fn lambda_function_identity(
    function: &ResourceKey,
) -> Option<LambdaFunctionIdentity<'_>> {
    lambda_function_identity_parts(
        function.id.as_str(),
        function.account.as_str(),
        function.region.as_str(),
    )
}

pub(crate) fn lambda_function_identity_parts<'a>(
    resource_id: &'a str,
    account: &'a str,
    region: &'a str,
) -> Option<LambdaFunctionIdentity<'a>> {
    decision::lambda_function_identity(resource_id, account, region)
}

#[derive(Clone, Copy)]
pub struct LambdaRuntimeUse<'a> {
    pub function: &'a ResourceKey,
    pub function_name: &'a str,
    pub runtime: &'a RuntimeId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct LambdaExposure<'a> {
    pub function: &'a ResourceKey,
    pub function_name: &'a str,
    pub runtime: &'a RuntimeId,
    pub milestone_kind: MilestoneKind,
    pub milestone_date: CalendarDate,
    pub milestone_source_id: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int))]
pub struct LambdaUnknownLifecycle<'a> {
    pub function: &'a ResourceKey,
    pub function_name: &'a str,
    pub runtime: &'a RuntimeId,
    #[cfg_attr(flux, flux::field(LambdaLifecycleState[state]))]
    pub state: LambdaLifecycleState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int, exposure_count: int, unknown_count: int, absence: bool))]
#[cfg_attr(flux, flux::invariant(0 <= state && state <= 2))]
#[cfg_attr(flux, flux::invariant((state == 2) == (unknown_count > 0)))]
#[cfg_attr(flux, flux::invariant(state == 2 ==> exposure_count == 0))]
#[cfg_attr(flux, flux::invariant(absence == (state == 0 && exposure_count == 0)))]
pub struct LambdaExposureReport<'a> {
    #[cfg_attr(flux, flux::field(LambdaExposureStatus[state]))]
    pub status: LambdaExposureStatus,
    pub coverage: ScopeOutcome,
    #[cfg_attr(flux, flux::field(Vec<LambdaExposure<'a>>[exposure_count]))]
    pub exposures: Vec<LambdaExposure<'a>>,
    #[cfg_attr(flux, flux::field(Vec<LambdaUnknownLifecycle<'a>>[unknown_count]))]
    pub unknowns: Vec<LambdaUnknownLifecycle<'a>>,
    #[cfg_attr(flux, flux::field(bool[absence]))]
    pub absence_asserted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedLambdaExposure {
    pub function: ResourceKey,
    pub function_name: String,
    pub runtime: RuntimeId,
    pub milestone_kind: MilestoneKind,
    pub milestone_date: CalendarDate,
    pub milestone_source_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedLambdaUnknownLifecycle {
    pub function: ResourceKey,
    pub function_name: String,
    pub runtime: RuntimeId,
    pub state: LambdaLifecycleState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedLambdaExposureReport {
    pub status: LambdaExposureStatus,
    pub coverage: ScopeOutcome,
    pub exposures: Vec<VerifiedLambdaExposure>,
    pub unknowns: Vec<VerifiedLambdaUnknownLifecycle>,
    pub absence_asserted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedLambdaReferenceAssessment<'reference> {
    pub report: VerifiedLambdaExposureReport,
    pub incomplete_references: Vec<ReferenceResult<'reference>>,
    pub missing_runtime_references: Vec<ReferenceResult<'reference>>,
}

pub const LAMBDA_RUNTIME_FIELD: u32 = 23_245;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum LambdaReplayAssessmentError {
    #[error(transparent)]
    Replay(#[from] SnapshotError),
    #[error(transparent)]
    Assessment(#[from] LambdaExposureError),

    #[error("reference index is not bound to the supplied complete inventory")]
    ReplayInventoryMismatch,
    #[error("verified Lambda record has missing, invalid, or unsupported Runtime")]
    InvalidRuntimeRecord,
    #[error("verified Lambda runtime evidence allocation failed")]
    Allocation,
    #[error(transparent)]
    Record(#[from] inventory_core::record::RecordError),
    #[error(transparent)]
    Lifecycle(#[from] crate::ops::calendar::LifecycleInputError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum LambdaExposureError {
    #[error("Lambda exposure inputs exceed the bounded assessment limit")]
    InputLimitExceeded,
    #[error("Lambda function identity does not match its reported function name")]
    InvalidFunctionIdentity,
    #[error("Lambda exposure result allocation failed")]
    Allocation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(report) =>
            report.coverage == coverage
            && report.status == decision::report_status(
                coverage == ScopeOutcome::Complete,
                report.unknowns@.len() > 0,
            )
            && report.absence_asserted == decision::absence_asserted(
                report.status,
                report.exposures@.len() == 0,
            )
            && ((report.status == LambdaExposureStatus::Unknown)
                == (report.unknowns@.len() > 0))
            && (report.status == LambdaExposureStatus::Complete
                ==> coverage == ScopeOutcome::Complete && report.unknowns@.len() == 0)
            && (report.status == LambdaExposureStatus::Incomplete
                ==> coverage != ScopeOutcome::Complete && report.unknowns@.len() == 0)
            && (report.status == LambdaExposureStatus::Unknown ==>
                report.exposures@.len() == 0)
            && (coverage != ScopeOutcome::Complete ==> !report.absence_asserted)
            && forall|fi: int| 0 <= fi < functions@.len() ==>
                decision::valid_lambda_identity(
                    functions@[fi].function,
                    functions@[fi].function_name,
                )
            && forall|i: int| 0 <= i < report.unknowns@.len() ==>
                report.unknowns@[i].state == LambdaLifecycleState::Unknown
            && forall|ui: int| 0 <= ui < report.unknowns@.len() ==>
                exists|fi: int| 0 <= fi < functions@.len()
                    && decision::unknown_matches_function(
                        &report.unknowns@[ui],
                        &functions@[fi],
                    )
                    && forall|mi: int| 0 <= mi < calendar@.len() ==>
                        !decision::same_runtime(
                            functions@[fi].runtime.as_str(),
                            calendar@[mi].runtime().as_str(),
                        )
            && forall|fi: int| 0 <= fi < functions@.len() ==>
                (forall|mi: int| 0 <= mi < calendar@.len() ==>
                    !decision::same_runtime(
                        functions@[fi].runtime.as_str(),
                        calendar@[mi].runtime().as_str(),
                    ))
                ==> exists|ui: int| 0 <= ui < report.unknowns@.len()
                    && decision::unknown_matches_function(
                        &report.unknowns@[ui],
                        &functions@[fi],
                    )
            && (report.unknowns@.len() > 0 ==> report.exposures@.len() == 0)
            && forall|ei: int| 0 <= ei < report.exposures@.len() ==>
                exists|fi: int, mi: int|
                    0 <= fi < functions@.len()
                    && 0 <= mi < calendar@.len()
                    && decision::exposure_matches_input_pair(
                        &report.exposures@[ei],
                        &functions@[fi],
                        &calendar@[mi],
                        as_of.to_julian_day() as i64,
                        decision::horizon_end(as_of.to_julian_day(), horizon_days),
                    )
            && (report.unknowns@.len() == 0 ==>
                forall|fi: int, mi: int|
                    (0 <= fi < functions@.len()
                        && 0 <= mi < calendar@.len()
                        && decision::milestone_exposes_runtime(
                            decision::same_runtime(
                                functions@[fi].runtime.as_str(),
                                calendar@[mi].runtime().as_str(),
                            ),
                            as_of.to_julian_day() as i64,
                            calendar@[mi].date().to_julian_day() as i64,
                            decision::horizon_end(as_of.to_julian_day(), horizon_days),
                        ))
                    ==> exists|ei: int| 0 <= ei < report.exposures@.len()
                        && decision::exposure_matches_input_pair(
                            &report.exposures@[ei],
                            &functions@[fi],
                            &calendar@[mi],
                            as_of.to_julian_day() as i64,
                            decision::horizon_end(as_of.to_julian_day(), horizon_days),
                        )),
        Err(LambdaExposureError::InputLimitExceeded) =>
            !decision::inputs_within_limits(functions@.len(), calendar@.len()),
        Err(LambdaExposureError::InvalidFunctionIdentity) =>
            decision::inputs_within_limits(functions@.len(), calendar@.len())
            && exists|fi: int| 0 <= fi < functions@.len()
                && !decision::valid_lambda_identity(
                    functions@[fi].function,
                    functions@[fi].function_name,
                ),
        Err(LambdaExposureError::Allocation) =>
            decision::inputs_within_limits(functions@.len(), calendar@.len()),
    },
))]
pub fn assess_lambda_exposure<'a>(
    functions: &[LambdaRuntimeUse<'a>],
    calendar: &'a [LambdaMilestone],
    as_of: CalendarDate,
    horizon_days: u16,
    coverage: ScopeOutcome,
) -> Result<LambdaExposureReport<'a>, LambdaExposureError> {
    if !decision::inputs_within_limits(functions.len(), calendar.len()) {
        return Err(LambdaExposureError::InputLimitExceeded);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(decision::inputs_within_limits(functions.len(), calendar.len()));
    }
    for function in functions {
        if !decision::valid_lambda_identity(function.function, function.function_name) {
            return Err(LambdaExposureError::InvalidFunctionIdentity);
        }
    }

    let as_of_julian = as_of.to_julian_day();
    let horizon_end = decision::horizon_end(as_of_julian, horizon_days);
    let mut exposures = Vec::new();
    let mut unknowns = Vec::new();

    for function in functions {
        let mut matching_lifecycle = false;
        for milestone in calendar {
            let runtime_matches =
                decision::same_runtime(function.runtime.as_str(), milestone.runtime().as_str());
            matching_lifecycle |= runtime_matches;
            if decision::milestone_exposes_runtime(
                runtime_matches && unknowns.is_empty(),
                i64::from(as_of_julian),
                i64::from(milestone.date().to_julian_day()),
                horizon_end,
            ) {
                exposures
                    .try_reserve(1)
                    .map_err(|_| LambdaExposureError::Allocation)?;
                exposures.push(decision::exposure_for_milestone(function, milestone));
            }
        }
        if !matching_lifecycle {
            unknowns
                .try_reserve(1)
                .map_err(|_| LambdaExposureError::Allocation)?;
            unknowns.push(LambdaUnknownLifecycle {
                function: function.function,
                function_name: function.function_name,
                runtime: function.runtime,
                state: LambdaLifecycleState::Unknown,
            });
            exposures.clear();
        }
    }

    let status = decision::report_status(coverage == ScopeOutcome::Complete, !unknowns.is_empty());
    let absence_asserted = decision::absence_asserted(status, exposures.is_empty());
    Ok(LambdaExposureReport {
        status,
        coverage,
        exposures,
        unknowns,
        absence_asserted,
    })
}

pub fn assess_verified_lambda_exposure<'assessment, 'reference>(
    replay: Result<
        (
            &'assessment CompleteInventory<'reference>,
            &'assessment ReferenceIndex<'reference>,
        ),
        SnapshotError,
    >,
    calendar: &'assessment [LambdaMilestone],
    as_of: CalendarDate,
    horizon_days: u16,
    runtime_coverage: ScopeOutcome,
) -> Result<VerifiedLambdaReferenceAssessment<'reference>, LambdaReplayAssessmentError>
where
    'reference: 'assessment,
{
    let (inventory, index) = replay?;
    if !index.is_bound_to(inventory) {
        return Err(LambdaReplayAssessmentError::ReplayInventoryMismatch);
    }
    let limit = index.results().len();
    if limit > crate::snapshot::s18::MAX_REFERENCES
        || !decision::inputs_within_limits(limit, calendar.len())
    {
        return Err(LambdaExposureError::InputLimitExceeded.into());
    }
    let runtime_field = FieldId::new(LAMBDA_RUNTIME_FIELD)?;
    let evidence = verified_runtime_uses(inventory, index, runtime_field)?;
    let mut uses = Vec::new();
    uses.try_reserve_exact(evidence.runtimes.len())
        .map_err(|_| LambdaReplayAssessmentError::Allocation)?;
    for runtime in &evidence.runtimes {
        uses.push(LambdaRuntimeUse {
            function: runtime.function,
            function_name: runtime.function_name,
            runtime: &runtime.runtime,
        });
    }
    let coverage = consumer_coverage(
        limit,
        evidence.incomplete.len(),
        evidence.missing.len(),
        runtime_coverage,
    );
    let report = assess_verified_runtime_uses(uses, calendar, as_of, horizon_days, coverage)
        .map_err(LambdaReplayAssessmentError::Assessment)?;
    own_verified_assessment(report, evidence.incomplete, evidence.missing)
}

struct VerifiedRuntimeUse<'assessment> {
    function: &'assessment ResourceKey,
    function_name: &'assessment str,
    runtime: RuntimeId,
}

struct VerifiedRuntimeEvidence<'assessment, 'reference> {
    runtimes: Vec<VerifiedRuntimeUse<'assessment>>,
    incomplete: Vec<ReferenceResult<'reference>>,
    missing: Vec<ReferenceResult<'reference>>,
}

fn verified_runtime_uses<'assessment, 'reference>(
    inventory: &'assessment CompleteInventory<'reference>,
    index: &'assessment ReferenceIndex<'reference>,
    runtime_field: FieldId,
) -> Result<VerifiedRuntimeEvidence<'assessment, 'reference>, LambdaReplayAssessmentError>
where
    'reference: 'assessment,
{
    let limit = index.results().len();
    let mut runtimes = Vec::new();
    let mut incomplete = Vec::new();
    let mut missing = Vec::new();
    runtimes
        .try_reserve_exact(limit)
        .map_err(|_| LambdaReplayAssessmentError::Allocation)?;
    incomplete
        .try_reserve_exact(limit)
        .map_err(|_| LambdaReplayAssessmentError::Allocation)?;
    missing
        .try_reserve_exact(limit)
        .map_err(|_| LambdaReplayAssessmentError::Allocation)?;
    for result in index.results() {
        let Resolution::Resolved(key) = result.resolution() else {
            incomplete.push(result.clone());
            continue;
        };
        if (key.kind.as_str() != "AWS::Lambda::Function"
            && key.kind.as_str() != "aws:lambda:function")
            || key.region.as_str() == "global"
        {
            missing.push(result.clone());
            continue;
        }
        let Some(observation) = inventory.live_observation(key) else {
            missing.push(result.clone());
            continue;
        };
        let Some(identity) = lambda_function_identity(key) else {
            return Err(LambdaReplayAssessmentError::InvalidRuntimeRecord);
        };
        let runtime = match observation.record().root().get_field(runtime_field)? {
            Some(ValueRef::Text(text)) => RuntimeId::parse(text)?,
            _ => {
                missing.push(result.clone());
                continue;
            }
        };
        runtimes.push(VerifiedRuntimeUse {
            function: key,
            function_name: identity.name,
            runtime,
        });
    }
    runtimes.sort_unstable_by_key(|runtime| runtime.function);
    runtimes.dedup_by(|left, right| left.function == right.function);
    Ok(VerifiedRuntimeEvidence {
        runtimes,
        incomplete,
        missing,
    })
}

fn consumer_coverage(
    result_count: usize,
    incomplete_count: usize,
    missing_count: usize,
    runtime_coverage: ScopeOutcome,
) -> ScopeOutcome {
    if runtime_coverage != ScopeOutcome::Complete {
        runtime_coverage
    } else if result_count == 0 {
        ScopeOutcome::Unobserved
    } else if incomplete_count > 0 || missing_count > 0 {
        ScopeOutcome::Partial
    } else {
        ScopeOutcome::Complete
    }
}

fn clone_bounded_text(text: &str) -> Result<String, LambdaReplayAssessmentError> {
    let mut owned = String::new();
    owned
        .try_reserve_exact(text.len())
        .map_err(|_| LambdaReplayAssessmentError::Allocation)?;
    owned.push_str(text);
    Ok(owned)
}

fn own_verified_assessment<'assessment, 'reference>(
    report: LambdaExposureReport<'assessment>,
    incomplete_references: Vec<ReferenceResult<'reference>>,
    missing_runtime_references: Vec<ReferenceResult<'reference>>,
) -> Result<VerifiedLambdaReferenceAssessment<'reference>, LambdaReplayAssessmentError> {
    let mut exposures = Vec::new();
    exposures
        .try_reserve_exact(report.exposures.len())
        .map_err(|_| LambdaReplayAssessmentError::Allocation)?;
    for exposure in report.exposures {
        let function_name = clone_bounded_text(exposure.function_name)?;
        let milestone_source_id = clone_bounded_text(exposure.milestone_source_id)?;
        exposures.push(VerifiedLambdaExposure {
            function: exposure.function.clone(),
            function_name,
            runtime: exposure.runtime.clone(),
            milestone_kind: exposure.milestone_kind,
            milestone_date: exposure.milestone_date,
            milestone_source_id,
        });
    }
    let mut unknowns = Vec::new();
    unknowns
        .try_reserve_exact(report.unknowns.len())
        .map_err(|_| LambdaReplayAssessmentError::Allocation)?;
    for unknown in report.unknowns {
        unknowns.push(VerifiedLambdaUnknownLifecycle {
            function: unknown.function.clone(),
            function_name: clone_bounded_text(unknown.function_name)?,
            runtime: unknown.runtime.clone(),
            state: unknown.state,
        });
    }
    Ok(VerifiedLambdaReferenceAssessment {
        report: VerifiedLambdaExposureReport {
            status: report.status,
            coverage: report.coverage,
            exposures,
            unknowns,
            absence_asserted: report.absence_asserted,
        },
        incomplete_references,
        missing_runtime_references,
    })
}

fn assess_verified_runtime_uses<'a>(
    mut functions: Vec<LambdaRuntimeUse<'a>>,
    calendar: &'a [LambdaMilestone],
    as_of: CalendarDate,
    horizon_days: u16,
    coverage: ScopeOutcome,
) -> Result<LambdaExposureReport<'a>, LambdaExposureError> {
    functions.sort_unstable_by_key(|function| function.function);
    functions.dedup_by(|left, right| left.function == right.function);
    assess_lambda_exposure(&functions, calendar, as_of, horizon_days, coverage)
}
