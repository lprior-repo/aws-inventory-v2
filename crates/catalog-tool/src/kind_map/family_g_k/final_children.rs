use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{
    ApiOnlyMapping, CfnMapping, OperationMapping, RelationMapping, RelationPath, RelationSource,
    RelationTargetsMapping,
};

pub(super) const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::GuardDuty::Filter"),
    CfnMapping::canonical("AWS::GuardDuty::PublishingDestination"),
    CfnMapping::canonical("AWS::IdentityStore::Group"),
    CfnMapping::canonical("AWS::Greengrass::ConnectorDefinitionVersion"),
    CfnMapping::canonical("AWS::Greengrass::CoreDefinitionVersion"),
    CfnMapping::canonical("AWS::Greengrass::DeviceDefinitionVersion"),
    CfnMapping::canonical("AWS::Greengrass::FunctionDefinitionVersion"),
    CfnMapping::canonical("AWS::Greengrass::LoggerDefinitionVersion"),
    CfnMapping::canonical("AWS::Greengrass::ResourceDefinitionVersion"),
    CfnMapping::canonical("AWS::Greengrass::SubscriptionDefinitionVersion"),
    CfnMapping::canonical("AWS::Greengrass::GroupVersion"),
    CfnMapping::canonical("AWS::Cassandra::Type"),
    CfnMapping::canonical("AWS::MSK::Topic"),
    CfnMapping::canonical("AWS::MSK::Channel"),
    CfnMapping::canonical("AWS::Kendra::DataSource"),
    CfnMapping::canonical("AWS::Kendra::Faq"),
    CfnMapping::canonical("AWS::Kendra::QuerySuggestionsBlockList"),
    CfnMapping::canonical("AWS::Kendra::Thesaurus"),
    CfnMapping::canonical("AWS::Kendra::FeaturedResultsSet"),
];

pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::MSKConfigurationRevision" => "A revision is immutable metadata within a configuration, not another CFN Configuration; the pinned CFN registry has no configuration revision type.",
    "AWS::ApiOnly::KendraExperience" => "Index-bound hosted experience configuration has no exact type in the pinned CFN registry; endpoint metadata is not indexed search content.",
    "AWS::ApiOnly::KendraAccessControlConfiguration" => "Pinned CFN registry has no access-control configuration kind. An index-qualified metadata identifier is not document ACL contents or a user/group profile.",
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "guardduty" => {
        "ListFilters" => "AWS::GuardDuty::Filter",
        "ListPublishingDestinations" => "AWS::GuardDuty::PublishingDestination",
    },
    "identitystore" => {
        "ListGroups" => "AWS::IdentityStore::Group",
    },
    "greengrass" => {
        "ListConnectorDefinitionVersions" => "AWS::Greengrass::ConnectorDefinitionVersion",
        "ListCoreDefinitionVersions" => "AWS::Greengrass::CoreDefinitionVersion",
        "ListDeviceDefinitionVersions" => "AWS::Greengrass::DeviceDefinitionVersion",
        "ListFunctionDefinitionVersions" => "AWS::Greengrass::FunctionDefinitionVersion",
        "ListLoggerDefinitionVersions" => "AWS::Greengrass::LoggerDefinitionVersion",
        "ListResourceDefinitionVersions" => "AWS::Greengrass::ResourceDefinitionVersion",
        "ListSubscriptionDefinitionVersions" => "AWS::Greengrass::SubscriptionDefinitionVersion",
        "ListGroupVersions" => "AWS::Greengrass::GroupVersion",
    },
    "keyspaces" => {
        "ListTypes" => "AWS::Cassandra::Type",
    },
    "kafka" => {
        "ListTopics" => "AWS::MSK::Topic",
        "ListChannels" => "AWS::MSK::Channel",
        "ListConfigurationRevisions" => "AWS::ApiOnly::MSKConfigurationRevision",
    },
    "kendra" => {
        "ListDataSources" => "AWS::Kendra::DataSource",
        "ListFaqs" => "AWS::Kendra::Faq",
        "ListExperiences" => "AWS::ApiOnly::KendraExperience",
        "ListQuerySuggestionsBlockLists" => "AWS::Kendra::QuerySuggestionsBlockList",
        "ListThesauri" => "AWS::Kendra::Thesaurus",
        "ListFeaturedResultsSets" => "AWS::Kendra::FeaturedResultsSet",
        "ListAccessControlConfigurations" => "AWS::ApiOnly::KendraAccessControlConfiguration",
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
