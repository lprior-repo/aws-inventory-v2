use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListPlans",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "plans",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPlansInRegion",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "plans",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListServiceQuotaWarnings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is serviceQuotaWarningSummaries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the service quota warnings for the plans that you can access. Region switch creates a warning when the applied quota value in one Region of a plan is lower than the value required for the matching resource in another Region…",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "ApprovePlanExecutionStep",
    "CancelPlanExecution",
    "CreatePlan",
    "DeletePlan",
    "GetPlan",
    "GetPlanEvaluationStatus",
    "GetPlanExecution",
    "GetPlanInRegion",
    "ListPlanExecutionEvents",
    "ListPlanExecutions",
    "ListRoute53HealthChecks",
    "ListRoute53HealthChecksInRegion",
    "ListTagsForResource",
    "StartPlanExecution",
    "TagResource",
    "UntagResource",
    "UpdatePlan",
    "UpdatePlanExecution",
    "UpdatePlanExecutionStep",
];
