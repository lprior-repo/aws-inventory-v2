use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{
    ApiOnlyMapping, CfnMapping, OperationMapping, RelationMapping, RelationPath, RelationSource,
    RelationTargetsMapping,
};

pub(super) const CFN: &[CfnMapping<'static>] = crate::kind_map::source::canonical_rows![
    GuardDuty => [Filter, PublishingDestination],
    IdentityStore => [Group],
    Greengrass => [ConnectorDefinitionVersion, CoreDefinitionVersion, DeviceDefinitionVersion,
        FunctionDefinitionVersion, LoggerDefinitionVersion, ResourceDefinitionVersion,
        SubscriptionDefinitionVersion, GroupVersion],
    Cassandra => [Type],
    MSK => [Topic, Channel],
    Kendra => [DataSource, Faq, QuerySuggestionsBlockList, Thesaurus, FeaturedResultsSet],
];

pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::MSKConfigurationRevision" => "A revision is immutable metadata within a configuration, not another CFN Configuration; the pinned CFN registry has no configuration revision type.",
    "AWS::ApiOnly::KendraExperience" => "Index-bound hosted experience configuration has no exact type in the pinned CFN registry; endpoint metadata is not indexed search content.",
    "AWS::ApiOnly::KendraAccessControlConfiguration" => "Pinned CFN registry has no access-control configuration kind. An index-qualified metadata identifier is not document ACL contents or a user/group profile.",
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "guardduty" => {
        GuardDuty::Filter => [ListFilters],
        GuardDuty::PublishingDestination => [ListPublishingDestinations],
    },
    "identitystore" => { IdentityStore::Group => [ListGroups] },
    "greengrass" => {
        Greengrass::ConnectorDefinitionVersion => [ListConnectorDefinitionVersions],
        Greengrass::CoreDefinitionVersion => [ListCoreDefinitionVersions],
        Greengrass::DeviceDefinitionVersion => [ListDeviceDefinitionVersions],
        Greengrass::FunctionDefinitionVersion => [ListFunctionDefinitionVersions],
        Greengrass::LoggerDefinitionVersion => [ListLoggerDefinitionVersions],
        Greengrass::ResourceDefinitionVersion => [ListResourceDefinitionVersions],
        Greengrass::SubscriptionDefinitionVersion => [ListSubscriptionDefinitionVersions],
        Greengrass::GroupVersion => [ListGroupVersions],
    },
    "keyspaces" => { Cassandra::Type => [ListTypes] },
    "kafka" => {
        MSK::Topic => [ListTopics],
        MSK::Channel => [ListChannels],
        ApiOnly::MSKConfigurationRevision => [ListConfigurationRevisions],
    },
    "kendra" => {
        Kendra::DataSource => [ListDataSources],
        Kendra::Faq => [ListFaqs],
        ApiOnly::KendraExperience => [ListExperiences],
        Kendra::QuerySuggestionsBlockList => [ListQuerySuggestionsBlockLists],
        Kendra::Thesaurus => [ListThesauri],
        Kendra::FeaturedResultsSet => [ListFeaturedResultsSets],
        ApiOnly::KendraAccessControlConfiguration => [ListAccessControlConfigurations],
    },
];

pub(super) const REQUEST_RELATIONS: &[RelationMapping<'static>] = relation_rows![
    request_root_text_account_region => "AWS::GuardDuty::Filter" => "DetectorId" => "AWS::GuardDuty::Detector" => "IN_DETECTOR",
    request_root_text_account_region => "AWS::GuardDuty::PublishingDestination" => "DetectorId" => "AWS::GuardDuty::Detector" => "IN_DETECTOR",
    request_account_region => "AWS::IdentityStore::Group" => "IdentityStoreId" => "AWS::ApiOnly::IdentityStore" => "IdentityStoreId" => "IN_IDENTITY_STORE",
    request_account_region => "AWS::Greengrass::ConnectorDefinitionVersion" => "ConnectorDefinitionId" => "AWS::Greengrass::ConnectorDefinition" => "Id" => "VERSION_OF",
    request_account_region => "AWS::Greengrass::CoreDefinitionVersion" => "CoreDefinitionId" => "AWS::Greengrass::CoreDefinition" => "Id" => "VERSION_OF",
    request_account_region => "AWS::Greengrass::DeviceDefinitionVersion" => "DeviceDefinitionId" => "AWS::Greengrass::DeviceDefinition" => "Id" => "VERSION_OF",
    request_account_region => "AWS::Greengrass::FunctionDefinitionVersion" => "FunctionDefinitionId" => "AWS::Greengrass::FunctionDefinition" => "Id" => "VERSION_OF",
    request_account_region => "AWS::Greengrass::LoggerDefinitionVersion" => "LoggerDefinitionId" => "AWS::Greengrass::LoggerDefinition" => "Id" => "VERSION_OF",
    request_account_region => "AWS::Greengrass::ResourceDefinitionVersion" => "ResourceDefinitionId" => "AWS::Greengrass::ResourceDefinition" => "Id" => "VERSION_OF",
    request_account_region => "AWS::Greengrass::SubscriptionDefinitionVersion" => "SubscriptionDefinitionId" => "AWS::Greengrass::SubscriptionDefinition" => "Id" => "VERSION_OF",
    request_account_region => "AWS::Greengrass::GroupVersion" => "GroupId" => "AWS::Greengrass::Group" => "Id" => "VERSION_OF",
    request_account_region => "AWS::Cassandra::Type" => "keyspaceName" => "AWS::Cassandra::Keyspace" => "keyspaceName" => "IN_KEYSPACE",
    request_account_region => "AWS::MSK::Topic" => "ClusterArn" => "AWS::MSK::Cluster" => "ClusterArn" => "IN_CLUSTER",
    request_account_region => "AWS::MSK::Channel" => "ClusterArn" => "AWS::MSK::Cluster" => "ClusterArn" => "IN_CLUSTER",
    request_account_region => "AWS::ApiOnly::MSKConfigurationRevision" => "Arn" => "AWS::MSK::Configuration" => "Arn" => "VERSION_OF",
    request_account_region => "AWS::Kendra::DataSource" => "IndexId" => "AWS::Kendra::Index" => "Id" => "IN_INDEX",
    request_account_region => "AWS::Kendra::Faq" => "IndexId" => "AWS::Kendra::Index" => "Id" => "IN_INDEX",
    request_account_region => "AWS::ApiOnly::KendraExperience" => "IndexId" => "AWS::Kendra::Index" => "Id" => "IN_INDEX",
    request_account_region => "AWS::Kendra::QuerySuggestionsBlockList" => "IndexId" => "AWS::Kendra::Index" => "Id" => "IN_INDEX",
    request_account_region => "AWS::Kendra::Thesaurus" => "IndexId" => "AWS::Kendra::Index" => "Id" => "IN_INDEX",
    request_account_region => "AWS::Kendra::FeaturedResultsSet" => "IndexId" => "AWS::Kendra::Index" => "Id" => "IN_INDEX",
    request_account_region => "AWS::ApiOnly::KendraAccessControlConfiguration" => "IndexId" => "AWS::Kendra::Index" => "Id" => "IN_INDEX",
];

pub(super) const RELATION_TARGETS: &[RelationTargetsMapping<'static>] = &[
    RelationTargetsMapping {
        source_kind: "AWS::MSK::Topic",
        source: RelationSource::Request(RelationPath::Fields("ClusterArn")),
        relation: "IN_CLUSTER",
        target_kinds: &["AWS::MSK::Cluster", "AWS::MSK::ServerlessCluster"],
    },
    RelationTargetsMapping {
        source_kind: "AWS::MSK::Channel",
        source: RelationSource::Request(RelationPath::Fields("ClusterArn")),
        relation: "IN_CLUSTER",
        target_kinds: &["AWS::MSK::Cluster", "AWS::MSK::ServerlessCluster"],
    },
];
