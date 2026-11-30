use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListWorkloadIdentities",
            OperationOverlay {
                queryable: vec![path("workloadIdentityArn")?],
                ..read(
                    "workloadIdentities",
                    Identity::Arn(path("workloadIdentityArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "PutResourcePolicy",
            deferred_missing_binding(
                &["resourceArn", "policy"],
                "Creates or updates a resource-based policy for a resource with the specified resourceArn. This feature is currently available only for AgentCore Runtime and Gateway.",
            ),
        ),
        (
            "ResetTokenVaultKeyMaterial",
            deferred_missing_binding(
                &["tokenVaultId"],
                "Resets the key material for a token vault whose customer managed KMS key has been deleted, and re-encrypts the token vault with an Amazon Web Services managed key so that you can use the token vault again. This operation can't be…",
            ),
        ),
        (
            "RotatePaymentConnectorCredentials",
            deferred_missing_binding(
                &[
                    "paymentManagerId",
                    "paymentConnectorId",
                    "credentialsToRotate",
                ],
                "Replaces the service-managed credentials of a payment connector with newly issued credentials. Use this operation only for payment connectors with a provisionMode of QUICK_CREATE . For payment connectors with a provisionMode of…",
            ),
        ),
        (
            "SetTokenVaultCMK",
            deferred_missing_binding(
                &["kmsConfiguration"],
                "Sets the customer master key (CMK) for a token vault.",
            ),
        ),
        (
            "StartPolicyGeneration",
            deferred_missing_binding(
                &["policyEngineId", "resource", "content", "name"],
                "Initiates the AI-powered generation of Dogwood policies from natural language descriptions within the AgentCore Policy system. This feature enables both technical and non-technical users to create policies by describing their…",
            ),
        ),
        (
            "SubmitRegistryRecordForApproval",
            deferred_missing_binding(
                &["registryId", "recordId"],
                "Submits a registry record for approval. This transitions the record from DRAFT status to PENDING_APPROVAL status. If the registry has auto-approval enabled, the record is automatically approved.",
            ),
        ),
        (
            "SynchronizeGatewayTargets",
            deferred_missing_binding(
                &["gatewayIdentifier", "targetIdList"],
                "Synchronizes the gateway targets by fetching the latest tool definitions from the target endpoints. You cannot synchronize a target that is in a pending authorization state ( CREATE_PENDING_AUTH , UPDATE_PENDING_AUTH , or…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Associates the specified tags to a resource with the specified resourceArn. If existing tags on a resource are not specified in the request parameters, they are not changed. When a resource is deleted, the tags associated with…",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes the specified tags from the specified resource. This feature is currently available only for AgentCore Runtime, Browser, Browser Profile, Code Interpreter tool, and Gateway.",
            ),
        ),
        (
            "UpdateAgentRuntime",
            deferred_missing_binding(
                &["agentRuntimeId", "agentRuntimeArtifact", "roleArn"],
                "Updates an existing Amazon Secure Agent.",
            ),
        ),
        (
            "UpdateAgentRuntimeEndpoint",
            deferred_missing_binding(
                &["agentRuntimeId", "endpointName"],
                "Updates an existing Amazon Bedrock AgentCore Runtime endpoint.",
            ),
        ),
        (
            "UpdateApiKeyCredentialProvider",
            deferred_missing_binding(
                &["name"],
                "Updates an existing API key credential provider.",
            ),
        ),
        (
            "UpdateCapacityProvider",
            deferred_missing_binding(
                &["capacityProviderId"],
                "Updates a capacity provider. Only the description can be changed. To change other configuration, such as instance types, networking, or storage, create a new capacity provider.",
            ),
        ),
        (
            "UpdateConfigurationBundle",
            deferred_missing_binding(
                &["bundleId", "parentVersionIds", "commitMessage"],
                "Updates a configuration bundle by creating a new version with the specified changes. Each update creates a new version in the version history.",
            ),
        ),
        (
            "UpdateConsentPortal",
            deferred_missing_binding(
                &["consentPortalIdentifier"],
                "Updates an existing consent portal.",
            ),
        ),
        (
            "UpdateDataset",
            deferred_missing_binding(
                &["datasetId"],
                "Updates a dataset's metadata. Synchronous operation. Only provided fields are updated; omitted fields remain unchanged. To modify dataset content, use AddDatasetExamples , UpdateDatasetExamples , or DeleteDatasetExamples .",
            ),
        ),
        (
            "UpdateDatasetExamples",
            deferred_missing_binding(
                &["datasetId", "examples"],
                "Updates multiple existing examples in-place on DRAFT. All examples are validated against the dataset's schema type before any writes occur. If any example fails validation, the entire batch is rejected (all-or-nothing semantics).",
            ),
        ),
        (
            "UpdateEvaluator",
            deferred_missing_binding(
                &["evaluatorId"],
                "Updates a custom evaluator's configuration, description, or evaluation level. Built-in evaluators cannot be updated. The evaluator must not be locked for modification.",
            ),
        ),
        (
            "UpdateGateway",
            deferred_missing_binding(
                &["gatewayIdentifier", "name", "roleArn", "authorizerType"],
                "Updates an existing gateway. Replaces the entire gateway configuration. Any optional field that you omit, including fields in protocolConfiguration , is reset. For information about retrieving the current configuration, see…",
            ),
        ),
        (
            "UpdateGatewayRateLimit",
            deferred_missing_binding(
                &["gatewayIdentifier", "rateLimitId", "entries"],
                "Updates the entries of a gateway rate limit. The dimension keys are immutable after creation.",
            ),
        ),
        (
            "UpdateGatewayRule",
            deferred_missing_binding(
                &["gatewayIdentifier", "ruleId"],
                "Updates a gateway rule's priority, conditions, actions, or description.",
            ),
        ),
        (
            "UpdateGatewayTarget",
            deferred_missing_binding(
                &["gatewayIdentifier", "targetId", "targetConfiguration"],
                "Updates an existing gateway target. You cannot update a target that is in a pending authorization state ( CREATE_PENDING_AUTH , UPDATE_PENDING_AUTH , or SYNCHRONIZE_PENDING_AUTH ). Wait for the authorization to complete or fail…",
            ),
        ),
        (
            "UpdateHarness",
            deferred_missing_binding(&["harnessId"], "Operation to update a harness."),
        ),
        (
            "UpdateHarnessEndpoint",
            deferred_missing_binding(
                &["harnessId", "endpointName"],
                "Operation to update a harness endpoint.",
            ),
        ),
        (
            "UpdateMemory",
            deferred_missing_binding(
                &["memoryId"],
                "Update an Amazon Bedrock AgentCore Memory resource memory.",
            ),
        ),
        (
            "UpdateOauth2CredentialProvider",
            deferred_missing_binding(
                &[
                    "name",
                    "credentialProviderVendor",
                    "oauth2ProviderConfigInput",
                ],
                "Updates an existing OAuth2 credential provider.",
            ),
        ),
        (
            "UpdateOnlineEvaluationConfig",
            deferred_missing_binding(
                &["onlineEvaluationConfigId"],
                "Updates an online evaluation configuration's settings, including rules, data sources, evaluators, and execution status. Changes take effect immediately for ongoing evaluations.",
            ),
        ),
        (
            "UpdatePaymentConnector",
            deferred_missing_binding(
                &["paymentManagerId", "paymentConnectorId"],
                "Updates an existing payment connector. This operation uses PATCH semantics, so you only need to specify the fields you want to change.",
            ),
        ),
        (
            "UpdatePaymentCredentialProvider",
            deferred_missing_binding(
                &[
                    "name",
                    "credentialProviderVendor",
                    "providerConfigurationInput",
                ],
                "Updates an existing payment credential provider with new authentication credentials.",
            ),
        ),
        (
            "UpdatePaymentManager",
            deferred_missing_binding(
                &["paymentManagerId"],
                "Updates an existing payment manager. This operation uses PATCH semantics, so you only need to specify the fields you want to change.",
            ),
        ),
        (
            "UpdatePolicy",
            deferred_missing_binding(
                &["policyEngineId", "policyId"],
                "Updates an existing policy within the AgentCore Policy system. This operation allows modification of the policy description and definition while maintaining the policy's identity. The updated policy is validated against the Cedar…",
            ),
        ),
        (
            "UpdatePolicyEngine",
            deferred_missing_binding(
                &["policyEngineId"],
                "Updates an existing policy engine within the AgentCore Policy system. This operation allows modification of the policy engine description while maintaining its identity. This is an asynchronous operation. Use the GetPolicyEngine…",
            ),
        ),
        (
            "UpdateRegistry",
            deferred_missing_binding(
                &["registryId"],
                "Updates an existing registry. This operation uses PATCH semantics, so you only need to specify the fields you want to change.",
            ),
        ),
        (
            "UpdateRegistryRecord",
            deferred_missing_binding(
                &["registryId", "recordId"],
                "Updates an existing registry record. This operation uses PATCH semantics, so you only need to specify the fields you want to change. The update is processed asynchronously and returns HTTP 202 Accepted.",
            ),
        ),
        (
            "UpdateRegistryRecordStatus",
            deferred_missing_binding(
                &["registryId", "recordId", "status", "statusReason"],
                "Updates the status of a registry record. Use this operation to approve, reject, or deprecate a registry record.",
            ),
        ),
        (
            "UpdateWorkloadIdentity",
            deferred_missing_binding(&["name"], "Updates an existing workload identity."),
        ),
    ])
}
pub(super) fn part_4() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListGateways",
            OperationOverlay {
                queryable: vec![path("gatewayId")?],
                ..read(
                    "items",
                    Identity::Key(vec![path("gatewayId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListHarnessEndpoints",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("harnessId")?,
                    Binding::From {
                        operation: name("ListHarnesses")?,
                        path: path("harnessId")?,
                    },
                )]
                .into_iter()
                .collect(),
                exclude_response_members: vec![path("endpoints.failureReason")?],
                queryable: vec![path("arn")?],
                ..read(
                    "endpoints",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListHarnessVersions",
            deferred(
                "Lists immutable harness version history rather than current harness endpoint inventory.",
            ),
        ),
        (
            "ListHarnesses",
            OperationOverlay {
                queryable: vec![path("arn")?, path("harnessId")?],
                ..read(
                    "harnesses",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListMemories",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "memories",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListOauth2CredentialProviders",
            OperationOverlay {
                queryable: vec![path("credentialProviderArn")?],
                ..read(
                    "credentialProviders",
                    Identity::Arn(path("credentialProviderArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListOnlineEvaluationConfigs",
            OperationOverlay {
                queryable: vec![path("onlineEvaluationConfigArn")?],
                ..read(
                    "onlineEvaluationConfigs",
                    Identity::Arn(path("onlineEvaluationConfigArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPaymentConnectors",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("paymentManagerId")?,
                    Binding::From {
                        operation: name("ListPaymentManagers")?,
                        path: path("paymentManagerId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("paymentConnectorId")?],
                ..read(
                    "paymentConnectors",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("paymentManagerId")?),
                        IdentityField::Selected(path("paymentConnectorId")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPaymentCredentialProviders",
            OperationOverlay {
                queryable: vec![path("credentialProviderArn")?],
                ..read(
                    "credentialProviders",
                    Identity::Arn(path("credentialProviderArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPaymentManagers",
            OperationOverlay {
                queryable: vec![path("paymentManagerArn")?, path("paymentManagerId")?],
                ..read(
                    "paymentManagers",
                    Identity::Arn(path("paymentManagerArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPolicies",
            deferred(
                "Returns customer policy definitions and policy content; ListPolicySummaries provides inventory metadata without the policy body.",
            ),
        ),
        (
            "ListPolicyEngineSummaries",
            OperationOverlay {
                queryable: vec![path("policyEngineArn")?, path("policyEngineId")?],
                ..read(
                    "policyEngines",
                    Identity::Arn(path("policyEngineArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPolicyEngines",
            deferred(
                "ListPolicyEngineSummaries already enumerates these policy-engine resources under the same ARN identity; this list would duplicate the existing inventory collection.",
            ),
        ),
        (
            "ListPolicyGenerationAssets",
            deferred(
                "Returns generated policy assets and policy text rather than control-plane resource metadata.",
            ),
        ),
        (
            "ListPolicyGenerationSummaries",
            deferred(
                "Lists policy-generation run summaries with execution status and findings, not persistent policy resources.",
            ),
        ),
        (
            "ListPolicyGenerations",
            deferred(
                "Lists policy-generation request and execution records rather than persistent policy resources.",
            ),
        ),
        (
            "ListPolicySummaries",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("policyEngineId")?,
                    Binding::From {
                        operation: name("ListPolicyEngineSummaries")?,
                        path: path("policyEngineId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("policyArn")?],
                ..read(
                    "policies",
                    Identity::Arn(path("policyArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListRegistries",
            OperationOverlay {
                queryable: vec![path("registryArn")?],
                ..read(
                    "registries",
                    Identity::Arn(path("registryArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListRegistryRecords",
            deferred_missing_binding(
                &["registryId"],
                "Lists registry records within a registry. You can optionally filter results using the name , status , and descriptorType parameters. When multiple filters are specified, they are combined using AND logic.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Lists the tags associated with the specified resource. This feature is currently available only for AgentCore Runtime, Browser, Browser Profile, Code Interpreter tool, and Gateway.",
            ),
        ),
    ])
}
