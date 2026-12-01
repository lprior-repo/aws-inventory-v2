use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreatePipeline",
            deferred_missing_binding(
                &["pipeline"],
                "Creates a pipeline. In the pipeline structure, you must include either artifactStore or artifactStores in your pipeline, but you cannot use both. If you create a cross-region action in your pipeline, you must use artifactStores .",
            ),
        ),
        (
            "DeregisterWebhookWithThirdParty",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Removes the connection between the webhook that was created by CodePipeline and the external tool with events to be detected. Currently supported only for webhooks that target an action type of GitHub.",
            ),
        ),
        ("GetPipeline", denied(DenyReason::Secret)),
        ("GetPipelineExecution", denied(DenyReason::Secret)),
        (
            "ListActionTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is actionTypes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets a summary of all CodePipeline action types associated with your account.",
            ),
        ),
        (
            "ListPipelines",
            OperationOverlay {
                queryable: vec![path("name")?],
                ..read(
                    "pipelines",
                    Identity::Key(vec![path("name")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListRuleTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ruleTypes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the rules for the condition. For more information about conditions, see Stage conditions and How do stage conditions work? .For more information about rules, see the CodePipeline rule reference .",
            ),
        ),
        (
            "ListWebhooks",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "webhooks",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "OverrideStageCondition",
            deferred_missing_binding(
                &[
                    "pipelineName",
                    "stageName",
                    "pipelineExecutionId",
                    "conditionType",
                ],
                "Used to override a stage condition. For more information about conditions, see Stage conditions and How do stage conditions work? .",
            ),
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
