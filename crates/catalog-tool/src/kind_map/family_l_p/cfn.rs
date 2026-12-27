use crate::kind_map::MappingSource;

pub(super) const SOURCE: MappingSource<'static> = crate::kind_map::source::canonical_rows![
    ..super::super::EMPTY;
    "lakeformation" LakeFormation => [Resource(ListResources), Tag(ListLFTags)],
    "lambda-core" Lambda => [NetworkConnector(ListNetworkConnectors)],
    "lambda-microvms" Lambda => [MicrovmImage(ListMicrovmImages)],
    "lambda-web" Lambda => [WebFunction(ListWebFunctions)],
    "launch-wizard" LaunchWizard => [Deployment(ListDeployments)],
    "lex-models-v2" Lex => [Bot(ListBots)],
    "license-manager" LicenseManager => [
        LicenseConfiguration(ListLicenseConfigurations), License(ListLicenses),
        ReportGenerator(ListLicenseManagerReportGenerators),
        LicenseAssetGroup(ListLicenseAssetGroups)
    ],
    "lightsail" Lightsail => [
        Instance(GetInstances), Disk(GetDisks), DiskSnapshot(GetDiskSnapshots),
        InstanceSnapshot(GetInstanceSnapshots), LoadBalancer(GetLoadBalancers),
        DatabaseSnapshot(GetRelationalDatabaseSnapshots), StaticIp(GetStaticIps),
        Domain(GetDomains), Distribution(GetDistributions), Bucket(GetBuckets),
        Certificate(GetCertificates), Alarm(GetAlarms)
    ],
    "location" Location => [
        GeofenceCollection(ListGeofenceCollections), Map(ListMaps), PlaceIndex(ListPlaceIndexes),
        RouteCalculator(ListRouteCalculators), Tracker(ListTrackers)
    ],
    "lookoutequipment" LookoutEquipment => [InferenceScheduler(ListInferenceSchedulers)],
    "m2" M2 => [Application(ListApplications), Environment(ListEnvironments, GetEnvironment)],
    "macie2" Macie => [
        AllowList(ListAllowLists), CustomDataIdentifier(ListCustomDataIdentifiers),
        FindingsFilter(ListFindingsFilters)
    ],
    "mailmanager" SES => [
        MailManagerAddonInstance(ListAddonInstances),
        MailManagerAddonSubscription(ListAddonSubscriptions),
        MailManagerAddressList(ListAddressLists), MailManagerArchive(ListArchives),
        MailManagerIngressPoint(ListIngressPoints), MailManagerRelay(ListRelays),
        MailManagerRuleSet(ListRuleSets), MailManagerTrafficPolicy(ListTrafficPolicies)
    ],
    "managedblockchain" ManagedBlockchain => [Accessor(ListAccessors), Member(ListMembers)],
    "mediaconnect" MediaConnect => [
        Bridge(ListBridges), Flow(ListFlows), Gateway(ListGateways), RouterInput(ListRouterInputs),
        RouterNetworkInterface(ListRouterNetworkInterfaces), RouterOutput(ListRouterOutputs)
    ],
    "mediaconvert" MediaConvert => [Queue(ListQueues)],
    "medialive" MediaLive => [
        Channel(ListChannels), InputSecurityGroup(ListInputSecurityGroups), Input(ListInputs),
        Multiplex(ListMultiplexes), Network(ListNetworks), Cluster(ListClusters),
        SdiSource(ListSdiSources), SignalMap(ListSignalMaps),
        CloudWatchAlarmTemplate(ListCloudWatchAlarmTemplates),
        CloudWatchAlarmTemplateGroup(ListCloudWatchAlarmTemplateGroups),
        EventBridgeRuleTemplate(ListEventBridgeRuleTemplates),
        EventBridgeRuleTemplateGroup(ListEventBridgeRuleTemplateGroups)
    ],
    "mediapackage-vod" MediaPackage => [
        PackagingConfiguration(ListPackagingConfigurations), PackagingGroup(ListPackagingGroups)
    ],
    "mediapackage" MediaPackage => [OriginEndpoint(ListOriginEndpoints)],
    "mediapackagev2" MediaPackageV2 => [
        ChannelGroup(ListChannelGroups), Channel(ListChannels), OriginEndpoint(ListOriginEndpoints)
    ],
    "mediastore" MediaStore => [Container(ListContainers)],
    "mediatailor" MediaTailor => [Channel(ListChannels), SourceLocation(ListSourceLocations)],
    "medical-imaging" HealthImaging => [Datastore(ListDatastores)],
    "memorydb" MemoryDB => [
        Cluster(DescribeClusters), MultiRegionCluster(DescribeMultiRegionClusters),
        ParameterGroup(DescribeParameterGroups), SubnetGroup(DescribeSubnetGroups),
        ACL(DescribeACLs), User(DescribeUsers), Snapshot(DescribeSnapshots)
    ],
    "mgn" MGN => [
        ReplicationConfigurationTemplate(DescribeReplicationConfigurationTemplates),
        LaunchConfigurationTemplate(DescribeLaunchConfigurationTemplates),
        Application(ListApplications), Connector(ListConnectors), Wave(ListWaves)
    ],
    "migration-hub-refactor-spaces" RefactorSpaces => [
        Environment(ListEnvironments), Application(ListApplications), Service(ListServices)
    ],
    "mpa" MPA => [ApprovalTeam(ListApprovalTeams), IdentitySource(ListIdentitySources)],
    "mq" AmazonMQ => [Broker(ListBrokers, DescribeBroker), Configuration(ListConfigurations)],
    "mwaa" MWAA => [Environment(ListEnvironments)],
    "neptune-graph" NeptuneGraph => [Graph(ListGraphs), GraphSnapshot(ListGraphSnapshots)],
    "neptune" Neptune => [
        DBCluster(DescribeDBClusters), DBClusterParameterGroup(DescribeDBClusterParameterGroups),
        DBParameterGroup(DescribeDBParameterGroups), DBSubnetGroup(DescribeDBSubnetGroups),
        DBInstance(DescribeDBInstances), EventSubscription(DescribeEventSubscriptions),
        GlobalCluster(DescribeGlobalClusters)
    ],
    "network-firewall" NetworkFirewall => [
        Firewall(ListFirewalls), FirewallPolicy(ListFirewallPolicies), RuleGroup(ListRuleGroups),
        TLSInspectionConfiguration(ListTLSInspectionConfigurations),
        VpcEndpointAssociation(ListVpcEndpointAssociations),
        ContainerAssociation(ListContainerAssociations)
    ],
    "network-security-manager" NetworkSecurityManager => [
        Scope(ListScopes), Policy(ListPolicies, GetPolicy), Rule(ListRules),
        Deployment(ListDeployments, GetDeployment)
    ],
    "networkflowmonitor" NetworkFlowMonitor => [Monitor(ListMonitors), Scope(ListScopes)],
    "networkmanager" NetworkManager => [
        GlobalNetwork(DescribeGlobalNetworks), ConnectPeer(ListConnectPeers),
        CoreNetwork(ListCoreNetworks), Site(GetSites), Device(GetDevices), Link(GetLinks)
    ],
    "networkmonitor" NetworkMonitor => [Monitor(ListMonitors)],
    "notifications" Notifications => [
        NotificationConfiguration(ListNotificationConfigurations),
        NotificationHub(ListNotificationHubs)
    ],
    "notificationscontacts" NotificationsContacts => [EmailContact(ListEmailContacts)],
    "nova-act" NovaAct => [WorkflowDefinition(ListWorkflowDefinitions)],
    "oam" Oam => [Link(ListLinks), Sink(ListSinks)],
    "observabilityadmin" ObservabilityAdmin => [
        OrganizationCentralizationRule(ListCentralizationRulesForOrganization),
        TelemetryRule(ListTelemetryRules),
        OrganizationTelemetryRule(ListTelemetryRulesForOrganization),
        TelemetryPipelines(ListTelemetryPipelines), S3TableIntegration(ListS3TableIntegrations),
        DatasetIntegration(ListDatasetIntegrations)
    ],
    "odb" ODB => [
        CloudAutonomousVmCluster(ListCloudAutonomousVmClusters),
        CloudExadataInfrastructure(ListCloudExadataInfrastructures),
        CloudVmCluster(ListCloudVmClusters), OdbNetwork(ListOdbNetworks),
        OdbPeeringConnection(ListOdbPeeringConnections)
    ],
    "omics" Omics => [
        AnnotationStore(ListAnnotationStores), ReferenceStore(ListReferenceStores),
        SequenceStore(ListSequenceStores), VariantStore(ListVariantStores), Workflow(ListWorkflows),
        RunGroup(ListRunGroups), RunCache(ListRunCaches)
    ],
    "opensearch" OpenSearchService => [Domain(ListDomainNames), Application(ListApplications)],
    "opensearchserverless" OpenSearchServerless => [
        Collection(ListCollections), CollectionGroup(ListCollectionGroups),
        VpcEndpoint(ListVpcEndpoints)
    ],
    "osis" OSIS => [Pipeline(ListPipelines), PipelineEndpoint(ListPipelineEndpoints)],
    "outposts" Outposts => [Outpost(ListOutposts), Site(ListSites)],
    "payment-cryptography" PaymentCryptography => [Key(ListKeys), Alias(ListAliases)],
    "pca-connector-ad" PCAConnectorAD => [
        Connector(ListConnectors), DirectoryRegistration(ListDirectoryRegistrations)
    ],
    "pca-connector-scep" PCAConnectorSCEP => [
        Connector(ListConnectors), Challenge(ListChallengeMetadata)
    ],
    "pcs" PCS => [Cluster(ListClusters), ComputeNodeGroup(ListComputeNodeGroups), Queue(ListQueues)],
    "personalize" Personalize => [
        Campaign(ListCampaigns), DatasetGroup(ListDatasetGroups), Dataset(ListDatasets),
        EventTracker(ListEventTrackers), Filter(ListFilters), Recommender(ListRecommenders),
        Schema(ListSchemas), Solution(ListSolutions), MetricAttribution(ListMetricAttributions)
    ],
    "pinpoint-email" PinpointEmail => [
        ConfigurationSet(ListConfigurationSets), DedicatedIpPool(ListDedicatedIpPools),
        Identity(ListEmailIdentities)
    ],
    "pinpoint-sms-voice-v2" SMSVOICE => [
        ConfigurationSet(DescribeConfigurationSets), OptOutList(DescribeOptOutLists),
        PhoneNumber(DescribePhoneNumbers), Pool(DescribePools),
        ProtectConfiguration(DescribeProtectConfigurations), Registration(DescribeRegistrations),
        SenderId(DescribeSenderIds), VerifiedDestinationNumber(DescribeVerifiedDestinationNumbers),
        NotifyConfiguration(DescribeNotifyConfigurations), RcsAgent(DescribeRcsAgents)
    ],
    "pinpoint" Pinpoint => [App(GetApps)],
    "pipes" Pipes => [Pipe(ListPipes)],
    "proton" Proton => [
        EnvironmentTemplate(ListEnvironmentTemplates), ServiceTemplate(ListServiceTemplates)
    ],
];
