use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateBroker",
            "CreateConfiguration",
            "CreateTags",
            "CreateUser",
            "DeleteBroker",
            "DeleteConfiguration",
            "DeleteTags",
            "DeleteUser",
            "Promote",
            "RebootBroker",
            "UpdateBroker",
            "UpdateConfiguration",
            "UpdateUser",
        ],
        DenyReason::Mutating,
    ),
    Group::summary(&["DescribeBrokerEngineTypes", "DescribeBrokerInstanceOptions"]),
    Group::context(
        &["DescribeConfiguration", "ListConfigurationRevisions"],
        "ConfigurationId",
    ),
    Group::context(
        &["DescribeConfigurationRevision"],
        "ConfigurationId, ConfigurationRevision",
    ),
    Group::context(&["DescribeSharedResources", "ListUsers"], "BrokerId"),
    Group::context(&["DescribeUser"], "BrokerId, Username"),
    Group::context(&["ListTags"], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListBrokers",
        "BrokerSummaries",
        Id::Arn("BrokerArn"),
        Some(("NextToken", "NextToken")),
        &[
            "BrokerArn",
            "BrokerId",
            "BrokerName",
            "BrokerState",
            "EngineType",
            "HostInstanceType",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListConfigurations",
        "Configurations",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "EngineType", "Id", "Name"],
        Some("Tags"),
    ),
    Resource {
        bindings: &[("BrokerId", "ListBrokers", "BrokerId")],
        ..Resource::regional_inventory(
            "DescribeBroker",
            "$",
            Id::Arn("BrokerArn"),
            None,
            &[
                "BrokerArn",
                "BrokerId",
                "BrokerName",
                "BrokerState",
                "EngineType",
                "HostInstanceType",
                "PendingHostInstanceType",
                "StorageType",
            ],
            Some("Tags"),
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mq", GROUPS, RESOURCES)
}
