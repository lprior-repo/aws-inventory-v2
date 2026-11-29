use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CancelFlowExecutions",
            deferred_missing_binding(
                &["flowName"],
                "Cancels active runs for a flow. You can cancel all of the active runs for a flow, or you can cancel specific runs by providing their IDs. You can cancel a flow run only when the run is in progress. You can't cancel a run that has…",
            ),
        ),
        (
            "CreateConnectorProfile",
            deferred_missing_binding(
                &[
                    "connectorProfileName",
                    "connectorType",
                    "connectionMode",
                    "connectorProfileConfig",
                ],
                "Creates a new connector profile associated with your Amazon Web Services account. There is a soft quota of 100 connector profiles per Amazon Web Services account. If you need more connector profiles than this quota allows, you…",
            ),
        ),
        (
            "CreateFlow",
            deferred_missing_binding(
                &[
                    "flowName",
                    "triggerConfig",
                    "sourceFlowConfig",
                    "destinationFlowConfigList",
                    "tasks",
                ],
                "Enables your application to create a new flow using Amazon AppFlow. You must create a connector profile before calling this API. Please note that the Request Syntax below shows syntax for multiple destinations, however, you can…",
            ),
        ),
        (
            "DeleteConnectorProfile",
            deferred_missing_binding(
                &["connectorProfileName"],
                "Enables you to delete an existing connector profile.",
            ),
        ),
        (
            "DeleteFlow",
            deferred_missing_binding(
                &["flowName"],
                "Enables your application to delete an existing flow. Before deleting the flow, Amazon AppFlow validates the request by checking the flow configuration and status. You can delete flows one at a time.",
            ),
        ),
        (
            "DescribeConnector",
            deferred_missing_binding(
                &["connectorType"],
                "Describes the given custom connector registered in your Amazon Web Services account. This API can be used for custom connectors that are registered in your account and also for Amazon authored connectors.",
            ),
        ),
        (
            "DescribeConnectorEntity",
            deferred_missing_binding(
                &["connectorEntityName"],
                "Provides details regarding the entity used with the connector, with a description of the data model for each field in that entity.",
            ),
        ),
        (
            "DescribeConnectorProfiles",
            OperationOverlay {
                queryable: vec![path("connectorProfileArn")?],
                ..read(
                    "connectorProfileDetails",
                    Identity::Arn(path("connectorProfileArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "DescribeConnectors",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is connectorConfigurations, connectors; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes the connectors vended by Amazon AppFlow for specified connector types. If you don't specify a connector type, this operation describes all connectors vended by Amazon AppFlow. If there are more connectors than can be…",
            ),
        ),
        (
            "DescribeFlow",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("flowName")?,
                    Binding::From {
                        operation: name("ListFlows")?,
                        path: path("flowName")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("flowArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("flowArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeFlowExecutionRecords",
            deferred_missing_binding(&["flowName"], "Fetches the execution history of the flow."),
        ),
        (
            "ListConnectorEntities",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is connectorEntityMap; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns the list of available connector entities supported by Amazon AppFlow. For example, you can query Salesforce for Account and Opportunity entities, or query ServiceNow for the Incident entity.",
            ),
        ),
        (
            "ListConnectors",
            OperationOverlay {
                queryable: vec![path("connectorLabel")?],
                ..read(
                    "connectors",
                    Identity::Key(vec![path("connectorLabel")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListFlows",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("flowArn")?],
                ..read(
                    "flows",
                    Identity::Arn(path("flowArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Retrieves the tags that are associated with a specified flow.",
            ),
        ),
        (
            "RegisterConnector",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is connectorArn; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Registers a new custom connector with your Amazon Web Services account. Before you can register the connector, you must deploy the associated AWS lambda function in your account.",
            ),
        ),
        (
            "ResetConnectorMetadataCache",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is not an inventory record; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Resets metadata about your connector entities that Amazon AppFlow stored in its cache. Use this action when you want Amazon AppFlow to return the latest information about the data that you have in a source application. Amazon…",
            ),
        ),
        (
            "StartFlow",
            deferred_missing_binding(
                &["flowName"],
                "Activates an existing flow. For on-demand flows, this operation runs the flow immediately. For schedule and event-triggered flows, this operation activates the flow.",
            ),
        ),
        (
            "StopFlow",
            deferred_missing_binding(
                &["flowName"],
                "Deactivates the existing flow. For on-demand flows, this operation returns an unsupportedOperationException error message. For schedule and event-triggered flows, this operation deactivates the flow.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Applies a tag to the specified flow.",
            ),
        ),
        (
            "UnregisterConnector",
            deferred_missing_binding(
                &["connectorLabel"],
                "Unregisters the custom connector registered in your account that matches the connector label provided in the request.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes a tag from the specified flow.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "UpdateConnectorProfile",
            deferred_missing_binding(
                &[
                    "connectorProfileName",
                    "connectionMode",
                    "connectorProfileConfig",
                ],
                "Updates a given connector profile associated with your account.",
            ),
        ),
        (
            "UpdateConnectorRegistration",
            deferred_missing_binding(
                &["connectorLabel"],
                "Updates a custom connector that you've previously registered. This operation updates the connector with one of the following: The latest version of the AWS Lambda function that's assigned to the connector A new AWS Lambda…",
            ),
        ),
        (
            "UpdateFlow",
            deferred_missing_binding(
                &[
                    "flowName",
                    "triggerConfig",
                    "sourceFlowConfig",
                    "destinationFlowConfigList",
                    "tasks",
                ],
                "Updates an existing flow.",
            ),
        ),
    ])
}
