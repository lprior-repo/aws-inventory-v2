use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "bedrock" => {
        "ListInferenceProfiles" => "AWS::Bedrock::ApplicationInferenceProfile",
    },
    "apigatewayv2" => {
        "ListPortals" => "AWS::ApiOnly::ApiGatewayV2Portal",
    },
    "connect" => {
        "ListSecurityProfiles" => "AWS::Connect::SecurityProfile",
        "ListTrafficDistributionGroups" => "AWS::Connect::TrafficDistributionGroup",
    },
    "connectcampaigns" => {
        "DescribeCampaign" => "AWS::ConnectCampaigns::Campaign",
        "ListCampaigns" => "AWS::ConnectCampaigns::Campaign",
    },
    "connectcampaignsv2" => {
        "DescribeCampaign" => "AWS::ConnectCampaignsV2::Campaign",
        "ListCampaigns" => "AWS::ConnectCampaignsV2::Campaign",
    },
    "connectcases" => {
        "GetDomain" => "AWS::Cases::Domain",
        "ListDomains" => "AWS::Cases::Domain",
    },
    "connecthealth" => {
        "ListDomains" => "AWS::ApiOnly::ConnectHealthDomain",
        "ListDatasets" => "AWS::ApiOnly::ConnectHealthDataset",
    },
    "continuum" => {
        "ListCollectors" => "AWS::ApiOnly::ContinuumCollector",
        "ListEnvironments" => "AWS::ApiOnly::ContinuumEnvironment",
        "ListIntegrations" => "AWS::ApiOnly::ContinuumIntegration",
    },
    "controltower" => {
        "ListControlOperations" => "AWS::ApiOnly::ControlTowerControlOperation",
        "ListEnabledBaselines" => "AWS::ControlTower::EnabledBaseline",
        "ListEnabledControls" => "AWS::ControlTower::EnabledControl",
        "ListLandingZoneOperations" => "AWS::ApiOnly::ControlTowerLandingZoneOperation",
    },
    "cost-and-usage-report-service" => {
        "DescribeReportDefinitions" => "AWS::CUR::ReportDefinition",
    },
    "customer-profiles" => {
        "GetDomain" => "AWS::CustomerProfiles::Domain",
        "ListDomains" => "AWS::CustomerProfiles::Domain",
    },
    "cloudwatch-logs" => {
        "ListLogGroups" => "AWS::Logs::LogGroup",
    },
    "config-service" => {
        "ListConfigurationRecorders" => "AWS::Config::ConfigurationRecorder",
        "DescribeConfigRuleEvaluationStatus" => "AWS::ApiOnly::ConfigRuleEvaluationStatus",
        "DescribeConfigurationRecorderStatus" => "AWS::ApiOnly::ConfigurationRecorderStatus",
        "DescribeConformancePackStatus" => "AWS::ApiOnly::ConformancePackStatus",
    },
    "arc-region-switch" => {
        "ListPlansInRegion" => "AWS::ARCRegionSwitch::Plan",
    },
    "batch" => {
        "ListServiceJobs" => "AWS::ApiOnly::BatchServiceJob",
    },
    "chime-sdk-media-pipelines" => {
        "ListMediaCapturePipelines" => "AWS::ApiOnly::ChimeSDKMediaPipelinesMediaPipeline",
    },
    "chime-sdk-voice" => {
        "ListPhoneNumbers" => "AWS::ApiOnly::ChimeSDKVoicePhoneNumber",
        "ListVoiceProfileDomains" => "AWS::ApiOnly::ChimeSDKVoiceProfileDomain",
    },
    "cloudformation" => {
        "ListTypes" => "AWS::ApiOnly::CloudFormationRegistryType",
        "ListTypeVersions" => "AWS::ApiOnly::CloudFormationRegistryTypeVersion",
    },
    "codebuild" => {
        "ListSourceCredentials" => "AWS::CodeBuild::SourceCredential",
    },
    "cloudfront" => {
        "GetDistribution" => "AWS::CloudFront::Distribution",
        "ListDistributions" => "AWS::CloudFront::Distribution",
    },
];
