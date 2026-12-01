use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchDeleteAdvancedPromptOptimizationJob",
            deferred_missing_binding(
                &["jobIdentifiers"],
                "Deletes one or more advanced prompt optimization jobs.",
            ),
        ),
        (
            "BatchDeleteEvaluationJob",
            deferred_missing_binding(
                &["jobIdentifiers"],
                "Deletes a batch of evaluation jobs. An evaluation job can only be deleted if it has following status FAILED , COMPLETED , and STOPPED . You can request up to 25 model evaluation jobs be deleted in a single request.",
            ),
        ),
        (
            "CancelAutomatedReasoningPolicyBuildWorkflow",
            deferred_missing_binding(
                &["policyArn", "buildWorkflowId"],
                "Cancels a running Automated Reasoning policy build workflow. This stops the policy generation process and prevents further processing of the source documents.",
            ),
        ),
        (
            "CreateAdvancedPromptOptimizationJob",
            deferred_missing_binding(
                &[
                    "jobName",
                    "inputConfig",
                    "outputConfig",
                    "modelConfigurations",
                ],
                "Creates an advanced prompt optimization job. The job optimizes your prompt templates for specific models using your evaluation dataset and criteria.",
            ),
        ),
        (
            "CreateAutomatedReasoningPolicy",
            deferred_missing_binding(
                &["name"],
                "Creates an Automated Reasoning policy for Amazon Bedrock Guardrails. Automated Reasoning policies use mathematical techniques to detect hallucinations, suggest corrections, and highlight unstated assumptions in the responses of…",
            ),
        ),
        (
            "CreateAutomatedReasoningPolicyTestCase",
            deferred_missing_binding(
                &[
                    "policyArn",
                    "guardContent",
                    "expectedAggregatedFindingsResult",
                ],
                "Creates a test for an Automated Reasoning policy. Tests validate that your policy works as expected by providing sample inputs and expected outcomes. Use tests to verify policy behavior before deploying to production.",
            ),
        ),
        (
            "CreateAutomatedReasoningPolicyVersion",
            deferred_missing_binding(
                &["policyArn", "lastUpdatedDefinitionHash"],
                "Creates a new version of an existing Automated Reasoning policy. This allows you to iterate on your policy rules while maintaining previous versions for rollback or comparison purposes.",
            ),
        ),
        (
            "CreateCustomModel",
            deferred_missing_binding(
                &["modelName"],
                "Creates a new custom model in Amazon Bedrock. After the model is active, you can use it for inference. You can provide the model data source in one of the following ways: customModelDataSource — Specify a SageMaker AI model…",
            ),
        ),
        (
            "CreateCustomModelDeployment",
            deferred_missing_binding(
                &["modelDeploymentName", "modelArn"],
                "Deploys a custom model for on-demand inference in Amazon Bedrock. After you deploy your custom model, you use the deployment's Amazon Resource Name (ARN) as the modelId parameter when you submit prompts and generate responses…",
            ),
        ),
        (
            "CreateEvaluationJob",
            deferred_missing_binding(
                &[
                    "jobName",
                    "roleArn",
                    "evaluationConfig",
                    "inferenceConfig",
                    "outputDataConfig",
                ],
                "Creates an evaluation job.",
            ),
        ),
        (
            "CreateFoundationModelAgreement",
            deferred_missing_binding(
                &["offerToken", "modelId"],
                "Request a model access agreement for the specified model.",
            ),
        ),
        (
            "CreateGuardrail",
            deferred_missing_binding(
                &["name", "blockedInputMessaging", "blockedOutputsMessaging"],
                "Creates a guardrail to block topics and to implement safeguards for your generative AI applications. You can configure the following policies in a guardrail to avoid undesirable and harmful content, filter out denied topics and…",
            ),
        ),
        (
            "CreateGuardrailVersion",
            deferred_missing_binding(
                &["guardrailIdentifier"],
                "Creates a version of the guardrail. Use this API to create a snapshot of the guardrail when you are satisfied with a configuration, or to compare the configuration with another version.",
            ),
        ),
        (
            "CreateInferenceProfile",
            deferred_missing_binding(
                &["inferenceProfileName", "modelSource"],
                "Creates an application inference profile to track metrics and costs when invoking a model. To create an application inference profile for a foundation model in one region, specify the ARN of the model in that region. To create an…",
            ),
        ),
        (
            "CreateMarketplaceModelEndpoint",
            deferred_missing_binding(
                &["modelSourceIdentifier", "endpointConfig", "endpointName"],
                "Creates an endpoint for a model from Amazon Bedrock Marketplace. The endpoint is hosted by Amazon SageMaker.",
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
            "CreateModelCustomizationJob",
            deferred_missing_binding(
                &[
                    "jobName",
                    "customModelName",
                    "roleArn",
                    "baseModelIdentifier",
                    "trainingDataConfig",
                    "outputDataConfig",
                ],
                "Creates a fine-tuning job to customize a base model. You specify the base foundation model and the location of the training data. After the model-customization job completes successfully, your custom model resource will be ready…",
            ),
        ),
        (
            "CreateModelImportJob",
            deferred_missing_binding(
                &["jobName", "importedModelName", "roleArn", "modelDataSource"],
                "Creates a model import job to import model that you have customized in other environments, such as Amazon SageMaker. For more information, see Import a customized model",
            ),
        ),
        (
            "CreateModelInvocationJob",
            deferred_missing_binding(
                &[
                    "jobName",
                    "roleArn",
                    "modelId",
                    "inputDataConfig",
                    "outputDataConfig",
                ],
                "Creates a batch inference job to invoke a model on multiple prompts. Format your data according to Format your inference data and upload it to an Amazon S3 bucket. For more information, see Process multiple prompts with batch…",
            ),
        ),
        (
            "CreatePromptRouter",
            deferred_missing_binding(
                &[
                    "promptRouterName",
                    "models",
                    "routingCriteria",
                    "fallbackModel",
                ],
                "Creates a prompt router that manages the routing of requests between multiple foundation models based on the routing criteria.",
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
            "DeleteAutomatedReasoningPolicy",
            deferred_missing_binding(
                &["policyArn"],
                "Deletes an Automated Reasoning policy or policy version. This operation is idempotent. If you delete a policy more than once, each call succeeds. Deleting a policy removes it permanently and cannot be undone.",
            ),
        ),
        (
            "DeleteAutomatedReasoningPolicyBuildWorkflow",
            deferred_missing_binding(
                &["policyArn", "buildWorkflowId", "lastUpdatedAt"],
                "Deletes an Automated Reasoning policy build workflow and its associated artifacts. This permanently removes the workflow history and any generated assets.",
            ),
        ),
        (
            "DeleteAutomatedReasoningPolicyTestCase",
            deferred_missing_binding(
                &["policyArn", "testCaseId", "lastUpdatedAt"],
                "Deletes an Automated Reasoning policy test. This operation is idempotent; if you delete a test more than once, each call succeeds.",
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
            "DeleteCustomModelDeployment",
            deferred_missing_binding(
                &["customModelDeploymentIdentifier"],
                "Deletes a custom model deployment. This operation stops the deployment and removes it from your account. After deletion, the deployment ARN can no longer be used for inference requests. The following actions are related to the…",
            ),
        ),
        (
            "DeleteEnforcedGuardrailConfiguration",
            deferred_missing_binding(
                &["configId"],
                "Deletes the account-level enforced guardrail configuration.",
            ),
        ),
        (
            "DeleteFoundationModelAgreement",
            deferred_missing_binding(
                &["modelId"],
                "Delete the model access agreement for the specified model.",
            ),
        ),
        (
            "DeleteGuardrail",
            deferred_missing_binding(
                &["guardrailIdentifier"],
                "Deletes a guardrail. To delete a guardrail, only specify the ARN of the guardrail in the guardrailIdentifier field. If you delete a guardrail, all of its versions will be deleted. To delete a version of a guardrail, specify the…",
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
            "DeleteMarketplaceModelEndpoint",
            deferred_missing_binding(
                &["endpointArn"],
                "Deletes an endpoint for a model from Amazon Bedrock Marketplace.",
            ),
        ),
        (
            "DeleteModelInvocationLoggingConfiguration",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Delete the invocation logging.",
            ),
        ),
        (
            "DeletePromptRouter",
            deferred_missing_binding(
                &["promptRouterArn"],
                "Deletes a specified prompt router. This action cannot be undone.",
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
            "DeleteResourcePolicy",
            deferred_missing_binding(
                &["resourceArn"],
                "Deletes a previously created Bedrock resource policy.",
            ),
        ),
        (
            "DeregisterMarketplaceModelEndpoint",
            deferred_missing_binding(
                &["endpointArn"],
                "Deregisters an endpoint for a model from Amazon Bedrock Marketplace. This operation removes the endpoint's association with Amazon Bedrock but does not delete the underlying Amazon SageMaker endpoint.",
            ),
        ),
        (
            "ExportAutomatedReasoningPolicyVersion",
            deferred_missing_binding(
                &["policyArn"],
                "Exports the policy definition for an Automated Reasoning policy version. Returns the complete policy definition including rules, variables, and custom variable types in a structured format.",
            ),
        ),
        (
            "GetAccountDataRetention",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is mode, updatedAt; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the account-wide data retention mode for Amazon Bedrock.",
            ),
        ),
        (
            "GetAdvancedPromptOptimizationJob",
            deferred_missing_binding(
                &["jobIdentifier"],
                "Gets information about an advanced prompt optimization job.",
            ),
        ),
        (
            "GetAutomatedReasoningPolicy",
            deferred_missing_binding(
                &["policyArn"],
                "Retrieves details about an Automated Reasoning policy or policy version. Returns information including the policy definition, metadata, and timestamps.",
            ),
        ),
        (
            "GetAutomatedReasoningPolicyAnnotations",
            deferred_missing_binding(
                &["policyArn", "buildWorkflowId"],
                "Retrieves the current annotations for an Automated Reasoning policy build workflow. Annotations contain corrections to the rules, variables and types to be applied to the policy.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetAutomatedReasoningPolicyBuildWorkflow",
            deferred_missing_binding(
                &["policyArn", "buildWorkflowId"],
                "Retrieves detailed information about an Automated Reasoning policy build workflow, including its status, configuration, and metadata.",
            ),
        ),
        (
            "GetAutomatedReasoningPolicyBuildWorkflowResultAssets",
            deferred_missing_binding(
                &["policyArn", "buildWorkflowId", "assetType"],
                "Retrieves the resulting assets from a completed Automated Reasoning policy build workflow, including build logs, quality reports, and generated policy artifacts.",
            ),
        ),
        (
            "GetAutomatedReasoningPolicyNextScenario",
            deferred_missing_binding(
                &["policyArn", "buildWorkflowId"],
                "Retrieves the next test scenario for validating an Automated Reasoning policy. This is used during the interactive policy refinement process to test policy behavior.",
            ),
        ),
        (
            "GetAutomatedReasoningPolicyTestCase",
            deferred_missing_binding(
                &["policyArn", "testCaseId"],
                "Retrieves details about a specific Automated Reasoning policy test.",
            ),
        ),
        (
            "GetAutomatedReasoningPolicyTestResult",
            deferred_missing_binding(
                &["policyArn", "buildWorkflowId", "testCaseId"],
                "Retrieves the test result for a specific Automated Reasoning policy test. Returns detailed validation findings and execution status.",
            ),
        ),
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
            "GetCustomModelDeployment",
            deferred_missing_binding(
                &["customModelDeploymentIdentifier"],
                "Retrieves information about a custom model deployment, including its status, configuration, and metadata. Use this operation to monitor the deployment status and retrieve details needed for inference requests. The following…",
            ),
        ),
        (
            "GetEvaluationJob",
            deferred_missing_binding(
                &["jobIdentifier"],
                "Gets information about an evaluation job, such as the status of the job.",
            ),
        ),
        (
            "GetFoundationModel",
            deferred_missing_binding(
                &["modelIdentifier"],
                "Get details about a Amazon Bedrock foundation model.",
            ),
        ),
        (
            "GetFoundationModelAvailability",
            deferred_missing_binding(
                &["modelId"],
                "Get information about the Foundation model availability.",
            ),
        ),
        (
            "GetGuardrail",
            deferred_missing_binding(
                &["guardrailIdentifier"],
                "Gets details about a guardrail. If you don't specify a version, the response returns details for the DRAFT version.",
            ),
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
            "GetMarketplaceModelEndpoint",
            deferred_missing_binding(
                &["endpointArn"],
                "Retrieves details about a specific endpoint for a model from Amazon Bedrock Marketplace.",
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
            "GetModelInvocationJob",
            deferred_missing_binding(
                &["jobIdentifier"],
                "Gets details about a batch inference job. For more information, see Monitor batch inference jobs",
            ),
        ),
        (
            "GetModelInvocationLoggingConfiguration",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is loggingConfig; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Get the current configuration values for model invocation logging.",
            ),
        ),
        (
            "GetPromptRouter",
            deferred_missing_binding(
                &["promptRouterArn"],
                "Retrieves details about a prompt router.",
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
            "GetResourcePolicy",
            deferred_missing_binding(
                &["resourceArn"],
                "Gets the resource policy document for a Bedrock resource",
            ),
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
            "ListAutomatedReasoningPolicyBuildWorkflows",
            deferred_missing_binding(
                &["policyArn"],
                "Lists all build workflows for an Automated Reasoning policy, showing the history of policy creation and modification attempts.",
            ),
        ),
        (
            "ListAutomatedReasoningPolicyTestCases",
            deferred_missing_binding(
                &["policyArn"],
                "Lists tests for an Automated Reasoning policy. We recommend using pagination to ensure that the operation returns quickly and successfully.",
            ),
        ),
        (
            "ListAutomatedReasoningPolicyTestResults",
            deferred_missing_binding(
                &["policyArn", "buildWorkflowId"],
                "Lists test results for an Automated Reasoning policy, showing how the policy performed against various test scenarios and validation checks.",
            ),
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
            "ListFoundationModelAgreementOffers",
            deferred_missing_binding(
                &["modelId"],
                "Get the offers associated with the specified model.",
            ),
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
        (
            "PutAccountDataRetention",
            deferred_missing_binding(
                &["mode"],
                "Sets the account-wide data retention mode for Amazon Bedrock.",
            ),
        ),
        (
            "PutEnforcedGuardrailConfiguration",
            deferred_missing_binding(
                &["guardrailInferenceConfig"],
                "Sets the account-level enforced guardrail configuration.",
            ),
        ),
        (
            "PutModelInvocationLoggingConfiguration",
            deferred_missing_binding(
                &["loggingConfig"],
                "Set the configuration values for model invocation logging.",
            ),
        ),
        (
            "PutResourcePolicy",
            deferred_missing_binding(
                &["resourceArn", "resourcePolicy"],
                "Adds a resource policy for a Bedrock resource.",
            ),
        ),
        (
            "PutUseCaseForModelAccess",
            deferred_missing_binding(&["formData"], "Put usecase for model access."),
        ),
        (
            "RegisterMarketplaceModelEndpoint",
            deferred_missing_binding(
                &["endpointIdentifier", "modelSourceIdentifier"],
                "Registers an existing Amazon SageMaker endpoint with Amazon Bedrock Marketplace, allowing it to be used with Amazon Bedrock APIs.",
            ),
        ),
        (
            "StartAutomatedReasoningPolicyBuildWorkflow",
            deferred_missing_binding(
                &["policyArn", "buildWorkflowType", "sourceContent"],
                "Starts a new build workflow for an Automated Reasoning policy. This initiates the process of analyzing source documents and generating policy rules, variables, and types.",
            ),
        ),
        (
            "StartAutomatedReasoningPolicyTestWorkflow",
            deferred_missing_binding(
                &["policyArn", "buildWorkflowId"],
                "Initiates a test workflow to validate Automated Reasoning policy tests. The workflow executes the specified tests against the policy and generates validation results.",
            ),
        ),
        (
            "StopAdvancedPromptOptimizationJob",
            deferred_missing_binding(
                &["jobIdentifier"],
                "Stops an advanced prompt optimization job that is in progress.",
            ),
        ),
        (
            "StopEvaluationJob",
            deferred_missing_binding(
                &["jobIdentifier"],
                "Stops an evaluation job that is current being created or running.",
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
            "UpdateAutomatedReasoningPolicy",
            deferred_missing_binding(
                &["policyArn", "policyDefinition"],
                "Updates an existing Automated Reasoning policy with new rules, variables, or configuration. This creates a new version of the policy while preserving the previous version.",
            ),
        ),
        (
            "UpdateAutomatedReasoningPolicyAnnotations",
            deferred_missing_binding(
                &[
                    "policyArn",
                    "buildWorkflowId",
                    "annotations",
                    "lastUpdatedAnnotationSetHash",
                ],
                "Updates the annotations for an Automated Reasoning policy build workflow. This allows you to modify extracted rules, variables, and types before finalizing the policy.",
            ),
        ),
        (
            "UpdateAutomatedReasoningPolicyTestCase",
            deferred_missing_binding(
                &[
                    "policyArn",
                    "testCaseId",
                    "guardContent",
                    "lastUpdatedAt",
                    "expectedAggregatedFindingsResult",
                ],
                "Updates an existing Automated Reasoning policy test. You can modify the content, query, expected result, and confidence threshold.",
            ),
        ),
        (
            "UpdateCustomModelDeployment",
            deferred_missing_binding(
                &["modelArn", "customModelDeploymentIdentifier"],
                "Updates a custom model deployment with a new custom model. This allows you to deploy updated models without creating new deployment endpoints.",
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
            "UpdateMarketplaceModelEndpoint",
            deferred_missing_binding(
                &["endpointArn", "endpointConfig"],
                "Updates the configuration of an existing endpoint for a model from Amazon Bedrock Marketplace.",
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
