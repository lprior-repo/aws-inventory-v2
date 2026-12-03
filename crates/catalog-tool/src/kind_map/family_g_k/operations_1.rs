use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "greengrass" => {
        "ListDeviceDefinitions" => "AWS::Greengrass::DeviceDefinition",
        "ListFunctionDefinitions" => "AWS::Greengrass::FunctionDefinition",
        "ListResourceDefinitions" => "AWS::Greengrass::ResourceDefinition",
        "ListSubscriptionDefinitions" => "AWS::Greengrass::SubscriptionDefinition",
        "ListLoggerDefinitions" => "AWS::Greengrass::LoggerDefinition",
        "ListConnectorDefinitions" => "AWS::Greengrass::ConnectorDefinition",
    },
    "greengrassv2" => {
        "ListComponents" => "AWS::ApiOnly::GreengrassComponent",
        "ListComponentVersions" => "AWS::GreengrassV2::ComponentVersion",
        "ListCoreDevices" => "AWS::ApiOnly::GreengrassCoreDevice",
        "ListDeployments" => "AWS::GreengrassV2::Deployment",
        "DescribeComponent" => "AWS::GreengrassV2::ComponentVersion",
    },
    "groundstation" => {
        "ListConfigs" => "AWS::GroundStation::Config",
        "ListDataflowEndpointGroups" => "AWS::GroundStation::DataflowEndpointGroup",
        "ListMissionProfiles" => "AWS::GroundStation::MissionProfile",
        "ListSatellites" => "AWS::ApiOnly::GroundStationSatellite",
        "GetMissionProfile" => "AWS::GroundStation::MissionProfile",
    },
    "guardduty" => {
        "ListDetectors" => "AWS::GuardDuty::Detector",
        "ListMalwareProtectionPlans" => "AWS::GuardDuty::MalwareProtectionPlan",
    },
    "healthlake" => {
        "ListFHIRDatastores" => "AWS::HealthLake::FHIRDatastore",
        "DescribeFHIRDatastore" => "AWS::HealthLake::FHIRDatastore",
    },
];
