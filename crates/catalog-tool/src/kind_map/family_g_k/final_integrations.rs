use crate::kind_map::operation_rows::operation_rows;
use crate::kind_map::relation_selectors::relation_rows;
use crate::kind_map::source::api_only_rows;
use crate::kind_map::{ApiOnlyMapping, CfnMapping, OperationMapping, RelationMapping};

pub(super) const CFN: &[CfnMapping<'static>] = &[
    CfnMapping::canonical("AWS::IoTWireless::NetworkAnalyzerConfiguration"),
    CfnMapping::canonical("AWS::IoTWireless::WirelessDeviceImportTask"),
    CfnMapping::canonical("AWS::IoTWireless::TaskDefinition"),
    CfnMapping::canonical("AWS::IVS::StreamKey"),
    CfnMapping::canonical("AWS::IVS::PublicKey"),
    CfnMapping::canonical("AWS::IVS::IngestConfiguration"),
    CfnMapping::canonical("AWS::HealthLake::DataTransformationProfile"),
];

pub(super) const API_ONLY: &[ApiOnlyMapping<'static>] = api_only_rows![
    "AWS::ApiOnly::IoTManagedIntegrationsAccountAssociation" => "Pinned registry has no managed-integrations account-association kind; safe summary has its own association ARN.",
    "AWS::ApiOnly::IoTManagedIntegrationsDestination" => "Pinned registry has no managed-integrations notification destination kind. Name identifies this configuration; DeliveryDestinationArn identifies its referenced delivery target.",
    "AWS::ApiOnly::IoTManagedIntegrationsEventLogConfiguration" => "Pinned registry has no managed-integrations event-log configuration kind; list exposes its configuration Id, not log events.",
    "AWS::ApiOnly::IoTManagedIntegrationsNotificationConfiguration" => "Pinned registry has no managed-integrations notification configuration kind; EventType is its typed lookup key and DestinationName is a reference.",
    "AWS::ApiOnly::IoTManagedIntegrationsOtaTaskConfiguration" => "Pinned registry has no managed-integrations OTA task configuration kind; summary identifies TaskConfigurationId without OTA content.",
    "AWS::ApiOnly::IoTManagedIntegrationsOtaTask" => "Pinned registry has no managed-integrations OTA task kind; summary has TaskArn and status, not device execution payloads.",
    "AWS::ApiOnly::IVSComposition" => "Pinned registry has no IVS Composition kind; account-owned composition summary has its own ARN and destination lifecycle metadata, not stream credentials or media.",
    "AWS::ApiOnly::HealthLakeDataTransformationProfileVersion" => "CFN DataTransformationProfile represents the profile, not every draft/published version; version summaries are source-format/profile/version qualified and contain no transformation definition.",
];

pub(super) const OPERATIONS: &[OperationMapping<'static>] = operation_rows![
    "iot-managed-integrations" => {
        "ListAccountAssociations" => "AWS::ApiOnly::IoTManagedIntegrationsAccountAssociation",
        "ListDestinations" => "AWS::ApiOnly::IoTManagedIntegrationsDestination",
        "ListEventLogConfigurations" => "AWS::ApiOnly::IoTManagedIntegrationsEventLogConfiguration",
        "ListNotificationConfigurations" => "AWS::ApiOnly::IoTManagedIntegrationsNotificationConfiguration",
        "ListOtaTaskConfigurations" => "AWS::ApiOnly::IoTManagedIntegrationsOtaTaskConfiguration",
        "ListOtaTasks" => "AWS::ApiOnly::IoTManagedIntegrationsOtaTask",
    },
    "iot-wireless" => {
        "ListNetworkAnalyzerConfigurations" => "AWS::IoTWireless::NetworkAnalyzerConfiguration",
        "ListWirelessDeviceImportTasks" => "AWS::IoTWireless::WirelessDeviceImportTask",
        "ListWirelessGatewayTaskDefinitions" => "AWS::IoTWireless::TaskDefinition",
    },
    "ivs" => {
        "ListStreamKeys" => "AWS::IVS::StreamKey",
    },
    "ivs-realtime" => {
        "ListPublicKeys" => "AWS::IVS::PublicKey",
        "ListIngestConfigurations" => "AWS::IVS::IngestConfiguration",
        "ListCompositions" => "AWS::ApiOnly::IVSComposition",
    },
    "healthlake" => {
        "ListDataTransformationProfiles" => "AWS::HealthLake::DataTransformationProfile",
        "ListDataTransformationProfileVersions" => "AWS::ApiOnly::HealthLakeDataTransformationProfileVersion",
    },
];

pub(super) const RELATIONS: &[RelationMapping<'static>] = relation_rows![
    selected_account_region => "AWS::ApiOnly::IoTManagedIntegrationsNotificationConfiguration" => "DestinationName" => "AWS::ApiOnly::IoTManagedIntegrationsDestination" => "Name" => "DELIVERS_TO",
    selected_account_region => "AWS::ApiOnly::IoTManagedIntegrationsOtaTask" => "TaskConfigurationId" => "AWS::ApiOnly::IoTManagedIntegrationsOtaTaskConfiguration" => "TaskConfigurationId" => "USES_CONFIGURATION",
    selected_account_region => "AWS::ApiOnly::IVSComposition" => "stageArn" => "AWS::IVS::Stage" => "arn" => "IN_STAGE",
];

pub(super) const REQUEST_RELATIONS: &[RelationMapping<'static>] = relation_rows![
    request_account_region => "AWS::IVS::StreamKey" => "channelArn" => "AWS::IVS::Channel" => "arn" => "IN_CHANNEL",
    request_account_region => "AWS::ApiOnly::HealthLakeDataTransformationProfileVersion" => "ProfileId" => "AWS::HealthLake::DataTransformationProfile" => "ProfileId" => "VERSION_OF",
];
