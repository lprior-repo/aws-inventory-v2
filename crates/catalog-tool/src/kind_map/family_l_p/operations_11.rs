use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "pinpoint-sms-voice-v2" => {
        "DescribeVerifiedDestinationNumbers" => "AWS::SMSVOICE::VerifiedDestinationNumber",
    },
    "pinpoint-sms-voice" => {
        "ListConfigurationSets" => "AWS::ApiOnly::PinpointSmsVoiceConfigurationSet",
    },
    "pinpoint" => {
        "GetApps" => "AWS::Pinpoint::App",
        "GetRecommenderConfigurations" => "AWS::ApiOnly::PinpointRecommenderConfiguration",
    },
    "pipes" => {
        "ListPipes" => "AWS::Pipes::Pipe",
    },
    "proton" => {
        "ListComponents" => "AWS::ApiOnly::ProtonComponent",
        "ListEnvironmentTemplates" => "AWS::Proton::EnvironmentTemplate",
        "ListEnvironments" => "AWS::ApiOnly::ProtonEnvironment",
        "ListRepositories" => "AWS::ApiOnly::ProtonRepository",
        "ListServiceInstances" => "AWS::ApiOnly::ProtonServiceInstance",
        "ListServiceTemplates" => "AWS::Proton::ServiceTemplate",
        "ListServices" => "AWS::ApiOnly::ProtonService",
    },
    "polly" => {
        "ListLexicons" => "AWS::ApiOnly::PollyLexicon",
    },
    "marketplace-agreement" => {
        "SearchAgreements" => "AWS::ApiOnly::MarketplaceAgreement",
    },
    "partnercentral-revenue-measurement" => {
        "ListRevenueAttributions" => "AWS::ApiOnly::PartnerRevenueAttribution",
        "ListMarketplaceRevenueShares" => "AWS::ApiOnly::PartnerMarketplaceRevenueShare",
    },
    "partnercentral-selling" => {
        "ListSolutions" => "AWS::ApiOnly::PartnerSolution",
        "ListEngagements" => "AWS::ApiOnly::PartnerEngagement",
    },
    "pricing-plan-manager" => {
        "ListSubscriptions" => "AWS::ApiOnly::FlatRatePricingSubscription",
    },
    "network-firewall" => {
        "ListContainerAssociations" => "AWS::NetworkFirewall::ContainerAssociation",
    },
    "personalize" => {
        "ListSolutionVersions" => "AWS::ApiOnly::PersonalizeSolutionVersion",
    },
    "pinpoint-sms-voice-v2" => {
        "DescribeNotifyConfigurations" => "AWS::SMSVOICE::NotifyConfiguration",
        "DescribeRcsAgents" => "AWS::SMSVOICE::RcsAgent",
    },
];
