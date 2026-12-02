use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "pcs" => {
        "ListQueues" => "AWS::PCS::Queue",
    },
    "personalize" => {
        "ListCampaigns" => "AWS::Personalize::Campaign",
        "ListDatasetGroups" => "AWS::Personalize::DatasetGroup",
        "ListDatasets" => "AWS::Personalize::Dataset",
        "ListEventTrackers" => "AWS::Personalize::EventTracker",
        "ListFilters" => "AWS::Personalize::Filter",
        "ListRecommenders" => "AWS::Personalize::Recommender",
        "ListSchemas" => "AWS::Personalize::Schema",
        "ListSolutions" => "AWS::Personalize::Solution",
        "ListMetricAttributions" => "AWS::Personalize::MetricAttribution",
    },
    "pinpoint-email" => {
        "ListConfigurationSets" => "AWS::PinpointEmail::ConfigurationSet",
        "ListDedicatedIpPools" => "AWS::PinpointEmail::DedicatedIpPool",
        "ListEmailIdentities" => "AWS::PinpointEmail::Identity",
    },
    "pinpoint-sms-voice-v2" => {
        "DescribeConfigurationSets" => "AWS::SMSVOICE::ConfigurationSet",
        "DescribeOptOutLists" => "AWS::SMSVOICE::OptOutList",
        "DescribePhoneNumbers" => "AWS::SMSVOICE::PhoneNumber",
        "DescribePools" => "AWS::SMSVOICE::Pool",
        "DescribeProtectConfigurations" => "AWS::SMSVOICE::ProtectConfiguration",
        "DescribeRegistrations" => "AWS::SMSVOICE::Registration",
        "DescribeSenderIds" => "AWS::SMSVOICE::SenderId",
    },
];
