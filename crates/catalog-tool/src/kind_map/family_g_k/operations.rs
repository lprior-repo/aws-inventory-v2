use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "gamelift" => {
        "ListAliases" => "AWS::GameLift::Alias",
        "ListBuilds" => "AWS::GameLift::Build",
        "DescribeFleetAttributes" => "AWS::GameLift::Fleet",
        "ListGameServerGroups" => "AWS::GameLift::GameServerGroup",
        "DescribeAlias" => "AWS::GameLift::Alias",
        "DescribeBuild" => "AWS::GameLift::Build",
    },
    "gameliftstreams" => {
        "ListApplications" => "AWS::ApiOnly::GameLiftStreamsApplication",
        "ListStreamGroups" => "AWS::ApiOnly::GameLiftStreamsStreamGroup",
    },
    "glacier" => {
        "ListVaults" => "AWS::ApiOnly::GlacierVault",
    },
    "global-accelerator" => {
        "ListAccelerators" => "AWS::GlobalAccelerator::Accelerator",
        "ListCrossAccountAttachments" => "AWS::GlobalAccelerator::CrossAccountAttachment",
        "ListCustomRoutingAccelerators" => "AWS::ApiOnly::GlobalAcceleratorCustomRoutingAccelerator",
        "DescribeAccelerator" => "AWS::GlobalAccelerator::Accelerator",
        "ListListeners" => "AWS::GlobalAccelerator::Listener",
        "ListEndpointGroups" => "AWS::GlobalAccelerator::EndpointGroup",
        "ListCustomRoutingListeners" => "AWS::ApiOnly::GlobalAcceleratorCustomRoutingListener",
        "ListCustomRoutingEndpointGroups" => "AWS::ApiOnly::GlobalAcceleratorCustomRoutingEndpointGroup",
    },
    "glue" => {
        "ListCrawlers" => "AWS::Glue::Crawler",
        "ListJobs" => "AWS::Glue::Job",
        "ListRegistries" => "AWS::Glue::Registry",
        "ListSchemas" => "AWS::Glue::Schema",
        "ListWorkflows" => "AWS::Glue::Workflow",
    },
    "greengrass" => {
        "ListGroups" => "AWS::Greengrass::Group",
        "ListCoreDefinitions" => "AWS::Greengrass::CoreDefinition",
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
    "identitystore" => {
        "ListIdentityStores" => "AWS::ApiOnly::IdentityStore",
        "DescribeIdentityStore" => "AWS::ApiOnly::IdentityStore",
    },
    "imagebuilder" => {
        "ListImagePipelines" => "AWS::ImageBuilder::ImagePipeline",
        "ListContainerRecipes" => "AWS::ImageBuilder::ContainerRecipe",
        "ListImageRecipes" => "AWS::ImageBuilder::ImageRecipe",
        "ListDistributionConfigurations" => "AWS::ImageBuilder::DistributionConfiguration",
        "ListInfrastructureConfigurations" => "AWS::ImageBuilder::InfrastructureConfiguration",
        "ListLifecyclePolicies" => "AWS::ImageBuilder::LifecyclePolicy",
        "ListImagePackages" => "AWS::ApiOnly::ImageBuilderImagePackage",
    },
    "inspector" => {
        "ListAssessmentTargets" => "AWS::Inspector::AssessmentTarget",
        "ListAssessmentTemplates" => "AWS::Inspector::AssessmentTemplate",
    },
    "inspector2" => {
        "ListFilters" => "AWS::InspectorV2::Filter",
        "ListCisScanConfigurations" => "AWS::InspectorV2::CisScanConfiguration",
        "ListCodeSecurityScanConfigurations" => "AWS::InspectorV2::CodeSecurityScanConfiguration",
        "ListCodeSecurityIntegrations" => "AWS::InspectorV2::CodeSecurityIntegration",
    },
    "interconnect" => {
        "ListConnections" => "AWS::Interconnect::Connection",
    },
    "internetmonitor" => {
        "ListMonitors" => "AWS::InternetMonitor::Monitor",
        "GetMonitor" => "AWS::InternetMonitor::Monitor",
    },
    "invoicing" => {
        "ListInvoiceUnits" => "AWS::Invoicing::InvoiceUnit",
    },
    "iot" => {
        "ListThingGroups" => "AWS::IoT::ThingGroup",
        "ListThingTypes" => "AWS::IoT::ThingType",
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
        "ListDecoderManifests" => "AWS::IoTFleetWise::DecoderManifest",
        "ListVehicles" => "AWS::IoTFleetWise::Vehicle",
        "ListCampaigns" => "AWS::IoTFleetWise::Campaign",
        "ListStateTemplates" => "AWS::IoTFleetWise::StateTemplate",
    },
    "iotsecuretunneling" => {
        "ListTunnels" => "AWS::IoTSecureTunneling::Tunnel",
    },
    "iotsitewise" => {
        "ListAssetModels" => "AWS::IoTSiteWise::AssetModel",
        "ListAssets" => "AWS::IoTSiteWise::Asset",
        "ListGateways" => "AWS::IoTSiteWise::Gateway",
        "ListPortals" => "AWS::IoTSiteWise::Portal",
        "ListComputationModels" => "AWS::IoTSiteWise::ComputationModel",
    },
    "iotthingsgraph" => {
        "SearchFlowTemplates" => "AWS::IoTThingsGraph::FlowTemplate",
        "SearchSystemTemplates" => "AWS::ApiOnly::IoTThingsGraphSystemTemplate",
        "SearchSystemInstances" => "AWS::ApiOnly::IoTThingsGraphSystemInstance",
    },
    "iottwinmaker" => {
        "ListWorkspaces" => "AWS::IoTTwinMaker::Workspace",
        "GetWorkspace" => "AWS::IoTTwinMaker::Workspace",
    },
    "ivs" => {
        "ListChannels" => "AWS::IVS::Channel",
        "ListRecordingConfigurations" => "AWS::IVS::RecordingConfiguration",
        "ListPlaybackKeyPairs" => "AWS::IVS::PlaybackKeyPair",
        "ListPlaybackRestrictionPolicies" => "AWS::IVS::PlaybackRestrictionPolicy",
    },
    "ivs-realtime" => {
        "ListStages" => "AWS::IVS::Stage",
    },
    "iotsitewise" => {
        "ListAssetModelCompositeModels" => "AWS::ApiOnly::IoTSiteWiseAssetModelCompositeModel",
        "ListAssetModelProperties" => "AWS::ApiOnly::IoTSiteWiseAssetModelProperty",
        "ListAssetProperties" => "AWS::ApiOnly::IoTSiteWiseAssetProperty",
    },
    "ivs-realtime" => {
        "ListEncoderConfigurations" => "AWS::IVS::EncoderConfiguration",
        "ListStorageConfigurations" => "AWS::IVS::StorageConfiguration",
    },
    "ivschat" => {
        "ListRooms" => "AWS::IVSChat::Room",
        "ListLoggingConfigurations" => "AWS::IVSChat::LoggingConfiguration",
    },
    "kafka" => {
        "ListClustersV2" => "AWS::MSK::Cluster",
        "ListConfigurations" => "AWS::MSK::Configuration",
        "ListReplicators" => "AWS::MSK::Replicator",
        "ListVpcConnections" => "AWS::MSK::VpcConnection",
        "ListClientVpcConnections" => "AWS::MSK::VpcConnection",
        "ListClusterOperationsV2" => "AWS::ApiOnly::MSKClusterOperation",
    },
    "kendra" => {
        "ListIndices" => "AWS::Kendra::Index",
    },
    "kendra-ranking" => {
        "ListRescoreExecutionPlans" => "AWS::KendraRanking::ExecutionPlan",
    },
    "keyspaces" => {
        "ListKeyspaces" => "AWS::Cassandra::Keyspace",
        "ListTables" => "AWS::Cassandra::Table",
        "GetTable" => "AWS::Cassandra::Table",
    },
    "keyspacesstreams" => {
        "ListStreams" => "AWS::ApiOnly::KeyspacesStream",
    },
    "kinesis" => {
        "ListStreams" => "AWS::Kinesis::Stream",
        "ListChannels" => "AWS::Kinesis::Channel",
    },
    "greengrassv2" => {
        "ListClientDevicesAssociatedWithCoreDevice" => "AWS::ApiOnly::GreengrassCoreClientDeviceAssociation",
    },
    "guardduty" => {
        "ListCustomDetectionRules" => "AWS::ApiOnly::GuardDutyCustomDetectionRule",
        "ListCustomDetectionRuleAssociations" => "AWS::ApiOnly::GuardDutyCustomDetectionRuleAssociation",
    },
    "iam" => {
        "ListRoles" => "AWS::IAM::Role",
        "GetRole" => "AWS::IAM::Role",
        "GetGroup" => "AWS::IAM::Group",
    },
    "iot" => {
        "ListSecurityProfiles" => "AWS::IoT::SecurityProfile",
    },
    "iottwinmaker" => {
        "ListEntities" => "AWS::IoTTwinMaker::Entity",
    },
    "kinesis" => {
        "ListStreamConsumers" => "AWS::Kinesis::StreamConsumer",
        "DescribeStreamSummary" => "AWS::Kinesis::Stream",
    },
    "kinesis-analytics-v2" => {
        "ListApplications" => "AWS::KinesisAnalyticsV2::Application",
        "ListSnapshots" => "AWS::KinesisAnalyticsV2::Snapshot",
    },
];
