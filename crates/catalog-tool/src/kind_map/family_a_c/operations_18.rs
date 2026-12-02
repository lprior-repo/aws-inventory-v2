use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "config-service" => {
        "DescribeConfigRules" => "AWS::Config::ConfigRule",
        "DescribeConfigurationAggregators" => "AWS::Config::ConfigurationAggregator",
        "DescribeConfigurationRecorders" => "AWS::Config::ConfigurationRecorder",
        "DescribeConformancePacks" => "AWS::Config::ConformancePack",
        "DescribeDeliveryChannels" => "AWS::Config::DeliveryChannel",
        "DescribeOrganizationConfigRules" => "AWS::Config::OrganizationConfigRule",
        "DescribeOrganizationConformancePacks" => "AWS::Config::OrganizationConformancePack",
        "DescribeRetentionConfigurations" => "AWS::ApiOnly::ConfigRetentionConfiguration",
        "ListConnectors" => "AWS::ApiOnly::ConfigConnector",
        "ListResourceEvaluations" => "AWS::ApiOnly::ConfigResourceEvaluation",
        "ListStoredQueries" => "AWS::Config::StoredQuery",
    },
    "connect" => {
        "DescribeInstance" => "AWS::Connect::Instance",
        "ListContactFlowModules" => "AWS::Connect::ContactFlowModule",
        "ListContactFlows" => "AWS::Connect::ContactFlow",
        "ListHoursOfOperations" => "AWS::Connect::HoursOfOperation",
        "ListInstances" => "AWS::Connect::Instance",
        "ListPhoneNumbersV2" => "AWS::Connect::PhoneNumber",
        "ListPrompts" => "AWS::Connect::Prompt",
        "ListQueues" => "AWS::Connect::Queue",
        "ListRoutingProfiles" => "AWS::Connect::RoutingProfile",
    },
];
