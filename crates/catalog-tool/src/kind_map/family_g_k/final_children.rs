use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::operation;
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

pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MSKConfigurationRevision",
        reason: "A revision is immutable metadata within a configuration, not another CFN Configuration; the pinned CFN registry has no configuration revision type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::KendraExperience",
        reason: "Index-bound hosted experience configuration has no exact type in the pinned CFN registry; endpoint metadata is not indexed search content.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::KendraAccessControlConfiguration",
        reason: "Pinned CFN registry has no access-control configuration kind. An index-qualified metadata identifier is not document ACL contents or a user/group profile.",
    },
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = &[
    operation("guardduty", "ListFilters", "AWS::GuardDuty::Filter"),
    operation(
        "guardduty",
        "ListPublishingDestinations",
        "AWS::GuardDuty::PublishingDestination",
    ),
    operation("identitystore", "ListGroups", "AWS::IdentityStore::Group"),
    operation(
        "greengrass",
        "ListConnectorDefinitionVersions",
        "AWS::Greengrass::ConnectorDefinitionVersion",
    ),
    operation(
        "greengrass",
        "ListCoreDefinitionVersions",
        "AWS::Greengrass::CoreDefinitionVersion",
    ),
    operation(
        "greengrass",
        "ListDeviceDefinitionVersions",
        "AWS::Greengrass::DeviceDefinitionVersion",
    ),
    operation(
        "greengrass",
        "ListFunctionDefinitionVersions",
        "AWS::Greengrass::FunctionDefinitionVersion",
    ),
    operation(
        "greengrass",
        "ListLoggerDefinitionVersions",
        "AWS::Greengrass::LoggerDefinitionVersion",
    ),
    operation(
        "greengrass",
        "ListResourceDefinitionVersions",
        "AWS::Greengrass::ResourceDefinitionVersion",
    ),
    operation(
        "greengrass",
        "ListSubscriptionDefinitionVersions",
        "AWS::Greengrass::SubscriptionDefinitionVersion",
    ),
    operation(
        "greengrass",
        "ListGroupVersions",
        "AWS::Greengrass::GroupVersion",
    ),
    operation("keyspaces", "ListTypes", "AWS::Cassandra::Type"),
    operation("kafka", "ListTopics", "AWS::MSK::Topic"),
    operation("kafka", "ListChannels", "AWS::MSK::Channel"),
    operation(
        "kafka",
        "ListConfigurationRevisions",
        "AWS::ApiOnly::MSKConfigurationRevision",
    ),
    operation("kendra", "ListDataSources", "AWS::Kendra::DataSource"),
    operation("kendra", "ListFaqs", "AWS::Kendra::Faq"),
    operation(
        "kendra",
        "ListExperiences",
        "AWS::ApiOnly::KendraExperience",
    ),
    operation(
        "kendra",
        "ListQuerySuggestionsBlockLists",
        "AWS::Kendra::QuerySuggestionsBlockList",
    ),
    operation("kendra", "ListThesauri", "AWS::Kendra::Thesaurus"),
    operation(
        "kendra",
        "ListFeaturedResultsSets",
        "AWS::Kendra::FeaturedResultsSet",
    ),
    operation(
        "kendra",
        "ListAccessControlConfigurations",
        "AWS::ApiOnly::KendraAccessControlConfiguration",
    ),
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
