use super::policy;

reviewed_service! {
    "kafkaconnect", vec![
        regional!(ListConnectors => "connectors", arn("connectorArn"), policy::NEXT_LOWER)?,
        regional!(ListCustomPlugins => "customPlugins", arn("customPluginArn"), policy::NEXT_LOWER)?,
        regional!(ListWorkerConfigurations => "workerConfigurations", arn(
            "workerConfigurationArn"
        ), policy::NEXT_LOWER)?,
        (
            "DescribeCustomPlugin",
            listing!(
                "$", policy::arn("customPluginArn")?, None, &["customPluginArn"],
                bind: ("customPluginArn", "ListCustomPlugins", "customPluginArn"),
            )?,
        ),
        (
            "ListConnectorOperations",
            listing!(
                "connectorOperations", policy::arn("connectorOperationArn")?, policy::NEXT_LOWER,
                &["connectorOperationArn"],
                bind: ("connectorArn", "ListConnectors", "connectorArn"),
            )?,
        ),
    ];
    defer "Connector/plugin/worker-configuration summaries and plugin metadata detail are approved. Worker detail returns sensitive propertiesFileContent and is denied, not projected away. Other detail/operation paths remain unapproved." => [DescribeConnector DescribeConnectorOperation ListTagsForResource];
    Mutating => [
        CreateConnector CreateCustomPlugin CreateWorkerConfiguration DeleteConnector DeleteCustomPlugin
        DeleteWorkerConfiguration PauseConnector RestartConnector ResumeConnector TagResource
        UntagResource UpdateConnector
    ];
    Secret => [DescribeWorkerConfiguration];
}
