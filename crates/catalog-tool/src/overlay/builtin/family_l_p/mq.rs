use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateBroker,
            CreateConfiguration,
            CreateTags,
            CreateUser,
            DeleteBroker,
            DeleteConfiguration,
            DeleteTags,
            DeleteUser,
            Promote,
            RebootBroker,
            UpdateBroker,
            UpdateConfiguration,
            UpdateUser
        ],
        DenyReason::Mutating,
    ),
    Group::summary(ops![
        DescribeBrokerEngineTypes,
        DescribeBrokerInstanceOptions
    ]),
    Group::context(
        ops![DescribeConfiguration, ListConfigurationRevisions],
        "ConfigurationId",
    ),
    Group::context(
        ops![DescribeConfigurationRevision],
        "ConfigurationId, ConfigurationRevision",
    ),
    Group::context(ops![DescribeSharedResources, ListUsers], "BrokerId"),
    Group::context(ops![DescribeUser], "BrokerId, Username"),
    Group::context(ops![ListTags], "ResourceArn"),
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

define_overlay!("mq", GROUPS, RESOURCES);
