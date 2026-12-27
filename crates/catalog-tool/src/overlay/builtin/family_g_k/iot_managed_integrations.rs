use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        policy::regional_arn_query("ListManagedThings", "Items", "Arn", policy::NEXT)?,
        policy::regional_arn_query("ListCredentialLockers", "Items", "Arn", policy::NEXT)?,
        policy::regional_query(
            "ListCloudConnectors",
            "Items",
            policy::key("Id")?,
            policy::NEXT,
            &["Id"],
        )?,
        policy::regional_query(
            "ListConnectorDestinations",
            "ConnectorDestinationList",
            policy::key("Id")?,
            policy::NEXT,
            &["Id"],
        )?,
        policy::regional_arn_query("ListProvisioningProfiles", "Items", "Arn", policy::NEXT)?,
        policy::regional_query(
            "ListAccountAssociations",
            "Items",
            policy::arn("Arn")?,
            policy::NEXT,
            &["Arn", "AccountAssociationId"],
        )?,
        policy::regional_query(
            "ListDestinations",
            "DestinationList",
            policy::key("Name")?,
            policy::NEXT,
            &["Name", "DeliveryDestinationArn"],
        )?,
        policy::regional_query(
            "ListEventLogConfigurations",
            "EventLogConfigurationList",
            policy::key("Id")?,
            policy::NEXT,
            &["Id"],
        )?,
        policy::regional_query(
            "ListNotificationConfigurations",
            "NotificationConfigurationList",
            policy::key("EventType")?,
            policy::NEXT,
            &["EventType", "DestinationName"],
        )?,
        policy::regional_query(
            "ListOtaTaskConfigurations",
            "Items",
            policy::key("TaskConfigurationId")?,
            policy::NEXT,
            &["TaskConfigurationId"],
        )?,
        policy::regional_query(
            "ListOtaTasks",
            "Tasks",
            policy::arn("TaskArn")?,
            policy::NEXT,
            &["TaskArn", "TaskConfigurationId"],
        )?,
    ];
    policy::finish(
        "iot-managed-integrations",
        approved,
        DEFERRED,
        "Approved lists return configuration/association metadata and references, not credential values, device state, OTA bytes or commands. OTA configuration Name is a sensitive-annotated resource label, not a secret. Device discovery/state/schema and detail payloads remain unapproved.",
        &[(policy::DenyReason::Mutating, MUTATING)],
    )
}

const DEFERRED: &[&str] = ops![
    GetAccountAssociation GetCloudConnector GetConnectorDestination GetCredentialLocker GetCustomEndpoint GetDefaultEncryptionConfiguration
    GetDestination GetDeviceDiscovery GetEventLogConfiguration GetHubConfiguration GetManagedThing GetManagedThingCapabilities
    GetManagedThingCertificate GetManagedThingConnectivityData GetManagedThingMetaData GetManagedThingState GetNotificationConfiguration GetOtaTask
    GetOtaTaskConfiguration GetProvisioningProfile GetRuntimeLogConfiguration GetSchemaVersion ListDeviceDiscoveries ListDiscoveredDevices
    ListManagedThingAccountAssociations ListManagedThingSchemas ListOtaTaskExecutions ListSchemaVersions ListTagsForResource
];

const MUTATING: &[&str] = ops![
    CreateAccountAssociation CreateCloudConnector CreateConnectorDestination CreateCredentialLocker CreateDestination CreateEventLogConfiguration
    CreateManagedThing CreateNotificationConfiguration CreateOtaTask CreateOtaTaskConfiguration CreateProvisioningProfile DeleteAccountAssociation
    DeleteCloudConnector DeleteConnectorDestination DeleteCredentialLocker DeleteDestination DeleteEventLogConfiguration DeleteManagedThing
    DeleteNotificationConfiguration DeleteOtaTask DeleteOtaTaskConfiguration DeleteProvisioningProfile DeregisterAccountAssociation PutDefaultEncryptionConfiguration
    PutHubConfiguration PutRuntimeLogConfiguration RegisterAccountAssociation RegisterCustomEndpoint ResetRuntimeLogConfiguration SendConnectorEvent
    SendManagedThingCommand StartAccountAssociationRefresh StartDeviceDiscovery TagResource UntagResource UpdateAccountAssociation
    UpdateCloudConnector UpdateConnectorDestination UpdateDestination UpdateEventLogConfiguration UpdateManagedThing UpdateNotificationConfiguration
    UpdateOtaTask
];
