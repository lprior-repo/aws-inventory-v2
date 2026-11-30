use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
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
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CancelFlowExecutions",
    "CreateConnectorProfile",
    "CreateFlow",
    "DeleteConnectorProfile",
    "DeleteFlow",
    "DescribeConnector",
    "DescribeConnectorEntity",
    "DescribeFlowExecutionRecords",
    "ListTagsForResource",
    "StartFlow",
    "StopFlow",
    "TagResource",
    "UnregisterConnector",
    "UntagResource",
    "UpdateConnectorProfile",
    "UpdateConnectorRegistration",
    "UpdateFlow",
];
