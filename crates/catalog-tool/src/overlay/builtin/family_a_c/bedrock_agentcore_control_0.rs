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
            "GetBrowser",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("browserId", "ListBrowsers", "browserId")?,
                queryable: vec![path("browserArn")?],
                ..super::regional_arn("$", "browserArn", None)?
            },
        ),
        (
            "GetCodeInterpreter",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding(
                    "codeInterpreterId",
                    "ListCodeInterpreters",
                    "codeInterpreterId",
                )?,
                queryable: vec![path("codeInterpreterArn")?],
                ..super::regional_arn("$", "codeInterpreterArn", None)?
            },
        ),
        (
            "GetAgentInsightStore",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding(
                    "agentInsightStoreId",
                    "ListAgentInsightStores",
                    "agentInsightStoreId",
                )?,
                queryable: vec![path("agentInsightStoreArn")?],
                ..super::regional_arn("$", "agentInsightStoreArn", None)?
            },
        ),
        arn_listing(
            "ListAgentInsightStores",
            "agentInsightStores",
            "agentInsightStoreArn",
            "nextToken",
        )?,
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("GetMemory", denied(DenyReason::Content)),
        (
            "ListAgentRuntimeEndpoints",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("agentRuntimeId", "ListAgentRuntimes", "agentRuntimeId")?,
                queryable: vec![path("agentRuntimeEndpointArn")?],
                ..super::regional_arn(
                    "runtimeEndpoints",
                    "agentRuntimeEndpointArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        (
            "ListAgentRuntimeVersions",
            deferred(
                "Lists immutable runtime version history rather than current runtime endpoint inventory.",
            ),
        ),
        (
            "ListAgentRuntimeVersionsByCapacityProvider",
            deferred(
                "Lists agent runtime version history for a capacity provider, not current runtime resource inventory.",
            ),
        ),
        (
            "ListAgentRuntimes",
            OperationOverlay {
                queryable: vec![path("agentRuntimeArn")?, path("agentRuntimeId")?],
                ..super::regional_arn(
                    "agentRuntimes",
                    "agentRuntimeArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        arn_listing(
            "ListApiKeyCredentialProviders",
            "credentialProviders",
            "credentialProviderArn",
            "nextToken",
        )?,
        arn_listing(
            "ListBrowserProfiles",
            "profileSummaries",
            "profileArn",
            "nextToken",
        )?,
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
                ..super::regional_arn(
                    "browserSummaries",
                    "browserArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        arn_listing(
            "ListCapacityProviders",
            "capacityProviders",
            "capacityProviderArn",
            "nextToken",
        )?,
        (
            "ListCodeInterpreters",
            OperationOverlay {
                queryable: vec![path("codeInterpreterArn")?],
                fixed: [(path("type")?, FixedValue::String("CUSTOM".to_owned()))]
                    .into_iter()
                    .collect(),
                ..super::regional_arn(
                    "codeInterpreterSummaries",
                    "codeInterpreterArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        (
            "ListConfigurationBundleVersions",
            deferred(
                "Lists immutable configuration bundle versions rather than current bundle resource inventory.",
            ),
        ),
        arn_listing(
            "ListConfigurationBundles",
            "bundles",
            "bundleArn",
            "nextToken",
        )?,
        arn_listing(
            "ListConsentPortals",
            "consentPortals",
            "consentPortalArn",
            "nextToken",
        )?,
        (
            "ListDatasetExamples",
            deferred(
                "Returns user-provided dataset example content rather than control-plane resource metadata.",
            ),
        ),
        (
            "ListDatasetVersions",
            deferred(
                "Lists immutable published dataset versions rather than current dataset resource inventory.",
            ),
        ),
        arn_listing("ListDatasets", "datasets", "datasetArn", "nextToken")?,
        (
            "ListEvaluators",
            deferred(
                "The modeled collection mixes builtin, third-party and custom evaluators without an ownership request filter; no owned-only selector is available.",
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

reviewed_deferrals! {
    "DeleteGatewayTarget" => Requires(&["gatewayIdentifier", "targetId"], "Deletes a gateway target. You cannot delete a target that is in a pending authorization state ( CREATE_PENDING_AUTH , UPDATE_PENDING_AUTH , or SYNCHRONIZE_PENDING_AUTH ). Wait for the authorization to complete or fail before…"),
    "GetDataset" => Requires(&["datasetId"], "Retrieves dataset metadata. Use the datasetVersion query parameter to retrieve a specific version's metadata. If absent, defaults to DRAFT. For paginated example content, use ListDatasetExamples ."),
    "GetTokenVault" => Output("kmsConfiguration, lastModifiedDate", "Retrieves information about a token vault."),
}
