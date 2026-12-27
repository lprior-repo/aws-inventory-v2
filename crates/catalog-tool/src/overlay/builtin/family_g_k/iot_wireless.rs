use super::policy;

reviewed_service! {
    "iot-wireless", vec![
        regional!(ListWirelessDevices => "WirelessDeviceList", arn("Arn"), policy::NEXT)?,
        regional!(ListWirelessGateways => "WirelessGatewayList", arn("Arn"), policy::NEXT)?,
        regional!(ListDeviceProfiles => "DeviceProfileList", arn("Arn"), policy::NEXT)?,
        regional!(ListServiceProfiles => "ServiceProfileList", arn("Arn"), policy::NEXT)?,
        regional!(ListDestinations => "DestinationList", arn("Arn"), policy::NEXT)?,
        regional!(ListMulticastGroups => "MulticastGroupList", arn("Arn"), policy::NEXT)?,
        regional!(ListFuotaTasks => "FuotaTaskList", arn("Arn"), policy::NEXT)?,
        regional!(ListNetworkAnalyzerConfigurations => "NetworkAnalyzerConfigurationList", arn(
            "Arn", "Name"
        ), policy::NEXT)?,
        regional!(ListWirelessDeviceImportTasks => "WirelessDeviceImportTaskList", arn(
            "Arn", "Id"
        ), policy::NEXT)?,
        regional!(ListWirelessGatewayTaskDefinitions => "TaskDefinitions", arn("Arn", "Id"), policy::NEXT)?,
    ];
    defer "Approved lists expose device/gateway/profile/destination/multicast/FUOTA metadata. GetWirelessDevice returns application/network session keys and is denied in full. Other credentials, payloads and child families remain unapproved." => [
        GetDestination GetDeviceProfile GetEventConfigurationByResourceTypes GetFuotaTask
        GetLogLevelsByResourceTypes GetMetricConfiguration GetMetrics GetMulticastGroup
        GetMulticastGroupSession GetNetworkAnalyzerConfiguration GetPartnerAccount GetPosition
        GetPositionConfiguration GetPositionEstimate GetResourceEventConfiguration GetResourceLogLevel
        GetResourcePosition GetServiceEndpoint GetServiceProfile GetWirelessDeviceImportTask
        GetWirelessDeviceStatistics GetWirelessGateway GetWirelessGatewayCertificate
        GetWirelessGatewayFirmwareInformation GetWirelessGatewayStatistics GetWirelessGatewayTask
        GetWirelessGatewayTaskDefinition ListDevicesForWirelessDeviceImportTask ListEventConfigurations
        ListMulticastGroupsByFuotaTask ListPartnerAccounts ListPositionConfigurations ListQueuedMessages
        ListTagsForResource
    ];
    Mutating => [
        AssociateAwsAccountWithPartnerAccount AssociateMulticastGroupWithFuotaTask
        AssociateWirelessDeviceWithFuotaTask AssociateWirelessDeviceWithMulticastGroup
        AssociateWirelessDeviceWithThing AssociateWirelessGatewayWithCertificate
        AssociateWirelessGatewayWithThing CancelMulticastGroupSession CreateDestination
        CreateDeviceProfile CreateFuotaTask CreateMulticastGroup CreateNetworkAnalyzerConfiguration
        CreateServiceProfile CreateWirelessDevice CreateWirelessGateway CreateWirelessGatewayTask
        CreateWirelessGatewayTaskDefinition DeleteDestination DeleteDeviceProfile DeleteFuotaTask
        DeleteMulticastGroup DeleteNetworkAnalyzerConfiguration DeleteQueuedMessages
        DeleteServiceProfile DeleteWirelessDevice DeleteWirelessDeviceImportTask DeleteWirelessGateway
        DeleteWirelessGatewayTask DeleteWirelessGatewayTaskDefinition DeregisterWirelessDevice
        DisassociateAwsAccountFromPartnerAccount DisassociateMulticastGroupFromFuotaTask
        DisassociateWirelessDeviceFromFuotaTask DisassociateWirelessDeviceFromMulticastGroup
        DisassociateWirelessDeviceFromThing DisassociateWirelessGatewayFromCertificate
        DisassociateWirelessGatewayFromThing PutPositionConfiguration PutResourceLogLevel
        ResetAllResourceLogLevels ResetResourceLogLevel SendDataToMulticastGroup
        SendDataToWirelessDevice StartBulkAssociateWirelessDeviceWithMulticastGroup
        StartBulkDisassociateWirelessDeviceFromMulticastGroup StartFuotaTask StartMulticastGroupSession
        StartSingleWirelessDeviceImportTask StartWirelessDeviceImportTask TagResource TestWirelessDevice
        UntagResource UpdateDestination UpdateEventConfigurationByResourceTypes UpdateFuotaTask
        UpdateLogLevelsByResourceTypes UpdateMetricConfiguration UpdateMulticastGroup
        UpdateNetworkAnalyzerConfiguration UpdatePartnerAccount UpdatePosition
        UpdateResourceEventConfiguration UpdateResourcePosition UpdateWirelessDevice
        UpdateWirelessDeviceImportTask UpdateWirelessGateway
    ];
    Secret => [GetWirelessDevice];
}
