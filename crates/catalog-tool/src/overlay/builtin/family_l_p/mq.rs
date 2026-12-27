use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateBroker, CreateConfiguration, CreateTags, CreateUser, DeleteBroker,
        DeleteConfiguration, DeleteTags, DeleteUser, Promote, RebootBroker, UpdateBroker,
        UpdateConfiguration, UpdateUser,
    ],
    summary => [DescribeBrokerEngineTypes, DescribeBrokerInstanceOptions],
    context("ConfigurationId") => [DescribeConfiguration, ListConfigurationRevisions],
    context("ConfigurationId, ConfigurationRevision") => [DescribeConfigurationRevision],
    context("BrokerId") => [DescribeSharedResources, ListUsers],
    context("BrokerId, Username") => [DescribeUser],
    context("ResourceArn") => [ListTags],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListBrokers", "BrokerSummaries", Id::Arn("BrokerArn"), Next,
        &["BrokerArn", "BrokerId", "BrokerName", "BrokerState", "EngineType", "HostInstanceType"]),
    inventory!(Region "ListConfigurations", "Configurations", Id::Arn("Arn"), Next,
        &["Arn", "EngineType", "Id", "Name"], tags: "Tags"),
    Resource {
        bindings: &[("BrokerId", "ListBrokers", "BrokerId")],
        ..inventory!(Region "DescribeBroker", "$", Id::Arn("BrokerArn"), None,
            &[
                "BrokerArn", "BrokerId", "BrokerName", "BrokerState", "EngineType",
                "HostInstanceType", "PendingHostInstanceType", "StorageType",
            ], tags: "Tags")
    },
];

define_overlay!("mq", GROUPS, RESOURCES);
