use super::policy;

reviewed_service! {
    "iot-managed-integrations", vec![
        regional!(ListManagedThings => "Items", arn("Arn"), policy::NEXT)?,
        regional!(ListCredentialLockers => "Items", arn("Arn"), policy::NEXT)?,
        regional!(ListCloudConnectors => "Items", key("Id"), policy::NEXT)?,
        regional!(ListConnectorDestinations => "ConnectorDestinationList", key("Id"), policy::NEXT)?,
        regional!(ListProvisioningProfiles => "Items", arn("Arn"), policy::NEXT)?,
        regional!(ListAccountAssociations => "Items", arn("Arn", "AccountAssociationId"), policy::NEXT)?,
        regional!(ListDestinations => "DestinationList", key("Name", "DeliveryDestinationArn"), policy::NEXT)?,
        regional!(ListEventLogConfigurations => "EventLogConfigurationList", key("Id"), policy::NEXT)?,
        regional!(ListNotificationConfigurations => "NotificationConfigurationList", key(
            "EventType", "DestinationName"
        ), policy::NEXT)?,
        regional!(ListOtaTaskConfigurations => "Items", key("TaskConfigurationId"), policy::NEXT)?,
        regional!(ListOtaTasks => "Tasks", arn("TaskArn", "TaskConfigurationId"), policy::NEXT)?,
    ];
    defer "Approved lists return configuration/association metadata and references, not credential values, device state, OTA bytes or commands. OTA configuration Name is a sensitive-annotated resource label, not a secret. Device discovery/state/schema and detail payloads remain unapproved." => [
        GetAccountAssociation GetCloudConnector GetConnectorDestination GetCredentialLocker
        GetCustomEndpoint GetDefaultEncryptionConfiguration GetDestination GetDeviceDiscovery
        GetEventLogConfiguration GetHubConfiguration GetManagedThing GetManagedThingCapabilities
        GetManagedThingCertificate GetManagedThingConnectivityData GetManagedThingMetaData
        GetManagedThingState GetNotificationConfiguration GetOtaTask GetOtaTaskConfiguration
        GetProvisioningProfile GetRuntimeLogConfiguration GetSchemaVersion ListDeviceDiscoveries
        ListDiscoveredDevices ListManagedThingAccountAssociations ListManagedThingSchemas
        ListOtaTaskExecutions ListSchemaVersions ListTagsForResource
    ];
    Mutating => [
        CreateAccountAssociation CreateCloudConnector CreateConnectorDestination CreateCredentialLocker
        CreateDestination CreateEventLogConfiguration CreateManagedThing CreateNotificationConfiguration
        CreateOtaTask CreateOtaTaskConfiguration CreateProvisioningProfile DeleteAccountAssociation
        DeleteCloudConnector DeleteConnectorDestination DeleteCredentialLocker DeleteDestination
        DeleteEventLogConfiguration DeleteManagedThing DeleteNotificationConfiguration DeleteOtaTask
        DeleteOtaTaskConfiguration DeleteProvisioningProfile DeregisterAccountAssociation
        PutDefaultEncryptionConfiguration PutHubConfiguration PutRuntimeLogConfiguration
        RegisterAccountAssociation RegisterCustomEndpoint ResetRuntimeLogConfiguration
        SendConnectorEvent SendManagedThingCommand StartAccountAssociationRefresh StartDeviceDiscovery
        TagResource UntagResource UpdateAccountAssociation UpdateCloudConnector
        UpdateConnectorDestination UpdateDestination UpdateEventLogConfiguration UpdateManagedThing
        UpdateNotificationConfiguration UpdateOtaTask
    ];
}
