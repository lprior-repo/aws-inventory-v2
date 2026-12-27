use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        policy::regional_arn_query(
            "ListWirelessDevices",
            "WirelessDeviceList",
            "Arn",
            policy::NEXT,
        )?,
        policy::regional_arn_query(
            "ListWirelessGateways",
            "WirelessGatewayList",
            "Arn",
            policy::NEXT,
        )?,
        policy::regional_arn_query(
            "ListDeviceProfiles",
            "DeviceProfileList",
            "Arn",
            policy::NEXT,
        )?,
        policy::regional_arn_query(
            "ListServiceProfiles",
            "ServiceProfileList",
            "Arn",
            policy::NEXT,
        )?,
        policy::regional_arn_query("ListDestinations", "DestinationList", "Arn", policy::NEXT)?,
        policy::regional_arn_query(
            "ListMulticastGroups",
            "MulticastGroupList",
            "Arn",
            policy::NEXT,
        )?,
        policy::regional_arn_query("ListFuotaTasks", "FuotaTaskList", "Arn", policy::NEXT)?,
        policy::regional_query(
            "ListNetworkAnalyzerConfigurations",
            "NetworkAnalyzerConfigurationList",
            policy::arn("Arn")?,
            policy::NEXT,
            &["Arn", "Name"],
        )?,
        policy::regional_query(
            "ListWirelessDeviceImportTasks",
            "WirelessDeviceImportTaskList",
            policy::arn("Arn")?,
            policy::NEXT,
            &["Arn", "Id"],
        )?,
        policy::regional_query(
            "ListWirelessGatewayTaskDefinitions",
            "TaskDefinitions",
            policy::arn("Arn")?,
            policy::NEXT,
            &["Arn", "Id"],
        )?,
    ];
    policy::finish(
        "iot-wireless",
        approved,
        DEFERRED,
        "Approved lists expose device/gateway/profile/destination/multicast/FUOTA metadata. GetWirelessDevice returns application/network session keys and is denied in full. Other credentials, payloads and child families remain unapproved.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Secret, SECRET),
        ],
    )
}

const DEFERRED: &[&str] = ops![
    GetDestination GetDeviceProfile GetEventConfigurationByResourceTypes GetFuotaTask GetLogLevelsByResourceTypes GetMetricConfiguration
    GetMetrics GetMulticastGroup GetMulticastGroupSession GetNetworkAnalyzerConfiguration GetPartnerAccount GetPosition
    GetPositionConfiguration GetPositionEstimate GetResourceEventConfiguration GetResourceLogLevel GetResourcePosition GetServiceEndpoint
    GetServiceProfile GetWirelessDeviceImportTask GetWirelessDeviceStatistics GetWirelessGateway GetWirelessGatewayCertificate GetWirelessGatewayFirmwareInformation
    GetWirelessGatewayStatistics GetWirelessGatewayTask GetWirelessGatewayTaskDefinition ListDevicesForWirelessDeviceImportTask ListEventConfigurations ListMulticastGroupsByFuotaTask
    ListPartnerAccounts ListPositionConfigurations ListQueuedMessages ListTagsForResource
];

const MUTATING: &[&str] = ops![
    AssociateAwsAccountWithPartnerAccount AssociateMulticastGroupWithFuotaTask AssociateWirelessDeviceWithFuotaTask AssociateWirelessDeviceWithMulticastGroup AssociateWirelessDeviceWithThing AssociateWirelessGatewayWithCertificate
    AssociateWirelessGatewayWithThing CancelMulticastGroupSession CreateDestination CreateDeviceProfile CreateFuotaTask CreateMulticastGroup
    CreateNetworkAnalyzerConfiguration CreateServiceProfile CreateWirelessDevice CreateWirelessGateway CreateWirelessGatewayTask CreateWirelessGatewayTaskDefinition
    DeleteDestination DeleteDeviceProfile DeleteFuotaTask DeleteMulticastGroup DeleteNetworkAnalyzerConfiguration DeleteQueuedMessages
    DeleteServiceProfile DeleteWirelessDevice DeleteWirelessDeviceImportTask DeleteWirelessGateway DeleteWirelessGatewayTask DeleteWirelessGatewayTaskDefinition
    DeregisterWirelessDevice DisassociateAwsAccountFromPartnerAccount DisassociateMulticastGroupFromFuotaTask DisassociateWirelessDeviceFromFuotaTask DisassociateWirelessDeviceFromMulticastGroup DisassociateWirelessDeviceFromThing
    DisassociateWirelessGatewayFromCertificate DisassociateWirelessGatewayFromThing PutPositionConfiguration PutResourceLogLevel ResetAllResourceLogLevels ResetResourceLogLevel
    SendDataToMulticastGroup SendDataToWirelessDevice StartBulkAssociateWirelessDeviceWithMulticastGroup StartBulkDisassociateWirelessDeviceFromMulticastGroup StartFuotaTask StartMulticastGroupSession
    StartSingleWirelessDeviceImportTask StartWirelessDeviceImportTask TagResource TestWirelessDevice UntagResource UpdateDestination
    UpdateEventConfigurationByResourceTypes UpdateFuotaTask UpdateLogLevelsByResourceTypes UpdateMetricConfiguration UpdateMulticastGroup UpdateNetworkAnalyzerConfiguration
    UpdatePartnerAccount UpdatePosition UpdateResourceEventConfiguration UpdateResourcePosition UpdateWirelessDevice UpdateWirelessDeviceImportTask
    UpdateWirelessGateway
];

const SECRET: &[&str] = ops![GetWirelessDevice];
