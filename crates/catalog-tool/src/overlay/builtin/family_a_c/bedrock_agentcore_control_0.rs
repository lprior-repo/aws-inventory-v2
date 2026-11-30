use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "CreateGateway",
        deferred_missing_binding(
            &["name", "roleArn", "authorizerType"],
            "Creates a gateway for Amazon Bedrock Agent. A gateway serves as an integration point between your agent and external services. If you specify CUSTOM_JWT as the authorizerType , you must provide an authorizerConfiguration .",
        ),
    )])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteGatewayTarget",
            deferred_missing_binding(
                &["gatewayIdentifier", "targetId"],
                "Deletes a gateway target. You cannot delete a target that is in a pending authorization state ( CREATE_PENDING_AUTH , UPDATE_PENDING_AUTH , or SYNCHRONIZE_PENDING_AUTH ). Wait for the authorization to complete or fail before…",
            ),
        ),
        (
            "GetBrowser",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("browserId")?,
                    Binding::From {
                        operation: name("ListBrowsers")?,
                        path: path("browserId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("browserArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("browserArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetCodeInterpreter",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("codeInterpreterId")?,
                    Binding::From {
                        operation: name("ListCodeInterpreters")?,
                        path: path("codeInterpreterId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("codeInterpreterArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("codeInterpreterArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetDataset",
            deferred_missing_binding(
                &["datasetId"],
                "Retrieves dataset metadata. Use the datasetVersion query parameter to retrieve a specific version's metadata. If absent, defaults to DRAFT. For paginated example content, use ListDatasetExamples .",
            ),
        ),
        (
            "GetAgentInsightStore",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("agentInsightStoreId")?,
                    Binding::From {
                        operation: name("ListAgentInsightStores")?,
                        path: path("agentInsightStoreId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("agentInsightStoreArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("agentInsightStoreArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListAgentInsightStores",
            OperationOverlay {
                queryable: vec![path("agentInsightStoreArn")?],
                ..read(
                    "agentInsightStores",
                    Identity::Arn(path("agentInsightStoreArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("GetMemory", denied(DenyReason::Content)),
        (
            "GetTokenVault",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is kmsConfiguration, lastModifiedDate; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves information about a token vault.",
            ),
        ),
        (
            "ListAgentRuntimes",
            OperationOverlay {
                queryable: vec![path("agentRuntimeArn")?],
                ..read(
                    "agentRuntimes",
                    Identity::Arn(path("agentRuntimeArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListApiKeyCredentialProviders",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is credentialProviders; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all API key credential providers in your account.",
            ),
        ),
        (
            "ListBrowserProfiles",
            OperationOverlay {
                queryable: vec![path("profileArn")?],
                ..read(
                    "profileSummaries",
                    Identity::Arn(path("profileArn")?),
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
            "ListBrowsers",
            OperationOverlay {
                queryable: vec![path("browserArn")?],
                fixed: [(path("type")?, FixedValue::String("CUSTOM".to_owned()))]
                    .into_iter()
                    .collect(),
                ..read(
                    "browserSummaries",
                    Identity::Arn(path("browserArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListCapacityProviders",
            OperationOverlay {
                queryable: vec![path("capacityProviderArn")?],
                ..read(
                    "capacityProviders",
                    Identity::Arn(path("capacityProviderArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListCodeInterpreters",
            OperationOverlay {
                queryable: vec![path("codeInterpreterArn")?],
                fixed: [(path("type")?, FixedValue::String("CUSTOM".to_owned()))]
                    .into_iter()
                    .collect(),
                ..read(
                    "codeInterpreterSummaries",
                    Identity::Arn(path("codeInterpreterArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListConfigurationBundles",
            OperationOverlay {
                queryable: vec![path("bundleArn")?],
                ..read(
                    "bundles",
                    Identity::Arn(path("bundleArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListConsentPortals",
            OperationOverlay {
                queryable: vec![path("consentPortalArn")?],
                ..read(
                    "consentPortals",
                    Identity::Arn(path("consentPortalArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListDatasets",
            OperationOverlay {
                queryable: vec![path("datasetArn")?],
                ..read(
                    "datasets",
                    Identity::Arn(path("datasetArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListEvaluators",
            deferred(
                "The modeled collection mixes builtin, third-party and custom evaluators without an ownership request filter; no owned-only selector is available.",
            ),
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
            "ListHarnesses",
            OperationOverlay {
                queryable: vec![path("arn")?],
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
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is credentialProviders; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all OAuth2 credential providers in your account.",
            ),
        ),
        (
            "ListOnlineEvaluationConfigs",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is onlineEvaluationConfigs; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all online evaluation configurations in the account, providing summary information about each configuration's status and settings.",
            ),
        ),
        (
            "ListPaymentCredentialProviders",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is credentialProviders; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all payment credential providers in the account.",
            ),
        ),
        (
            "ListPaymentManagers",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is paymentManagers; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists all payment managers in the account.",
            ),
        ),
        (
            "ListPolicyEngineSummaries",
            OperationOverlay {
                queryable: vec![path("policyEngineArn")?],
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
                "No safe resource collection plan is approved for this modeled operation. Its output is policyEngines; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves a list of policy engines within the AgentCore Policy system. This operation supports pagination to help administrators discover and manage policy engines across their account. Each policy engine serves as a container…",
            ),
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
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddDatasetExamples",
    "BatchPutGatewayRateLimits",
    "CreateAgentRuntime",
    "CreateAgentRuntimeEndpoint",
    "CreateApiKeyCredentialProvider",
    "CreateBrowser",
    "CreateBrowserProfile",
    "CreateCapacityProvider",
    "CreateCodeInterpreter",
    "CreateConfigurationBundle",
    "CreateConsentPortal",
    "CreateDataset",
    "CreateDatasetVersion",
    "CreateEvaluator",
    "CreateGatewayRateLimit",
    "CreateGatewayRule",
    "CreateGatewayTarget",
    "CreateHarness",
    "CreateHarnessEndpoint",
    "CreateMemory",
    "CreateOauth2CredentialProvider",
    "CreateOnlineEvaluationConfig",
    "CreatePaymentConnector",
    "CreatePaymentCredentialProvider",
    "CreatePaymentManager",
    "CreatePolicy",
    "CreatePolicyEngine",
    "CreateRegistry",
    "CreateRegistryRecord",
    "CreateWorkloadIdentity",
    "DeleteAgentRuntime",
    "DeleteAgentRuntimeEndpoint",
    "DeleteApiKeyCredentialProvider",
    "DeleteBrowser",
    "DeleteBrowserProfile",
    "DeleteCapacityProvider",
    "DeleteCodeInterpreter",
    "DeleteConfigurationBundle",
    "DeleteConsentPortal",
    "DeleteDataset",
    "DeleteDatasetExamples",
    "DeleteEvaluator",
    "DeleteGateway",
    "DeleteGatewayRateLimit",
    "DeleteGatewayRule",
    "DeleteHarness",
    "DeleteHarnessEndpoint",
    "DeleteMemory",
    "DeleteOauth2CredentialProvider",
    "DeleteOnlineEvaluationConfig",
    "DeletePaymentConnector",
    "DeletePaymentCredentialProvider",
    "DeletePaymentManager",
    "DeletePolicy",
    "DeletePolicyEngine",
    "DeleteRegistry",
    "DeleteRegistryRecord",
    "DeleteResourcePolicy",
    "DeleteWorkloadIdentity",
    "GetAgentRuntime",
    "GetAgentRuntimeEndpoint",
    "GetApiKeyCredentialProvider",
    "GetBrowserProfile",
    "GetCapacityProvider",
    "GetConfigurationBundle",
    "GetConfigurationBundleVersion",
    "GetConsentPortal",
    "GetEvaluator",
    "GetGateway",
    "GetGatewayRateLimit",
    "GetGatewayRule",
    "GetGatewayTarget",
    "GetHarness",
    "GetHarnessEndpoint",
    "GetOauth2CredentialProvider",
    "GetOnlineEvaluationConfig",
    "GetPaymentConnector",
    "GetPaymentCredentialProvider",
    "GetPaymentManager",
    "GetPolicy",
    "GetPolicyEngine",
    "GetPolicyEngineSummary",
    "GetPolicyGeneration",
    "GetPolicyGenerationSummary",
    "GetPolicySummary",
    "GetRegistry",
    "GetRegistryRecord",
    "GetResourcePolicy",
    "GetWorkloadIdentity",
    "ListAgentRuntimeEndpoints",
    "ListAgentRuntimeVersions",
    "ListAgentRuntimeVersionsByCapacityProvider",
    "ListConfigurationBundleVersions",
    "ListDatasetExamples",
    "ListDatasetVersions",
    "ListGatewayRateLimits",
    "ListGatewayRules",
    "ListGatewayTargets",
    "ListHarnessEndpoints",
    "ListHarnessVersions",
    "ListPaymentConnectors",
    "ListPolicies",
    "ListPolicyGenerationAssets",
    "ListPolicyGenerationSummaries",
    "ListPolicyGenerations",
    "ListPolicySummaries",
    "ListTagsForResource",
    "PutResourcePolicy",
    "ResetTokenVaultKeyMaterial",
    "SetTokenVaultCMK",
    "StartPolicyGeneration",
    "SubmitRegistryRecordForApproval",
    "TagResource",
    "UntagResource",
    "UpdateAgentRuntime",
    "UpdateAgentRuntimeEndpoint",
    "UpdateApiKeyCredentialProvider",
    "UpdateCapacityProvider",
    "UpdateConfigurationBundle",
    "UpdateConsentPortal",
    "UpdateDatasetExamples",
    "UpdateEvaluator",
    "UpdateGatewayRateLimit",
    "UpdateGatewayRule",
    "UpdateHarness",
    "UpdateHarnessEndpoint",
    "UpdateMemory",
    "UpdateOauth2CredentialProvider",
    "UpdateOnlineEvaluationConfig",
    "UpdatePaymentConnector",
    "UpdatePaymentCredentialProvider",
    "UpdatePaymentManager",
    "UpdatePolicy",
    "UpdatePolicyEngine",
    "UpdateRegistry",
    "UpdateRegistryRecord",
    "UpdateRegistryRecordStatus",
    "UpdateWorkloadIdentity",
];
