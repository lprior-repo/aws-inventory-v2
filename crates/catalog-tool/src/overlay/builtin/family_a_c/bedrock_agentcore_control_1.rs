use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "ListWorkloadIdentities",
        list_arn_items("workloadIdentityArn", "workloadIdentities")?,
    )])
}
pub(super) fn part_4() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        key_listing("ListGateways", "items", "gatewayId", "nextToken")?,
        (
            "ListGatewayRateLimits",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("gatewayIdentifier", "ListGateways", "gatewayId")?,
                queryable: vec![path("rateLimitId")?],
                ..read(
                    "rateLimits",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("gatewayIdentifier")?),
                        IdentityField::Selected(path("rateLimitId")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListGatewayRules",
            deferred(
                "The gateway rule collection includes system-managed entries and has no request filter to exclude them from customer-owned rule inventory.",
            ),
        ),
        (
            "ListGatewayTargets",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("gatewayIdentifier", "ListGateways", "gatewayId")?,
                exclude_response_members: vec![path("items.authorizationData")?],
                queryable: vec![path("targetId")?],
                ..read(
                    "items",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("gatewayIdentifier")?),
                        IdentityField::Selected(path("targetId")?),
                    ]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListHarnessEndpoints",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("harnessId", "ListHarnesses", "harnessId")?,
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
            list_arn_and_id_items("arn", "harnessId", "harnesses")?,
        ),
        ("ListMemories", list_arn_items("arn", "memories")?),
        (
            "ListOauth2CredentialProviders",
            list_arn_items("credentialProviderArn", "credentialProviders")?,
        ),
        (
            "ListOnlineEvaluationConfigs",
            list_arn_items("onlineEvaluationConfigArn", "onlineEvaluationConfigs")?,
        ),
        (
            "ListPaymentConnectors",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding(
                    "paymentManagerId",
                    "ListPaymentManagers",
                    "paymentManagerId",
                )?,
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
            list_arn_items("credentialProviderArn", "credentialProviders")?,
        ),
        (
            "ListPaymentManagers",
            list_arn_and_id_items("paymentManagerArn", "paymentManagerId", "paymentManagers")?,
        ),
        (
            "ListPolicies",
            deferred(
                "Returns customer policy definitions and policy content; ListPolicySummaries provides inventory metadata without the policy body.",
            ),
        ),
        (
            "ListPolicyEngineSummaries",
            list_arn_and_id_items("policyEngineArn", "policyEngineId", "policyEngines")?,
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
                bind: from_binding(
                    "policyEngineId",
                    "ListPolicyEngineSummaries",
                    "policyEngineId",
                )?,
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
            deferred(
                "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: the bedrock-agentcore namespace for AWS Agent Registry shut down on October 30, 2026; enumerate registries with agent-registry-control ListRegistries.",
            ),
        ),
    ])
}

fn list_arn_items(arn: &str, items: &str) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        queryable: vec![path(arn)?],
        ..read(
            items,
            Identity::Arn(path(arn)?),
            Scope::Region,
            token("nextToken", "nextToken")?,
        )?
    })
}

fn list_arn_and_id_items(arn: &str, id: &str, items: &str) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        queryable: vec![path(arn)?, path(id)?],
        ..read(
            items,
            Identity::Arn(path(arn)?),
            Scope::Region,
            token("nextToken", "nextToken")?,
        )?
    })
}

reviewed_deferrals! {
    "ListRegistryRecords" => Requires(&["registryId"], "Lists registry records within a registry. You can optionally filter results using the name , status , and descriptorType parameters. When multiple filters are specified, they are combined using AND logic."),
    "ListTagsForResource" => Requires(&["resourceArn"], "Lists the tags associated with the specified resource. This feature is currently available only for AgentCore Runtime, Browser, Browser Profile, Code Interpreter tool, and Gateway."),
    "RotatePaymentConnectorCredentials" => Requires(&["paymentManagerId", "paymentConnectorId", "credentialsToRotate"], "Replaces the service-managed credentials of a payment connector with newly issued credentials. Use this operation only for payment connectors with a provisionMode of QUICK_CREATE . For payment connectors with a provisionMode of…"),
    "SynchronizeGatewayTargets" => Requires(&["gatewayIdentifier", "targetIdList"], "Synchronizes the gateway targets by fetching the latest tool definitions from the target endpoints. You cannot synchronize a target that is in a pending authorization state ( CREATE_PENDING_AUTH , UPDATE_PENDING_AUTH , or…"),
    "UpdateDataset" => Requires(&["datasetId"], "Updates a dataset's metadata. Synchronous operation. Only provided fields are updated; omitted fields remain unchanged. To modify dataset content, use AddDatasetExamples , UpdateDatasetExamples , or DeleteDatasetExamples ."),
    "UpdateGateway" => Requires(&["gatewayIdentifier", "name", "roleArn", "authorizerType"], "Updates an existing gateway. Replaces the entire gateway configuration. Any optional field that you omit, including fields in protocolConfiguration , is reset. For information about retrieving the current configuration, see…"),
    "UpdateGatewayTarget" => Requires(&["gatewayIdentifier", "targetId", "targetConfiguration"], "Updates an existing gateway target. You cannot update a target that is in a pending authorization state ( CREATE_PENDING_AUTH , UPDATE_PENDING_AUTH , or SYNCHRONIZE_PENDING_AUTH ). Wait for the authorization to complete or fail…"),
}
