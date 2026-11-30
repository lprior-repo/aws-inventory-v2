use super::super::empty;
use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AcknowledgeJob",
            deferred_missing_binding(
                &["jobId", "nonce"],
                "Returns information about a specified job and whether that job has been received by the job worker. Used for custom actions only.",
            ),
        ),
        (
            "AcknowledgeThirdPartyJob",
            deferred_missing_binding(
                &["jobId", "nonce", "clientToken"],
                "Confirms a job worker has received the specified job. Used for partner actions only.",
            ),
        ),
        (
            "CreateCustomActionType",
            deferred_missing_binding(
                &[
                    "category",
                    "provider",
                    "version",
                    "inputArtifactDetails",
                    "outputArtifactDetails",
                ],
                "Creates a new custom action that can be used in all pipelines associated with the Amazon Web Services account. Only used for custom actions.",
            ),
        ),
        (
            "CreatePipeline",
            deferred_missing_binding(
                &["pipeline"],
                "Creates a pipeline. In the pipeline structure, you must include either artifactStore or artifactStores in your pipeline, but you cannot use both. If you create a cross-region action in your pipeline, you must use artifactStores .",
            ),
        ),
        (
            "DeleteCustomActionType",
            deferred_missing_binding(
                &["category", "provider", "version"],
                "Marks a custom action as deleted. PollForJobs for the custom action fails after the action is marked for deletion. Used for custom actions only. To re-create a custom action after it has been deleted you must use a string in the…",
            ),
        ),
        (
            "DeletePipeline",
            deferred_missing_binding(&["name"], "Deletes the specified pipeline."),
        ),
        (
            "DeleteWebhook",
            deferred_missing_binding(
                &["name"],
                "Deletes a previously created webhook by name. Deleting the webhook stops CodePipeline from starting a pipeline every time an external event occurs. The API returns successfully when trying to delete a webhook that is already…",
            ),
        ),
        (
            "DeregisterWebhookWithThirdParty",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Removes the connection between the webhook that was created by CodePipeline and the external tool with events to be detected. Currently supported only for webhooks that target an action type of GitHub.",
            ),
        ),
        (
            "DisableStageTransition",
            deferred_missing_binding(
                &["pipelineName", "stageName", "transitionType", "reason"],
                "Prevents artifacts in a pipeline from transitioning to the next stage in the pipeline.",
            ),
        ),
        (
            "EnableStageTransition",
            deferred_missing_binding(
                &["pipelineName", "stageName", "transitionType"],
                "Enables artifacts in a pipeline to transition to a stage in a pipeline.",
            ),
        ),
        (
            "GetActionType",
            deferred_missing_binding(
                &["category", "owner", "provider", "version"],
                "Returns information about an action type created for an external provider, where the action is to be used by customers of the external provider. The action can be created with any supported integration model.",
            ),
        ),
        (
            "GetJobDetails",
            deferred_missing_binding(
                &["jobId"],
                "Returns information about a job. Used for custom actions only. When this API is called, CodePipeline returns temporary credentials for the S3 bucket used to store artifacts for the pipeline, if the action requires access to that…",
            ),
        ),
        (
            "GetPipeline",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Region),
                items: Some(ItemSelector::parse("pipeline")?),
                exclude_response_members: vec![path(
                    "pipeline.stages.actions.environmentVariables",
                )?],
                bind: [(
                    path("name")?,
                    Binding::From {
                        operation: name("ListPipelines")?,
                        path: path("name")?,
                    },
                )]
                .into_iter()
                .collect(),
                identity: Some(Identity::Key(vec![path("name")?])),
                paginator: Some(Paginator::None),
                ..empty()
            },
        ),
        ("GetPipelineExecution", denied(DenyReason::Secret)),
        (
            "GetPipelineState",
            deferred_missing_binding(
                &["name"],
                "Returns information about the state of a pipeline, including the stages and actions. Values returned in the revisionId and revisionUrl fields indicate the source revision information, such as the commit ID, for the current state.",
            ),
        ),
        (
            "GetThirdPartyJobDetails",
            deferred_missing_binding(
                &["jobId", "clientToken"],
                "Requests the details of a job for a third party action. Used for partner actions only. When this API is called, CodePipeline returns temporary credentials for the S3 bucket used to store artifacts for the pipeline, if the action…",
            ),
        ),
        (
            "ListActionExecutions",
            deferred_missing_binding(
                &["pipelineName"],
                "Lists the action executions that have occurred in a pipeline.",
            ),
        ),
        (
            "ListActionTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is actionTypes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets a summary of all CodePipeline action types associated with your account.",
            ),
        ),
        (
            "ListDeployActionExecutionTargets",
            deferred_missing_binding(
                &["actionExecutionId"],
                "Lists the targets for the deploy action.",
            ),
        ),
        (
            "ListPipelineExecutions",
            deferred_missing_binding(
                &["pipelineName"],
                "Gets a summary of the most recent executions for a pipeline. When applying the filter for pipeline executions that have succeeded in the stage, the operation returns all executions in the current pipeline version beginning on…",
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
            "ListRuleExecutions",
            deferred_missing_binding(
                &["pipelineName"],
                "Lists the rule executions that have occurred in a pipeline configured for conditions with rules.",
            ),
        ),
        (
            "ListRuleTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ruleTypes; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the rules for the condition. For more information about conditions, see Stage conditions and How do stage conditions work? .For more information about rules, see the CodePipeline rule reference .",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Gets the set of key-value pairs (metadata) that are used to manage the resource.",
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
        (
            "PollForJobs",
            deferred_missing_binding(
                &["actionTypeId"],
                "Returns information about any jobs for CodePipeline to act on. PollForJobs is valid only for action types with \"Custom\" in the owner field. If the action type contains AWS or ThirdParty in the owner field, the PollForJobs action…",
            ),
        ),
        (
            "PollForThirdPartyJobs",
            deferred_missing_binding(
                &["actionTypeId"],
                "Determines whether there are any third party jobs for a job worker to act on. Used for partner actions only. When this API is called, CodePipeline returns temporary credentials for the S3 bucket used to store artifacts for the…",
            ),
        ),
        (
            "PutActionRevision",
            deferred_missing_binding(
                &["pipelineName", "stageName", "actionName", "actionRevision"],
                "Provides information to CodePipeline about new revisions to a source.",
            ),
        ),
        (
            "PutApprovalResult",
            deferred_missing_binding(
                &["pipelineName", "stageName", "actionName", "result", "token"],
                "Provides the response to a manual approval request to CodePipeline. Valid responses include Approved and Rejected.",
            ),
        ),
        (
            "PutJobFailureResult",
            deferred_missing_binding(
                &["jobId", "failureDetails"],
                "Represents the failure of a job as returned to the pipeline by a job worker. Used for custom actions only.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "PutJobSuccessResult",
            deferred_missing_binding(
                &["jobId"],
                "Represents the success of a job as returned to the pipeline by a job worker. Used for custom actions only.",
            ),
        ),
        (
            "PutThirdPartyJobFailureResult",
            deferred_missing_binding(
                &["jobId", "clientToken", "failureDetails"],
                "Represents the failure of a third party job as returned to the pipeline by a job worker. Used for partner actions only.",
            ),
        ),
        (
            "PutThirdPartyJobSuccessResult",
            deferred_missing_binding(
                &["jobId", "clientToken"],
                "Represents the success of a third party job as returned to the pipeline by a job worker. Used for partner actions only.",
            ),
        ),
        (
            "PutWebhook",
            deferred_missing_binding(
                &["webhook"],
                "Defines a webhook and returns a unique webhook URL generated by CodePipeline. This URL can be supplied to third party source hosting providers to call every time there's a code change. When CodePipeline receives a POST request on…",
            ),
        ),
        (
            "RegisterWebhookWithThirdParty",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Configures a connection between the webhook that was created and the external tool with events to be detected.",
            ),
        ),
        (
            "RetryStageExecution",
            deferred_missing_binding(
                &[
                    "pipelineName",
                    "stageName",
                    "pipelineExecutionId",
                    "retryMode",
                ],
                "You can retry a stage that has failed without having to run a pipeline again from the beginning. You do this by either retrying the failed actions in a stage or by retrying all actions in the stage starting from the first action…",
            ),
        ),
        (
            "RollbackStage",
            deferred_missing_binding(
                &["pipelineName", "stageName", "targetPipelineExecutionId"],
                "Rolls back a stage execution.",
            ),
        ),
        (
            "StartPipelineExecution",
            deferred_missing_binding(
                &["name"],
                "Starts the specified pipeline. Specifically, it begins processing the latest commit to the source location specified as part of the pipeline.",
            ),
        ),
        (
            "StopPipelineExecution",
            deferred_missing_binding(
                &["pipelineName", "pipelineExecutionId"],
                "Stops the specified pipeline execution. You choose to either stop the pipeline execution by completing in-progress actions without starting subsequent actions, or by abandoning in-progress actions. While completing or abandoning…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Adds to or modifies the tags of the given resource. Tags are metadata that can be used to manage a resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes tags from an Amazon Web Services resource.",
            ),
        ),
        (
            "UpdateActionType",
            deferred_missing_binding(
                &["actionType"],
                "Updates an action type that was created with any supported integration model, where the action type is to be used by customers of the action type provider. Use a JSON file with the action definition and UpdateActionType to…",
            ),
        ),
        (
            "UpdatePipeline",
            deferred_missing_binding(
                &["pipeline"],
                "Updates a specified pipeline with edits or changes to its structure. Use a JSON file with the pipeline structure and UpdatePipeline to provide the full structure of the pipeline. Updating the pipeline increases the version number…",
            ),
        ),
    ])
}
