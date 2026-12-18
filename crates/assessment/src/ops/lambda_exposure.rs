use crate::ops::calendar::{CalendarDate, MilestoneKind};
use crate::ops::lambda_lifecycle::{LambdaMilestone, RuntimeId};
use crate::ops::maintenance_calendar::MAX_CALENDAR_ENTRIES;
use inventory_core::inventory::{ResourceKey, ScopeOutcome};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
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
