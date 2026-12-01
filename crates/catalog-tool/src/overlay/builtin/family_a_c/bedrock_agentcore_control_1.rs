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
            "SynchronizeGatewayTargets",
            deferred_missing_binding(
                &["gatewayIdentifier", "targetIdList"],
                "Synchronizes the gateway targets by fetching the latest tool definitions from the target endpoints. You cannot synchronize a target that is in a pending authorization state ( CREATE_PENDING_AUTH , UPDATE_PENDING_AUTH , or…",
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
            "UpdateGateway",
            deferred_missing_binding(
                &["gatewayIdentifier", "name", "roleArn", "authorizerType"],
                "Updates an existing gateway. Replaces the entire gateway configuration. Any optional field that you omit, including fields in protocolConfiguration , is reset. For information about retrieving the current configuration, see…",
            ),
        ),
        (
            "UpdateGatewayTarget",
            deferred_missing_binding(
                &["gatewayIdentifier", "targetId", "targetConfiguration"],
                "Updates an existing gateway target. You cannot update a target that is in a pending authorization state ( CREATE_PENDING_AUTH , UPDATE_PENDING_AUTH , or SYNCHRONIZE_PENDING_AUTH ). Wait for the authorization to complete or fail…",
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
            "ListGatewayRateLimits",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("gatewayIdentifier")?,
                    Binding::From {
                        operation: name("ListGateways")?,
                        path: path("gatewayId")?,
                    },
                )]
                .into_iter()
                .collect(),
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
                bind: [(
                    path("gatewayIdentifier")?,
                    Binding::From {
                        operation: name("ListGateways")?,
                        path: path("gatewayId")?,
                    },
                )]
                .into_iter()
                .collect(),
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
