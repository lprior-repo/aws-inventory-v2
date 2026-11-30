use super::support::*;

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
