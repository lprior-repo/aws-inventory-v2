use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("pcs", "ListQueues", "AWS::PCS::Queue"),
    operation("personalize", "ListCampaigns", "AWS::Personalize::Campaign"),
    operation(
        "personalize",
        "ListDatasetGroups",
        "AWS::Personalize::DatasetGroup",
    ),
    operation("personalize", "ListDatasets", "AWS::Personalize::Dataset"),
    operation(
        "personalize",
        "ListEventTrackers",
        "AWS::Personalize::EventTracker",
    ),
    operation("personalize", "ListFilters", "AWS::Personalize::Filter"),
    operation(
        "personalize",
        "ListRecommenders",
        "AWS::Personalize::Recommender",
    ),
    operation("personalize", "ListSchemas", "AWS::Personalize::Schema"),
    operation("personalize", "ListSolutions", "AWS::Personalize::Solution"),
    operation(
        "personalize",
        "ListMetricAttributions",
        "AWS::Personalize::MetricAttribution",
    ),
    operation(
        "pinpoint-email",
        "ListConfigurationSets",
        "AWS::PinpointEmail::ConfigurationSet",
    ),
    operation(
        "pinpoint-email",
        "ListDedicatedIpPools",
        "AWS::PinpointEmail::DedicatedIpPool",
    ),
    operation(
        "pinpoint-email",
        "ListEmailIdentities",
        "AWS::PinpointEmail::Identity",
    ),
    operation(
        "pinpoint-sms-voice-v2",
        "DescribeConfigurationSets",
        "AWS::SMSVOICE::ConfigurationSet",
    ),
    operation(
        "pinpoint-sms-voice-v2",
        "DescribeOptOutLists",
        "AWS::SMSVOICE::OptOutList",
    ),
    operation(
        "pinpoint-sms-voice-v2",
        "DescribePhoneNumbers",
        "AWS::SMSVOICE::PhoneNumber",
    ),
    operation(
        "pinpoint-sms-voice-v2",
        "DescribePools",
        "AWS::SMSVOICE::Pool",
    ),
    operation(
        "pinpoint-sms-voice-v2",
        "DescribeProtectConfigurations",
        "AWS::SMSVOICE::ProtectConfiguration",
    ),
    operation(
        "pinpoint-sms-voice-v2",
        "DescribeRegistrations",
        "AWS::SMSVOICE::Registration",
    ),
    operation(
        "pinpoint-sms-voice-v2",
        "DescribeSenderIds",
        "AWS::SMSVOICE::SenderId",
    ),
];
