use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchDeleteEvaluationJob",
            deferred_missing_binding(
                &["jobIdentifiers"],
                "Deletes a batch of evaluation jobs. An evaluation job can only be deleted if it has following status FAILED , COMPLETED , and STOPPED . You can request up to 25 model evaluation jobs be deleted in a single request.",
            ),
        ),
        (
            "CreateModelCopyJob",
            deferred_missing_binding(
                &["sourceModelArn", "targetModelName"],
                "Copies a model to another region so that it can be used there. For more information, see Copy models to be used in other regions in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "CreateProvisionedModelThroughput",
            deferred_missing_binding(
                &["modelUnits", "provisionedModelName", "modelId"],
                "Creates dedicated throughput for a base or custom model with the model units and for the duration that you specify. For pricing details, see Amazon Bedrock Pricing . For more information, see Provisioned Throughput in the Amazon…",
            ),
        ),
        (
            "DeleteCustomModel",
            deferred_missing_binding(
                &["modelIdentifier"],
                "Deletes a custom model that you created earlier. For more information, see Custom models in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "DeleteImportedModel",
            deferred_missing_binding(
                &["modelIdentifier"],
                "Deletes a custom model that you imported earlier. For more information, see Import a customized model in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "DeleteInferenceProfile",
            deferred_missing_binding(
                &["inferenceProfileIdentifier"],
                "Deletes an application inference profile. For more information, see Increase throughput and resilience with cross-region inference in Amazon Bedrock . in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "DeleteModelInvocationLoggingConfiguration",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Delete the invocation logging.",
            ),
        ),
        (
            "DeleteProvisionedModelThroughput",
            deferred_missing_binding(
                &["provisionedModelId"],
                "Deletes a Provisioned Throughput. You can't delete a Provisioned Throughput before the commitment term is over. For more information, see Provisioned Throughput in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "GetAccountDataRetention",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is mode, updatedAt; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the account-wide data retention mode for Amazon Bedrock.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetCustomModel",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("modelIdentifier")?,
                    Binding::From {
                        operation: name("ListCustomModels")?,
                        path: path("modelArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("modelArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("modelArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetImportedModel",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("modelIdentifier")?,
                    Binding::From {
                        operation: name("ListImportedModels")?,
                        path: path("modelArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("modelArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("modelArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetInferenceProfile",
            deferred_missing_binding(
                &["inferenceProfileIdentifier"],
                "Gets information about an inference profile. For more information, see Increase throughput and resilience with cross-region inference in Amazon Bedrock . in the Amazon Bedrock User Guide.",
            ),
        ),
        (
            "GetModelCopyJob",
            deferred_missing_binding(
                &["jobArn"],
                "Retrieves information about a model copy job. For more information, see Copy models to be used in other regions in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "GetModelCustomizationJob",
            deferred_missing_binding(
                &["jobIdentifier"],
                "Retrieves the properties associated with a model-customization job, including the status of the job. For more information, see Custom models in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "GetModelImportJob",
            deferred_missing_binding(
                &["jobIdentifier"],
                "Retrieves the properties associated with import model job, including the status of the job. For more information, see Import a customized model in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "GetModelInvocationLoggingConfiguration",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is loggingConfig; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Get the current configuration values for model invocation logging.",
            ),
        ),
        (
            "GetProvisionedModelThroughput",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("provisionedModelId")?,
                    Binding::From {
                        operation: name("ListProvisionedModelThroughputs")?,
                        path: path("provisionedModelArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("provisionedModelArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("provisionedModelArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetUseCaseForModelAccess",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is formData; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Get usecase for model access.",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListAdvancedPromptOptimizationJobs",
            OperationOverlay {
                queryable: vec![path("jobArn")?],
                ..read(
                    "jobSummaries",
                    Identity::Arn(path("jobArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListAutomatedReasoningPolicies",
            OperationOverlay {
                queryable: vec![path("policyArn")?],
                ..read(
                    "automatedReasoningPolicySummaries",
                    Identity::Arn(path("policyArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListCustomModelDeployments",
            OperationOverlay {
                queryable: vec![path("customModelDeploymentArn")?],
                ..read(
                    "modelDeploymentSummaries",
                    Identity::Arn(path("customModelDeploymentArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListCustomModels",
            OperationOverlay {
                queryable: vec![path("modelArn")?],
                fixed: [(path("isOwned")?, FixedValue::Boolean(true))]
                    .into_iter()
                    .collect(),
                ..read(
                    "modelSummaries",
                    Identity::Arn(path("modelArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListEnforcedGuardrailsConfiguration",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is guardrailsConfig; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the account-level enforced guardrail configurations.",
            ),
        ),
        (
            "ListEvaluationJobs",
            OperationOverlay {
                queryable: vec![path("jobArn")?],
                ..read(
                    "jobSummaries",
                    Identity::Arn(path("jobArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListFoundationModels",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is modelSummaries; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists Amazon Bedrock foundation models that you can use. You can filter the results with the request parameters. For more information, see Foundation models in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "ListGuardrails",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "guardrails",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListImportedModels",
            OperationOverlay {
                queryable: vec![path("modelArn")?],
                ..read(
                    "modelSummaries",
                    Identity::Arn(path("modelArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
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
                ..read(
                    "inferenceProfileSummaries",
                    Identity::Arn(path("inferenceProfileArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListMarketplaceModelEndpoints",
            OperationOverlay {
                queryable: vec![path("endpointArn")?],
                ..read(
                    "marketplaceModelEndpoints",
                    Identity::Arn(path("endpointArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListModelCopyJobs",
            OperationOverlay {
                queryable: vec![path("jobArn")?],
                ..read(
                    "modelCopyJobSummaries",
                    Identity::Arn(path("jobArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListModelCustomizationJobs",
            OperationOverlay {
                queryable: vec![path("jobArn")?],
                ..read(
                    "modelCustomizationJobSummaries",
                    Identity::Arn(path("jobArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListModelImportJobs",
            OperationOverlay {
                queryable: vec![path("jobArn")?],
                ..read(
                    "modelImportJobSummaries",
                    Identity::Arn(path("jobArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListModelInvocationJobs",
            OperationOverlay {
                queryable: vec![path("jobArn")?],
                ..read(
                    "invocationJobSummaries",
                    Identity::Arn(path("jobArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPromptRouters",
            OperationOverlay {
                fixed: [(path("type")?, FixedValue::String("custom".to_owned()))]
                    .into_iter()
                    .collect(),
                ..read(
                    "promptRouterSummaries",
                    Identity::Arn(path("promptRouterArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListProvisionedModelThroughputs",
            OperationOverlay {
                queryable: vec![path("provisionedModelArn")?],
                ..read(
                    "provisionedModelSummaries",
                    Identity::Arn(path("provisionedModelArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceARN"],
                "List the tags associated with the specified resource. For more information, see Tagging resources in the Amazon Bedrock User Guide .",
            ),
        ),
    ])
}

pub(super) fn part_4() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "StopModelCustomizationJob",
            deferred_missing_binding(
                &["jobIdentifier"],
                "Stops an active model customization job. For more information, see Custom models in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "StopModelInvocationJob",
            deferred_missing_binding(
                &["jobIdentifier"],
                "Stops a batch inference job. You're only charged for tokens that were already processed. For more information, see Stop a batch inference job .",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceARN", "tags"],
                "Associate tags with a resource. For more information, see Tagging resources in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceARN", "tagKeys"],
                "Remove one or more tags from a resource. For more information, see Tagging resources in the Amazon Bedrock User Guide .",
            ),
        ),
        (
            "UpdateGuardrail",
            deferred_missing_binding(
                &[
                    "guardrailIdentifier",
                    "name",
                    "blockedInputMessaging",
                    "blockedOutputsMessaging",
                ],
                "Updates a guardrail with the values you specify. Specify a name and optional description . Specify messages for when the guardrail successfully blocks a prompt or a model response in the blockedInputMessaging and…",
            ),
        ),
        (
            "UpdateProvisionedModelThroughput",
            deferred_missing_binding(
                &["provisionedModelId"],
                "Updates the name or associated model for a Provisioned Throughput. For more information, see Provisioned Throughput in the Amazon Bedrock User Guide .",
            ),
        ),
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
        (
            "ListProjects",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "projectSummaries",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "GetProject",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("projectIdentifier")?,
                    Binding::From {
                        operation: name("ListProjects")?,
                        path: path("arn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "$",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListTrustedAccessPrograms",
            OperationOverlay {
                queryable: vec![path("programId")?],
                ..read(
                    "programSummaries",
                    Identity::Key(vec![path("programId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "GetTrustedAccessProgram",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("programIdentifier")?,
                    Binding::From {
                        operation: name("ListTrustedAccessPrograms")?,
                        path: path("programId")?,
                    },
                )]
                .into_iter()
                .collect(),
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
