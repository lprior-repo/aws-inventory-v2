use super::support::*;

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetCustomModel",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("modelIdentifier", "ListCustomModels", "modelArn")?,
                queryable: vec![path("modelArn")?],
                ..super::regional_arn("$", "modelArn", None)?
            },
        ),
        (
            "GetImportedModel",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("modelIdentifier", "ListImportedModels", "modelArn")?,
                queryable: vec![path("modelArn")?],
                ..super::regional_arn("$", "modelArn", None)?
            },
        ),
        (
            "GetProvisionedModelThroughput",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding(
                    "provisionedModelId",
                    "ListProvisionedModelThroughputs",
                    "provisionedModelArn",
                )?,
                queryable: vec![path("provisionedModelArn")?],
                ..super::regional_arn("$", "provisionedModelArn", None)?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing(
            "ListAdvancedPromptOptimizationJobs",
            "jobSummaries",
            "jobArn",
            "nextToken",
        )?,
        arn_listing(
            "ListAutomatedReasoningPolicies",
            "automatedReasoningPolicySummaries",
            "policyArn",
            "nextToken",
        )?,
        arn_listing(
            "ListCustomModelDeployments",
            "modelDeploymentSummaries",
            "customModelDeploymentArn",
            "nextToken",
        )?,
        (
            "ListCustomModels",
            OperationOverlay {
                queryable: vec![path("modelArn")?],
                fixed: [(path("isOwned")?, FixedValue::Boolean(true))]
                    .into_iter()
                    .collect(),
                ..super::regional_arn(
                    "modelSummaries",
                    "modelArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        arn_listing("ListEvaluationJobs", "jobSummaries", "jobArn", "nextToken")?,
        arn_listing("ListGuardrails", "guardrails", "arn", "nextToken")?,
        arn_listing(
            "ListImportedModels",
            "modelSummaries",
            "modelArn",
            "nextToken",
        )?,
        (
            "ListInferenceProfiles",
            OperationOverlay {
                fixed: [(
                    path("typeEquals")?,
                    FixedValue::String("APPLICATION".to_owned()),
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("inferenceProfileArn")?],
                ..super::regional_arn(
                    "inferenceProfileSummaries",
                    "inferenceProfileArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing(
            "ListMarketplaceModelEndpoints",
            "marketplaceModelEndpoints",
            "endpointArn",
            "nextToken",
        )?,
        arn_listing(
            "ListModelCopyJobs",
            "modelCopyJobSummaries",
            "jobArn",
            "nextToken",
        )?,
        arn_listing(
            "ListModelCustomizationJobs",
            "modelCustomizationJobSummaries",
            "jobArn",
            "nextToken",
        )?,
        arn_listing(
            "ListModelImportJobs",
            "modelImportJobSummaries",
            "jobArn",
            "nextToken",
        )?,
        arn_listing(
            "ListModelInvocationJobs",
            "invocationJobSummaries",
            "jobArn",
            "nextToken",
        )?,
        (
            "ListPromptRouters",
            OperationOverlay {
                fixed: [(path("type")?, FixedValue::String("custom".to_owned()))]
                    .into_iter()
                    .collect(),
                ..super::regional_arn(
                    "promptRouterSummaries",
                    "promptRouterArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        arn_listing(
            "ListProvisionedModelThroughputs",
            "provisionedModelSummaries",
            "provisionedModelArn",
            "nextToken",
        )?,
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchDeleteAdvancedPromptOptimizationJob",
    "CancelAutomatedReasoningPolicyBuildWorkflow",
    "CreateAdvancedPromptOptimizationJob",
    "CreateAutomatedReasoningPolicy",
    "CreateAutomatedReasoningPolicyTestCase",
    "CreateAutomatedReasoningPolicyVersion",
    "CreateCustomModel",
    "CreateCustomModelDeployment",
    "CreateEvaluationJob",
    "CreateFoundationModelAgreement",
    "CreateGuardrail",
    "CreateGuardrailVersion",
    "CreateInferenceProfile",
    "CreateMarketplaceModelEndpoint",
    "CreateModelCustomizationJob",
    "CreateModelImportJob",
    "CreateModelInvocationJob",
    "CreatePromptRouter",
    "DeleteAutomatedReasoningPolicy",
    "DeleteAutomatedReasoningPolicyBuildWorkflow",
    "DeleteAutomatedReasoningPolicyTestCase",
    "DeleteCustomModelDeployment",
    "DeleteEnforcedGuardrailConfiguration",
    "DeleteFoundationModelAgreement",
    "DeleteGuardrail",
    "DeleteMarketplaceModelEndpoint",
    "DeletePromptRouter",
    "DeleteResourcePolicy",
    "DeregisterMarketplaceModelEndpoint",
    "ExportAutomatedReasoningPolicyVersion",
    "GetAdvancedPromptOptimizationJob",
    "GetAutomatedReasoningPolicy",
    "GetAutomatedReasoningPolicyAnnotations",
    "GetAutomatedReasoningPolicyBuildWorkflow",
    "GetAutomatedReasoningPolicyBuildWorkflowResultAssets",
    "GetAutomatedReasoningPolicyNextScenario",
    "GetAutomatedReasoningPolicyTestCase",
    "GetAutomatedReasoningPolicyTestResult",
    "GetCustomModelDeployment",
    "GetEvaluationJob",
    "GetFoundationModel",
    "GetFoundationModelAvailability",
    "GetGuardrail",
    "GetMarketplaceModelEndpoint",
    "GetModelInvocationJob",
    "GetPromptRouter",
    "GetResourcePolicy",
    "ListAutomatedReasoningPolicyBuildWorkflows",
    "ListAutomatedReasoningPolicyTestCases",
    "ListAutomatedReasoningPolicyTestResults",
    "ListFoundationModelAgreementOffers",
    "PutAccountDataRetention",
    "PutEnforcedGuardrailConfiguration",
    "PutModelInvocationLoggingConfiguration",
    "PutResourcePolicy",
    "PutUseCaseForModelAccess",
    "RegisterMarketplaceModelEndpoint",
    "StartAutomatedReasoningPolicyBuildWorkflow",
    "StartAutomatedReasoningPolicyTestWorkflow",
    "StopAdvancedPromptOptimizationJob",
    "StopEvaluationJob",
    "UpdateAutomatedReasoningPolicy",
    "UpdateAutomatedReasoningPolicyAnnotations",
    "UpdateAutomatedReasoningPolicyTestCase",
    "UpdateCustomModelDeployment",
    "UpdateMarketplaceModelEndpoint",
];
pub(super) fn part_5() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing("ListProjects", "projectSummaries", "arn", "nextToken")?,
        (
            "GetProject",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("projectIdentifier", "ListProjects", "arn")?,
                queryable: vec![path("arn")?],
                ..super::regional_arn("$", "arn", None)?
            },
        ),
        key_listing(
            "ListTrustedAccessPrograms",
            "programSummaries",
            "programId",
            "nextToken",
        )?,
        (
            "GetTrustedAccessProgram",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding(
                    "programIdentifier",
                    "ListTrustedAccessPrograms",
                    "programId",
                )?,
                queryable: vec![path("programId")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("programId")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetAccountDataRetentionStorage",
            denied(DenyReason::Content),
        ),
        (
            "GetOrganizationDataRetentionStorage",
            denied(DenyReason::Content),
        ),
        (
            "GetProjectDataRetentionStorage",
            denied(DenyReason::Content),
        ),
        (
            "GetTrustedAccessProgramAccountEnrollment",
            denied(DenyReason::Content),
        ),
        (
            "GetTrustedAccessProgramOrganizationEnrollment",
            denied(DenyReason::Content),
        ),
        (
            "GetTrustedAccessProgramProjectEnrollment",
            denied(DenyReason::Content),
        ),
    ])
}

reviewed_deferrals! {
    "BatchDeleteEvaluationJob" => Requires(&["jobIdentifiers"], "Deletes a batch of evaluation jobs. An evaluation job can only be deleted if it has following status FAILED , COMPLETED , and STOPPED . You can request up to 25 model evaluation jobs be deleted in a single request."),
    "CreateModelCopyJob" => Requires(&["sourceModelArn", "targetModelName"], "Copies a model to another region so that it can be used there. For more information, see Copy models to be used in other regions in the Amazon Bedrock User Guide ."),
    "CreateProvisionedModelThroughput" => Requires(&["modelUnits", "provisionedModelName", "modelId"], "Creates dedicated throughput for a base or custom model with the model units and for the duration that you specify. For pricing details, see Amazon Bedrock Pricing . For more information, see Provisioned Throughput in the Amazon…"),
    "DeleteCustomModel" => Requires(&["modelIdentifier"], "Deletes a custom model that you created earlier. For more information, see Custom models in the Amazon Bedrock User Guide ."),
    "DeleteImportedModel" => Requires(&["modelIdentifier"], "Deletes a custom model that you imported earlier. For more information, see Import a customized model in the Amazon Bedrock User Guide ."),
    "DeleteInferenceProfile" => Requires(&["inferenceProfileIdentifier"], "Deletes an application inference profile. For more information, see Increase throughput and resilience with cross-region inference in Amazon Bedrock . in the Amazon Bedrock User Guide."),
    "DeleteModelInvocationLoggingConfiguration" => Output("not an inventory record", "Delete the invocation logging."),
    "DeleteProvisionedModelThroughput" => Requires(&["provisionedModelId"], "Deletes a Provisioned Throughput. You can't delete a Provisioned Throughput before the commitment term is over. For more information, see Provisioned Throughput in the Amazon Bedrock User Guide ."),
    "GetAccountDataRetention" => Output("mode, updatedAt", "Returns the account-wide data retention mode for Amazon Bedrock."),
    "GetInferenceProfile" => Requires(&["inferenceProfileIdentifier"], "Gets information about an inference profile. For more information, see Increase throughput and resilience with cross-region inference in Amazon Bedrock . in the Amazon Bedrock User Guide."),
    "GetModelCopyJob" => Requires(&["jobArn"], "Retrieves information about a model copy job. For more information, see Copy models to be used in other regions in the Amazon Bedrock User Guide ."),
    "GetModelCustomizationJob" => Requires(&["jobIdentifier"], "Retrieves the properties associated with a model-customization job, including the status of the job. For more information, see Custom models in the Amazon Bedrock User Guide ."),
    "GetModelImportJob" => Requires(&["jobIdentifier"], "Retrieves the properties associated with import model job, including the status of the job. For more information, see Import a customized model in the Amazon Bedrock User Guide ."),
    "GetModelInvocationLoggingConfiguration" => Output("loggingConfig", "Get the current configuration values for model invocation logging."),
    "GetUseCaseForModelAccess" => Output("formData", "Get usecase for model access."),
    "ListEnforcedGuardrailsConfiguration" => Output("guardrailsConfig", "Lists the account-level enforced guardrail configurations."),
    "ListFoundationModels" => Output("modelSummaries", "Lists Amazon Bedrock foundation models that you can use. You can filter the results with the request parameters. For more information, see Foundation models in the Amazon Bedrock User Guide ."),
    "ListTagsForResource" => Requires(&["resourceARN"], "List the tags associated with the specified resource. For more information, see Tagging resources in the Amazon Bedrock User Guide ."),
    "StopModelCustomizationJob" => Requires(&["jobIdentifier"], "Stops an active model customization job. For more information, see Custom models in the Amazon Bedrock User Guide ."),
    "StopModelInvocationJob" => Requires(&["jobIdentifier"], "Stops a batch inference job. You're only charged for tokens that were already processed. For more information, see Stop a batch inference job ."),
    "TagResource" => Requires(&["resourceARN", "tags"], "Associate tags with a resource. For more information, see Tagging resources in the Amazon Bedrock User Guide ."),
    "UntagResource" => Requires(&["resourceARN", "tagKeys"], "Remove one or more tags from a resource. For more information, see Tagging resources in the Amazon Bedrock User Guide ."),
    "UpdateGuardrail" => Requires(&["guardrailIdentifier", "name", "blockedInputMessaging", "blockedOutputsMessaging"], "Updates a guardrail with the values you specify. Specify a name and optional description . Specify messages for when the guardrail successfully blocks a prompt or a model response in the blockedInputMessaging and…"),
    "UpdateProvisionedModelThroughput" => Requires(&["provisionedModelId"], "Updates the name or associated model for a Provisioned Throughput. For more information, see Provisioned Throughput in the Amazon Bedrock User Guide ."),
}
