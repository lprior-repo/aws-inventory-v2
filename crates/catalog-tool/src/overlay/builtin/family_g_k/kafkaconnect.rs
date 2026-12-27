use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        policy::regional_arn_query(
            "ListConnectors",
            "connectors",
            "connectorArn",
            policy::NEXT_LOWER,
        )?,
        policy::regional_arn_query(
            "ListCustomPlugins",
            "customPlugins",
            "customPluginArn",
            policy::NEXT_LOWER,
        )?,
        policy::regional_arn_query(
            "ListWorkerConfigurations",
            "workerConfigurations",
            "workerConfigurationArn",
            policy::NEXT_LOWER,
        )?,
        (
            "DescribeCustomPlugin",
            policy::query(
                policy::bind(
                    policy::enumerate("$", policy::arn("customPluginArn")?, None)?,
                    "customPluginArn",
                    "ListCustomPlugins",
                    "customPluginArn",
                )?,
                &["customPluginArn"],
            )?,
        ),
        (
            "ListConnectorOperations",
            policy::query(
                policy::bind(
                    policy::enumerate(
                        "connectorOperations",
                        policy::arn("connectorOperationArn")?,
                        policy::NEXT_LOWER,
                    )?,
                    "connectorArn",
                    "ListConnectors",
                    "connectorArn",
                )?,
                &["connectorOperationArn"],
            )?,
        ),
    ];
    policy::finish(
        "kafkaconnect",
        approved,
        DEFERRED,
        "Connector/plugin/worker-configuration summaries and plugin metadata detail are approved. Worker detail returns sensitive propertiesFileContent and is denied, not projected away. Other detail/operation paths remain unapproved.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Secret, SECRET),
        ],
    )
}

const DEFERRED: &[&str] = ops![
    DescribeConnector DescribeConnectorOperation ListTagsForResource
];

const MUTATING: &[&str] = ops![
    CreateConnector CreateCustomPlugin CreateWorkerConfiguration DeleteConnector DeleteCustomPlugin DeleteWorkerConfiguration
    PauseConnector RestartConnector ResumeConnector TagResource UntagResource UpdateConnector
];

const SECRET: &[&str] = ops![DescribeWorkerConfiguration];
