use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("iot", "ListPolicies", "AWS::IoT::Policy"),
    operation("iot", "ListBillingGroups", "AWS::IoT::BillingGroup"),
    operation("iot", "ListRoleAliases", "AWS::IoT::RoleAlias"),
    operation(
        "iot",
        "ListDomainConfigurations",
        "AWS::IoT::DomainConfiguration",
    ),
    operation("iot", "ListCustomMetrics", "AWS::IoT::CustomMetric"),
    operation("iot", "DescribeCustomMetric", "AWS::IoT::CustomMetric"),
    operation("iot", "ListDimensions", "AWS::IoT::Dimension"),
    operation(
        "iot",
        "ListAttachedPolicies",
        "AWS::ApiOnly::IoTPolicyAttachment",
    ),
    operation(
        "iot-managed-integrations",
        "ListManagedThings",
        "AWS::ApiOnly::IoTManagedIntegrationsManagedThing",
    ),
    operation(
        "iot-managed-integrations",
        "ListCredentialLockers",
        "AWS::ApiOnly::IoTManagedIntegrationsCredentialLocker",
    ),
    operation(
        "iot-managed-integrations",
        "ListCloudConnectors",
        "AWS::ApiOnly::IoTManagedIntegrationsCloudConnector",
    ),
    operation(
        "iot-managed-integrations",
        "ListConnectorDestinations",
        "AWS::ApiOnly::IoTManagedIntegrationsConnectorDestination",
    ),
    operation(
        "iot-managed-integrations",
        "ListProvisioningProfiles",
        "AWS::ApiOnly::IoTManagedIntegrationsProvisioningProfile",
    ),
    operation(
        "iot-wireless",
        "ListWirelessDevices",
        "AWS::IoTWireless::WirelessDevice",
    ),
    operation(
        "iot-wireless",
        "ListWirelessGateways",
        "AWS::IoTWireless::WirelessGateway",
    ),
    operation(
        "iot-wireless",
        "ListDeviceProfiles",
        "AWS::IoTWireless::DeviceProfile",
    ),
    operation(
        "iot-wireless",
        "ListServiceProfiles",
        "AWS::IoTWireless::ServiceProfile",
    ),
    operation(
        "iot-wireless",
        "ListDestinations",
        "AWS::IoTWireless::Destination",
    ),
    operation(
        "iot-wireless",
        "ListMulticastGroups",
        "AWS::IoTWireless::MulticastGroup",
    ),
    operation(
        "iot-wireless",
        "ListFuotaTasks",
        "AWS::IoTWireless::FuotaTask",
    ),
    operation(
        "iotdeviceadvisor",
        "ListSuiteDefinitions",
        "AWS::IoTCoreDeviceAdvisor::SuiteDefinition",
    ),
    operation("iotfleetwise", "ListFleets", "AWS::IoTFleetWise::Fleet"),
    operation(
        "iotfleetwise",
        "ListSignalCatalogs",
        "AWS::IoTFleetWise::SignalCatalog",
    ),
    operation(
        "iotfleetwise",
        "ListModelManifests",
        "AWS::IoTFleetWise::ModelManifest",
    ),
];
