use super::support::*;

plans! { part_0 {
    arn_listing("ListPlans", "plans", "arn", "nextToken")?,
    arn_listing("ListPlansInRegion", "plans", "arn", "nextToken")?,
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    ApprovePlanExecutionStep, CancelPlanExecution, CreatePlan, DeletePlan, GetPlan,
    GetPlanEvaluationStatus, GetPlanExecution, GetPlanInRegion, ListPlanExecutionEvents,
    ListPlanExecutions, ListRoute53HealthChecks, ListRoute53HealthChecksInRegion,
    ListTagsForResource, StartPlanExecution, TagResource, UntagResource, UpdatePlan,
    UpdatePlanExecution, UpdatePlanExecutionStep,
}

reviewed_deferrals! {
    "ListServiceQuotaWarnings" => Output("serviceQuotaWarningSummaries", "Lists the service quota warnings for the plans that you can access. Region switch creates a warning when the applied quota value in one Region of a plan is lower than the value required for the matching resource in another Region…"),
}
