use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "mq", &[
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
}
