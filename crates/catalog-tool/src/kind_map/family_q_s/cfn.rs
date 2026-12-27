use crate::kind_map::MappingSource;

pub(super) const SOURCE: MappingSource<'static> = crate::kind_map::source::canonical_rows![
    ..super::super::EMPTY;
    "qbusiness" QBusiness => [Application(ListApplications), Retriever(ListRetrievers)],
    "qconnect" Wisdom => [
        Assistant(ListAssistants), KnowledgeBase(ListKnowledgeBases),
        AssistantAssociation(ListAssistantAssociations)
    ],
    "quicksight" QuickSight => [
        Analysis(ListAnalyses), Dashboard(ListDashboards), DataSet(ListDataSets),
        DataSource(ListDataSources), Folder(ListFolders), Theme(ListThemes),
        VPCConnection(ListVPCConnections), CustomPermissions(ListCustomPermissions)
    ],
    "ram" RAM => [ResourceShare(GetResourceShares)],
    "redshift" Redshift => [
        ClusterParameterGroup(DescribeClusterParameterGroups),
        ClusterSecurityGroup(DescribeClusterSecurityGroups),
        ClusterSubnetGroup(DescribeClusterSubnetGroups),
        EventSubscription(DescribeEventSubscriptions), EndpointAccess(DescribeEndpointAccess),
        Integration(DescribeIntegrations), ScheduledAction(DescribeScheduledActions),
        SnapshotCopyGrant(DescribeSnapshotCopyGrants),
        EndpointAuthorization(DescribeEndpointAuthorization), Cluster(DescribeClusterDbRevisions)
    ],
    "redshift-serverless" RedshiftServerless => [
        Namespace(ListNamespaces), Workgroup(ListWorkgroups), Snapshot(ListSnapshots)
    ],
    "rekognition" Rekognition => [
        Collection(ListCollections), Project(DescribeProjects),
        StreamProcessor(ListStreamProcessors)
    ],
    "resiliencehub" ResilienceHub => [App(ListApps), ResiliencyPolicy(ListResiliencyPolicies)],
    "resource-explorer-2" ResourceExplorer2 => [View(ListViews), Index(GetIndex)],
    "resource-groups" ResourceGroups => [Group(ListGroups)],
    "rolesanywhere" RolesAnywhere => [
        CRL(ListCrls), Profile(ListProfiles), TrustAnchor(ListTrustAnchors)
    ],
    "route53-recovery-control-config" Route53RecoveryControl => [
        Cluster(ListClusters), ControlPanel(ListControlPanels), RoutingControl(ListRoutingControls)
    ],
    "route53profiles" Route53Profiles => [
        Profile(ListProfiles), ProfileAssociation(ListProfileAssociations),
        ProfileResourceAssociation(ListProfileResourceAssociations)
    ],
    "route53resolver" Route53Resolver => [
        ResolverEndpoint(ListResolverEndpoints), ResolverRule(ListResolverRules),
        ResolverRuleAssociation(ListResolverRuleAssociations),
        ResolverQueryLoggingConfig(ListResolverQueryLogConfigs),
        ResolverQueryLoggingConfigAssociation(ListResolverQueryLogConfigAssociations),
        FirewallDomainList(ListFirewallDomainLists), FirewallRuleGroup(ListFirewallRuleGroups),
        FirewallRuleGroupAssociation(ListFirewallRuleGroupAssociations),
        ResolverDNSSECConfig(ListResolverDnssecConfigs)
    ],
    "rtbfabric" RTBFabric => [
        RequesterGateway(ListRequesterGateways), ResponderGateway(ListResponderGateways)
    ],
    "rum" RUM => [AppMonitor(ListAppMonitors)],
    "s3-control" S3 => [
        AccessPoint(ListAccessPoints, ListAccessPointsForDirectoryBuckets),
        StorageLens(ListStorageLensConfigurations),
        StorageLensGroup(ListStorageLensGroups, GetStorageLensGroup),
        AccessGrantsInstance(GetAccessGrantsInstance, ListAccessGrantsInstances),
        AccessGrant(GetAccessGrant, ListAccessGrants),
        AccessGrantsLocation(GetAccessGrantsLocation, ListAccessGrantsLocations),
        MultiRegionAccessPoint(ListMultiRegionAccessPoints)
    ],
    "s3-control" S3ObjectLambda => [AccessPoint(ListAccessPointsForObjectLambda)],
    "s3-control" S3Outposts => [Bucket(ListRegionalBuckets)],
    "s3outposts" S3Outposts => [Endpoint(ListEndpoints)],
    "s3tables" S3Tables => [TableBucket(ListTableBuckets), Table(ListTables)],
    "s3vectors" S3Vectors => [VectorBucket(ListVectorBuckets), Index(ListIndexes)],
    "sagemaker" SageMaker => [
        Endpoint(ListEndpoints), EndpointConfig(ListEndpointConfigs), Model(ListModels),
        NotebookInstance(ListNotebookInstances),
        NotebookInstanceLifecycleConfig(ListNotebookInstanceLifecycleConfigs), Domain(ListDomains),
        UserProfile(ListUserProfiles), Space(ListSpaces), FeatureGroup(ListFeatureGroups),
        ModelPackageGroup(ListModelPackageGroups), Pipeline(ListPipelines), Image(ListImages),
        DeviceFleet(ListDeviceFleets), MlflowTrackingServer(ListMlflowTrackingServers),
        InferenceComponent(ListInferenceComponents),
        ClusterSchedulerConfig(ListClusterSchedulerConfigs), ComputeQuota(ListComputeQuotas),
        DataQualityJobDefinition(ListDataQualityJobDefinitions), Device(ListDevices),
        InferenceExperiment(ListInferenceExperiments),
        ModelBiasJobDefinition(ListModelBiasJobDefinitions), ModelCard(ListModelCards),
        ModelExplainabilityJobDefinition(ListModelExplainabilityJobDefinitions),
        ModelPackage(ListModelPackages), ModelQualityJobDefinition(ListModelQualityJobDefinitions),
        MonitoringSchedule(ListMonitoringSchedules), PartnerApp(ListPartnerApps),
        Project(ListProjects), StudioLifecycleConfig(ListStudioLifecycleConfigs),
        Workforce(ListWorkforces), Workteam(ListWorkteams), CodeRepository(ListCodeRepositories)
    ],
    "scheduler" Scheduler => [ScheduleGroup(ListScheduleGroups), Schedule(ListSchedules)],
    "schemas" EventSchemas => [
        Discoverer(ListDiscoverers), Registry(ListRegistries), Schema(ListSchemas)
    ],
    "secrets-manager" SecretsManager => [Secret(ListSecrets)],
    "securityhub" SecurityHub => [
        ActionTarget(DescribeActionTargets), Standard(GetEnabledStandards),
        FindingAggregator(ListFindingAggregators), ConfigurationPolicy(ListConfigurationPolicies),
        AutomationRule(ListAutomationRules), ProductSubscription(ListEnabledProductsForImport),
        Hub(DescribeHub), Insight(GetInsights)
    ],
    "securitylake" SecurityLake => [Subscriber(ListSubscribers)],
    "service-catalog" ServiceCatalog => [
        Portfolio(ListPortfolios), TagOption(ListTagOptions), ServiceAction(ListServiceActions)
    ],
    "service-catalog-appregistry" ServiceCatalogAppRegistry => [
        Application(ListApplications), AttributeGroup(ListAttributeGroups)
    ],
    "servicediscovery" ServiceDiscovery => [Service(ListServices)],
    "ses" SES => [
        ConfigurationSet(ListConfigurationSets), EmailIdentity(ListIdentities),
        ReceiptRuleSet(ListReceiptRuleSets), Template(ListTemplates),
        ReceiptFilter(ListReceiptFilters)
    ],
    "sesv2" SES => [
        ContactList(ListContactLists), DedicatedIpPool(ListDedicatedIpPools),
        MultiRegionEndpoint(ListMultiRegionEndpoints), Tenant(ListTenants)
    ],
    "shield" Shield => [ProtectionGroup(ListProtectionGroups), Protection(ListProtections)],
    "signer" Signer => [SigningProfile(ListSigningProfiles)],
    "ssm" SSM => [
        MaintenanceWindow(DescribeMaintenanceWindows), Parameter(DescribeParameters),
        PatchBaseline(DescribePatchBaselines), Association(ListAssociations),
        ResourceDataSync(ListResourceDataSync)
    ],
    "ssm-contacts" SSMContacts => [Contact(ListContacts), Rotation(ListRotations)],
    "ssm-incidents" SSMIncidents => [
        ResponsePlan(ListResponsePlans), ReplicationSet(ListReplicationSets)
    ],
    "ssm-sap" SystemsManagerSAP => [Application(ListApplications)],
    "sso-admin" SSO => [
        Instance(ListInstances), PermissionSet(ListPermissionSets), Application(ListApplications)
    ],
    "support-app" SupportApp => [
        SlackChannelConfiguration(ListSlackChannelConfigurations),
        SlackWorkspaceConfiguration(ListSlackWorkspaceConfigurations)
    ],
    "synthetics" Synthetics => [Group(ListGroups)],
    "route53-recovery-readiness" Route53RecoveryReadiness => [
        Cell(ListCells, GetCell), ReadinessCheck(ListReadinessChecks, GetReadinessCheck),
        RecoveryGroup(ListRecoveryGroups, GetRecoveryGroup),
        ResourceSet(ListResourceSets, GetResourceSet)
    ],
    "sqs" SQS => [Queue(ListQueues, GetQueueAttributes)],
    "sns" SNS => [Subscription(ListSubscriptions, ListSubscriptionsByTopic, GetSubscriptionAttributes)],
];
