use crate::kind_map::MappingSource;

pub(super) const SOURCE: MappingSource<'static> = crate::kind_map::source::canonical_rows![
    ..super::super::EMPTY;
    "gamelift" GameLift => [
        Alias(ListAliases, DescribeAlias), Build(ListBuilds, DescribeBuild),
        Fleet(DescribeFleetAttributes), GameServerGroup(ListGameServerGroups)
    ],
    "global-accelerator" GlobalAccelerator => [
        Accelerator(ListAccelerators, DescribeAccelerator),
        CrossAccountAttachment(ListCrossAccountAttachments), Listener(ListListeners),
        EndpointGroup(ListEndpointGroups)
    ],
    "glue" Glue => [
        Crawler(ListCrawlers), Job(ListJobs), Registry(ListRegistries), Schema(ListSchemas),
        Workflow(ListWorkflows)
    ],
    "greengrass" Greengrass => [
        Group(ListGroups), CoreDefinition(ListCoreDefinitions),
        DeviceDefinition(ListDeviceDefinitions), FunctionDefinition(ListFunctionDefinitions),
        ResourceDefinition(ListResourceDefinitions),
        SubscriptionDefinition(ListSubscriptionDefinitions),
        LoggerDefinition(ListLoggerDefinitions), ConnectorDefinition(ListConnectorDefinitions)
    ],
    "greengrassv2" GreengrassV2 => [
        ComponentVersion(ListComponentVersions, DescribeComponent), Deployment(ListDeployments)
    ],
    "groundstation" GroundStation => [
        Config(ListConfigs), DataflowEndpointGroup(ListDataflowEndpointGroups),
        MissionProfile(ListMissionProfiles, GetMissionProfile)
    ],
    "guardduty" GuardDuty => [
        Detector(ListDetectors), MalwareProtectionPlan(ListMalwareProtectionPlans)
    ],
    "healthlake" HealthLake => [FHIRDatastore(ListFHIRDatastores, DescribeFHIRDatastore)],
    "imagebuilder" ImageBuilder => [
        ImagePipeline(ListImagePipelines), ContainerRecipe(ListContainerRecipes),
        ImageRecipe(ListImageRecipes), DistributionConfiguration(ListDistributionConfigurations),
        InfrastructureConfiguration(ListInfrastructureConfigurations),
        LifecyclePolicy(ListLifecyclePolicies)
    ],
    "inspector" Inspector => [
        AssessmentTarget(ListAssessmentTargets), AssessmentTemplate(ListAssessmentTemplates)
    ],
    "inspector2" InspectorV2 => [
        Filter(ListFilters), CisScanConfiguration(ListCisScanConfigurations),
        CodeSecurityScanConfiguration(ListCodeSecurityScanConfigurations),
        CodeSecurityIntegration(ListCodeSecurityIntegrations)
    ],
    "interconnect" Interconnect => [Connection(ListConnections)],
    "internetmonitor" InternetMonitor => [Monitor(ListMonitors, GetMonitor)],
    "invoicing" Invoicing => [InvoiceUnit(ListInvoiceUnits)],
    "iot" IoT => [
        ThingGroup(ListThingGroups), ThingType(ListThingTypes), Policy(ListPolicies),
        BillingGroup(ListBillingGroups), RoleAlias(ListRoleAliases),
        DomainConfiguration(ListDomainConfigurations),
        CustomMetric(ListCustomMetrics, DescribeCustomMetric), Dimension(ListDimensions),
        SecurityProfile(ListSecurityProfiles)
    ],
    "iot-wireless" IoTWireless => [
        WirelessDevice(ListWirelessDevices), WirelessGateway(ListWirelessGateways),
        DeviceProfile(ListDeviceProfiles), ServiceProfile(ListServiceProfiles),
        Destination(ListDestinations), MulticastGroup(ListMulticastGroups),
        FuotaTask(ListFuotaTasks)
    ],
    "iotdeviceadvisor" IoTCoreDeviceAdvisor => [SuiteDefinition(ListSuiteDefinitions)],
    "iotfleetwise" IoTFleetWise => [
        Fleet(ListFleets), SignalCatalog(ListSignalCatalogs), ModelManifest(ListModelManifests),
        DecoderManifest(ListDecoderManifests), Vehicle(ListVehicles), Campaign(ListCampaigns),
        StateTemplate(ListStateTemplates)
    ],
    "iotsecuretunneling" IoTSecureTunneling => [Tunnel(ListTunnels)],
    "iotsitewise" IoTSiteWise => [
        AssetModel(ListAssetModels), Asset(ListAssets), Gateway(ListGateways), Portal(ListPortals),
        ComputationModel(ListComputationModels)
    ],
    "iotthingsgraph" IoTThingsGraph => [FlowTemplate(SearchFlowTemplates)],
    "iottwinmaker" IoTTwinMaker => [Workspace(ListWorkspaces, GetWorkspace), Entity(ListEntities)],
    "ivs" IVS => [
        Channel(ListChannels), RecordingConfiguration(ListRecordingConfigurations),
        PlaybackKeyPair(ListPlaybackKeyPairs),
        PlaybackRestrictionPolicy(ListPlaybackRestrictionPolicies)
    ],
    "ivs-realtime" IVS => [
        Stage(ListStages), EncoderConfiguration(ListEncoderConfigurations),
        StorageConfiguration(ListStorageConfigurations)
    ],
    "ivschat" IVSChat => [Room(ListRooms), LoggingConfiguration(ListLoggingConfigurations)],
    "kafka" MSK => [
        Cluster(ListClustersV2), Configuration(ListConfigurations), Replicator(ListReplicators),
        VpcConnection(ListVpcConnections, ListClientVpcConnections)
    ],
    "kendra" Kendra => [Index(ListIndices)],
    "kendra-ranking" KendraRanking => [ExecutionPlan(ListRescoreExecutionPlans)],
    "keyspaces" Cassandra => [Keyspace(ListKeyspaces), Table(ListTables, GetTable)],
    "kinesis" Kinesis => [
        Stream(ListStreams, DescribeStreamSummary), Channel(ListChannels),
        StreamConsumer(ListStreamConsumers)
    ],
    "kinesis-analytics-v2" KinesisAnalyticsV2 => [
        Application(ListApplications), Snapshot(ListSnapshots)
    ],
    KinesisFirehose => [DeliveryStream],
    MSK => [ServerlessCluster],
];
