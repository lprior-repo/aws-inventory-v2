use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "config-service",
        "DescribeConfigRules",
        "AWS::Config::ConfigRule",
    ),
    operation(
        "config-service",
        "DescribeConfigurationAggregators",
        "AWS::Config::ConfigurationAggregator",
    ),
    operation(
        "config-service",
        "DescribeConfigurationRecorders",
        "AWS::Config::ConfigurationRecorder",
    ),
    operation(
        "config-service",
        "DescribeConformancePacks",
        "AWS::Config::ConformancePack",
    ),
    operation(
        "config-service",
        "DescribeDeliveryChannels",
        "AWS::Config::DeliveryChannel",
    ),
    operation(
        "config-service",
        "DescribeOrganizationConfigRules",
        "AWS::Config::OrganizationConfigRule",
    ),
    operation(
        "config-service",
        "DescribeOrganizationConformancePacks",
        "AWS::Config::OrganizationConformancePack",
    ),
    operation(
        "config-service",
        "DescribeRetentionConfigurations",
        "AWS::ApiOnly::ConfigRetentionConfiguration",
    ),
    operation(
        "config-service",
        "ListConnectors",
        "AWS::ApiOnly::ConfigConnector",
    ),
    operation(
        "config-service",
        "ListResourceEvaluations",
        "AWS::ApiOnly::ConfigResourceEvaluation",
    ),
    operation(
        "config-service",
        "ListStoredQueries",
        "AWS::Config::StoredQuery",
    ),
    operation("connect", "DescribeInstance", "AWS::Connect::Instance"),
    operation(
        "connect",
        "ListContactFlowModules",
        "AWS::Connect::ContactFlowModule",
    ),
    operation("connect", "ListContactFlows", "AWS::Connect::ContactFlow"),
    operation(
        "connect",
        "ListHoursOfOperations",
        "AWS::Connect::HoursOfOperation",
    ),
    operation("connect", "ListInstances", "AWS::Connect::Instance"),
    operation("connect", "ListPhoneNumbersV2", "AWS::Connect::PhoneNumber"),
    operation("connect", "ListPrompts", "AWS::Connect::Prompt"),
    operation("connect", "ListQueues", "AWS::Connect::Queue"),
    operation(
        "connect",
        "ListRoutingProfiles",
        "AWS::Connect::RoutingProfile",
    ),
];
