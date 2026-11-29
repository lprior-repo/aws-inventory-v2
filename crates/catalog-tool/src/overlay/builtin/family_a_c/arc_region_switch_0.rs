use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ApprovePlanExecutionStep",
            deferred_missing_binding(
                &["planArn", "executionId", "stepName", "approval"],
                "Approves a step in a plan execution that requires manual approval. When you create a plan, you can include approval steps that require manual intervention before the execution can proceed. This operation allows you to provide…",
            ),
        ),
        (
            "CancelPlanExecution",
            deferred_missing_binding(
                &["planArn", "executionId"],
                "Cancels an in-progress plan execution. This operation stops the execution of the plan and prevents any further steps from being processed. You must specify the plan ARN and execution ID. You can also provide an optional comment…",
            ),
        ),
        (
            "CreatePlan",
            deferred_missing_binding(
                &[
                    "workflows",
                    "executionRole",
                    "name",
                    "regions",
                    "recoveryApproach",
                ],
                "Creates a new Region switch plan. A plan defines the steps required to shift traffic from one Amazon Web Services Region to another. You must specify a name for the plan, the primary Region, and at least one additional Region.…",
            ),
        ),
        (
            "DeletePlan",
            deferred_missing_binding(
                &["arn"],
                "Deletes a Region switch plan. You must specify the ARN of the plan to delete. You cannot delete a plan that has an active execution in progress.",
            ),
        ),
        (
            "GetPlan",
            deferred_missing_binding(
                &["arn"],
                "Retrieves detailed information about a Region switch plan. You must specify the ARN of the plan.",
            ),
        ),
        (
            "GetPlanEvaluationStatus",
            deferred_missing_binding(
                &["planArn"],
                "Retrieves the evaluation status of a Region switch plan. The evaluation status provides information about the last time the plan was evaluated and any warnings or issues detected.",
            ),
        ),
        (
            "GetPlanExecution",
            deferred_missing_binding(
                &["planArn", "executionId"],
                "Retrieves detailed information about a specific plan execution. You must specify the plan ARN and execution ID.",
            ),
        ),
        (
            "GetPlanInRegion",
            deferred_missing_binding(
                &["arn"],
                "Retrieves information about a Region switch plan in a specific Amazon Web Services Region. This operation is useful for getting Region-specific information about a plan.",
            ),
        ),
        (
            "ListPlanExecutionEvents",
            deferred_missing_binding(
                &["planArn", "executionId"],
                "Lists the events that occurred during a plan execution. These events provide a detailed timeline of the execution process.",
            ),
        ),
        (
            "ListPlanExecutions",
            deferred_missing_binding(
                &["planArn"],
                "Lists the executions of a Region switch plan. This operation returns information about both current and historical executions.",
            ),
        ),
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
            "ListRoute53HealthChecks",
            deferred_missing_binding(&["arn"], "List the Amazon Route 53 health checks."),
        ),
        (
            "ListRoute53HealthChecksInRegion",
            deferred_missing_binding(
                &["arn"],
                "List the Amazon Route 53 health checks in a specific Amazon Web Services Region.",
            ),
        ),
        (
            "ListServiceQuotaWarnings",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is serviceQuotaWarningSummaries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the service quota warnings for the plans that you can access. Region switch creates a warning when the applied quota value in one Region of a plan is lower than the value required for the matching resource in another Region…",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["arn"],
                "Lists the tags attached to a Region switch resource.",
            ),
        ),
        (
            "StartPlanExecution",
            deferred_missing_binding(
                &["planArn", "targetRegion", "action"],
                "Starts the execution of a Region switch plan. You can execute a plan in either graceful or ungraceful mode. Specifing ungraceful mode either changes the behavior of the execution blocks in a workflow or skips specific execution…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["arn", "tags"],
                "Adds or updates tags for a Region switch resource. You can assign metadata to your resources in the form of tags, which are key-value pairs.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["arn", "resourceTagKeys"],
                "Removes tags from a Region switch resource.",
            ),
        ),
        (
            "UpdatePlan",
            deferred_missing_binding(
                &["arn", "workflows", "executionRole"],
                "Updates an existing Region switch plan. You can modify the plan's description, workflows, execution role, recovery time objective, associated alarms, and triggers.",
            ),
        ),
        (
            "UpdatePlanExecution",
            deferred_missing_binding(
                &["planArn", "executionId", "action"],
                "Updates an in-progress plan execution. This operation allows you to modify certain aspects of the execution, such as adding a comment or changing the action.",
            ),
        ),
        (
            "UpdatePlanExecutionStep",
            deferred_missing_binding(
                &[
                    "planArn",
                    "executionId",
                    "comment",
                    "stepName",
                    "actionToTake",
                ],
                "Updates a specific step in an in-progress plan execution. This operation allows you to modify the step's comment or action.",
            ),
        ),
    ])
}
