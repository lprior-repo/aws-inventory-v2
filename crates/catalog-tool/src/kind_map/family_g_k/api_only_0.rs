use crate::kind_map::ApiOnlyMapping;

pub(super) const ENTRIES: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GlobalAcceleratorByoipCidr",
        reason: "Bring-your-own-IP CIDR is a customer address range registration with no pinned CFN Accelerator, Listener or EndpointGroup equivalent; the listed Cidr is its identifier.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GreengrassBulkDeployment",
        reason: "Greengrass v1 bulk deployment is a deployment record distinct from its Group; the pinned CFN registry has no bulk-deployment resource type, and BulkDeploymentArn identifies it.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GameLiftStreamsApplication",
        reason: "Pinned CFN registry has no GameLift Streams application type; API summary identifies the application ARN.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GameLiftStreamsStreamGroup",
        reason: "Pinned CFN registry has no GameLift Streams stream group type; API summary identifies the stream group ARN.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GlacierVault",
        reason: "Pinned CFN registry has no Glacier vault resource type; vault metadata has its own ARN.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GlobalAcceleratorCustomRoutingAccelerator",
        reason: "Custom routing accelerator is not the standard-routing CFN Accelerator; pinned registry has no corresponding custom-routing type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GlobalAcceleratorCustomRoutingListener",
        reason: "Custom routing listener is a child of a custom routing accelerator and is distinct from the standard-routing CFN Listener; no corresponding pinned CFN custom-routing type exists.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GlobalAcceleratorCustomRoutingEndpointGroup",
        reason: "Custom routing endpoint group is a child of a custom routing listener and is distinct from the standard-routing CFN EndpointGroup; no corresponding pinned CFN custom-routing type exists.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GreengrassComponent",
        reason: "Component ARN is unversioned; CFN ComponentVersion represents a versioned ARN, collected separately via ListComponentVersions.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GreengrassCoreDevice",
        reason: "Greengrass core-device registration is not an IoT Thing or CFN Deployment; pinned registry has no core-device type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GreengrassCoreClientDeviceAssociation",
        reason: "Greengrass core/client-device association is a managed account relationship identified by the core device and client thing name; the pinned CloudFormation registry has no association resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GroundStationSatellite",
        reason: "Registered satellite is not a CFN GroundStation Config; pinned registry has no satellite resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GuardDutyCustomDetectionRule",
        reason: "GuardDuty custom detection rule is account-owned configuration with its own ARN; the pinned CloudFormation registry has no custom detection rule resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::HealthLakeDataTransformationJob",
        reason: "HealthLake data transformation job is an account-owned execution resource identified by JobId; the pinned CloudFormation registry has no transformation job type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::GuardDutyCustomDetectionRuleAssociation",
        reason: "GuardDuty custom detection rule association is account-owned configuration identified by AssociationId; the pinned CloudFormation registry has no association resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IdentityStore",
        reason: "Identity store container has no pinned CFN type; CFN IdentityStore User/Group types represent children, not the store.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IdentityStoreGroupMembership",
        reason: "IdentityStore group membership is a first-class relationship resource identified by MembershipArn; the pinned CloudFormation registry has no GroupMembership type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::ImageBuilderImagePackage",
        reason: "Image Builder package metadata is account-owned image-build inventory identified by image build ARN, package name, and package version; the pinned CloudFormation registry has no package resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTManagedIntegrationsCloudConnector",
        reason: "Managed integrations cloud connector is distinct from Greengrass ConnectorDefinition; no corresponding pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTManagedIntegrationsConnectorDestination",
        reason: "Managed integrations connector destination is distinct from IoTWireless Destination; no corresponding pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTManagedIntegrationsCredentialLocker",
        reason: "Lists locker identifiers and metadata, not credential contents; no corresponding type in pinned CFN registry.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTManagedIntegrationsManagedThing",
        reason: "Managed integrations device is distinct from an IoT Thing; no corresponding type in pinned CFN registry.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTManagedIntegrationsProvisioningProfile",
        reason: "Managed integrations provisioning profile is distinct from IoT ProvisioningTemplate; no corresponding pinned CFN type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTThingsGraphSystemInstance",
        reason: "Deployed system instance is distinct from a FlowTemplate; pinned CFN registry has no system-instance resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTThingsGraphSystemTemplate",
        reason: "System template is distinct from a FlowTemplate; pinned CFN registry has no system-template resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::KeyspacesStream",
        reason: "CDC stream is a table data-capture attachment, not a standalone pinned CFN Cassandra Table or Kinesis Stream type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTSiteWiseAssetModelCompositeModel",
        reason: "Asset model composite models are account-owned child configuration records identified within their asset model; the pinned CFN registry has no standalone composite-model resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTSiteWiseAssetModelProperty",
        reason: "Asset model properties are account-owned child configuration records identified within their asset model; the pinned CFN registry has no standalone property resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTSiteWiseAssetProperty",
        reason: "Asset properties are account-owned child configuration records identified within their asset; the pinned CFN registry has no standalone property resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::MSKClusterOperation",
        reason: "MSK cluster operations are account-owned cluster-scoped action records with unique operation ARNs; the pinned CFN registry has no standalone cluster-operation resource.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::IoTPolicyAttachment",
        reason: "An IoT policy attachment is a policy-to-thing-group association with a composite identity; the pinned CFN registry has no standalone attachment resource.",
    },
];
