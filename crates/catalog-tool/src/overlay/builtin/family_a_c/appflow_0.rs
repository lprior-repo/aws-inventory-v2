use super::support::*;

plans! { part_0 {
    arn_listing("DescribeConnectorProfiles", "connectorProfileDetails", "connectorProfileArn", "nextToken")?,
    ("DescribeFlow", project!(
            super::regional_arn("$", "flowArn", None)?, ["flowArn"],
            expand: from_binding("flowName", "ListFlows", "flowName")?, tags: Some(path("tags")?))),
    key_listing("ListConnectors", "connectors", "connectorLabel", "nextToken")?,
    ("ListFlows", project!(
            super::regional_arn("flows", "flowArn", Some(("nextToken", "nextToken")))?, ["flowArn"], tags: Some(path("tags")?))),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    CancelFlowExecutions, CreateConnectorProfile, CreateFlow, DeleteConnectorProfile, DeleteFlow,
    DescribeConnector, DescribeConnectorEntity, DescribeFlowExecutionRecords, ListTagsForResource,
    StartFlow, StopFlow, TagResource, UnregisterConnector, UntagResource, UpdateConnectorProfile,
    UpdateConnectorRegistration, UpdateFlow,
}

reviewed_deferrals! {
    "DescribeConnectors" => Output("connectorConfigurations, connectors", "Describes the connectors vended by Amazon AppFlow for specified connector types. If you don't specify a connector type, this operation describes all connectors vended by Amazon AppFlow. If there are more connectors than can be…"),
    "ListConnectorEntities" => Output("connectorEntityMap", "Returns the list of available connector entities supported by Amazon AppFlow. For example, you can query Salesforce for Account and Opportunity entities, or query ServiceNow for the Incident entity."),
    "RegisterConnector" => Output("connectorArn", "Registers a new custom connector with your Amazon Web Services account. Before you can register the connector, you must deploy the associated AWS lambda function in your account."),
    "ResetConnectorMetadataCache" => Output("not an inventory record", "Resets metadata about your connector entities that Amazon AppFlow stored in its cache. Use this action when you want Amazon AppFlow to return the latest information about the data that you have in a source application. Amazon…"),
}
