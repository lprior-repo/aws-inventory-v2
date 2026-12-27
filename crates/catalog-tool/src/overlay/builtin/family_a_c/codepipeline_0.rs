use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("GetPipeline", denied(DenyReason::Secret)),
        ("GetPipelineExecution", denied(DenyReason::Secret)),
        key_listing("ListPipelines", "pipelines", "name", "nextToken")?,
        (
            "ListWebhooks",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..super::regional_arn("webhooks", "arn", Some(("NextToken", "NextToken")))?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "RegisterWebhookWithThirdParty",
        deferred(
            "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Configures a connection between the webhook that was created and the external tool with events to be detected.",
        ),
    )])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AcknowledgeJob",
    "AcknowledgeThirdPartyJob",
    "CreateCustomActionType",
    "DeleteCustomActionType",
    "DeletePipeline",
    "DeleteWebhook",
    "DisableStageTransition",
    "EnableStageTransition",
    "GetActionType",
    "GetJobDetails",
    "GetPipelineState",
    "GetThirdPartyJobDetails",
    "ListActionExecutions",
    "ListDeployActionExecutionTargets",
    "ListPipelineExecutions",
    "ListRuleExecutions",
    "ListTagsForResource",
    "PollForJobs",
    "PollForThirdPartyJobs",
    "PutActionRevision",
    "PutApprovalResult",
    "PutJobFailureResult",
    "PutJobSuccessResult",
    "PutThirdPartyJobFailureResult",
    "PutThirdPartyJobSuccessResult",
    "PutWebhook",
    "RetryStageExecution",
    "RollbackStage",
    "StartPipelineExecution",
    "StopPipelineExecution",
    "TagResource",
    "UntagResource",
    "UpdateActionType",
    "UpdatePipeline",
];

reviewed_deferrals! {
    "CreatePipeline" => Requires(&["pipeline"], "Creates a pipeline. In the pipeline structure, you must include either artifactStore or artifactStores in your pipeline, but you cannot use both. If you create a cross-region action in your pipeline, you must use artifactStores ."),
    "DeregisterWebhookWithThirdParty" => Output("not an inventory record", "Removes the connection between the webhook that was created by CodePipeline and the external tool with events to be detected. Currently supported only for webhooks that target an action type of GitHub."),
    "ListActionTypes" => Output("actionTypes", "Gets a summary of all CodePipeline action types associated with your account."),
    "ListRuleTypes" => Output("ruleTypes", "Lists the rules for the condition. For more information about conditions, see Stage conditions and How do stage conditions work? .For more information about rules, see the CodePipeline rule reference ."),
    "OverrideStageCondition" => Requires(&["pipelineName", "stageName", "pipelineExecutionId", "conditionType"], "Used to override a stage condition. For more information about conditions, see Stage conditions and How do stage conditions work? ."),
}
