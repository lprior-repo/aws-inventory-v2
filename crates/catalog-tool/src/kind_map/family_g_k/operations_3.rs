use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "iot" => {
        "ListPolicies" => "AWS::IoT::Policy",
        "ListBillingGroups" => "AWS::IoT::BillingGroup",
        "ListRoleAliases" => "AWS::IoT::RoleAlias",
        "ListDomainConfigurations" => "AWS::IoT::DomainConfiguration",
        "ListCustomMetrics" => "AWS::IoT::CustomMetric",
        "DescribeCustomMetric" => "AWS::IoT::CustomMetric",
        "ListDimensions" => "AWS::IoT::Dimension",
        "ListAttachedPolicies" => "AWS::ApiOnly::IoTPolicyAttachment",
    },
    "iot-managed-integrations" => {
        "ListManagedThings" => "AWS::ApiOnly::IoTManagedIntegrationsManagedThing",
        "ListCredentialLockers" => "AWS::ApiOnly::IoTManagedIntegrationsCredentialLocker",
        "ListCloudConnectors" => "AWS::ApiOnly::IoTManagedIntegrationsCloudConnector",
        "ListConnectorDestinations" => "AWS::ApiOnly::IoTManagedIntegrationsConnectorDestination",
        "ListProvisioningProfiles" => "AWS::ApiOnly::IoTManagedIntegrationsProvisioningProfile",
    },
    "iot-wireless" => {
        "ListWirelessDevices" => "AWS::IoTWireless::WirelessDevice",
        "ListWirelessGateways" => "AWS::IoTWireless::WirelessGateway",
        "ListDeviceProfiles" => "AWS::IoTWireless::DeviceProfile",
        "ListServiceProfiles" => "AWS::IoTWireless::ServiceProfile",
        "ListDestinations" => "AWS::IoTWireless::Destination",
        "ListMulticastGroups" => "AWS::IoTWireless::MulticastGroup",
        "ListFuotaTasks" => "AWS::IoTWireless::FuotaTask",
    },
    "iotdeviceadvisor" => {
        "ListSuiteDefinitions" => "AWS::IoTCoreDeviceAdvisor::SuiteDefinition",
    },
    "iotfleetwise" => {
        "ListFleets" => "AWS::IoTFleetWise::Fleet",
        "ListSignalCatalogs" => "AWS::IoTFleetWise::SignalCatalog",
        "ListModelManifests" => "AWS::IoTFleetWise::ModelManifest",
    },
];
