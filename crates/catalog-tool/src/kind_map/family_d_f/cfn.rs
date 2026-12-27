use crate::kind_map::MappingSource;

pub(super) const SOURCE: MappingSource<'static> = crate::kind_map::source::canonical_rows![
    ..super::super::EMPTY;
    "data-pipeline" DataPipeline => [Pipeline(ListPipelines)],
    "database-migration-service" DMS => [
        EventSubscription(DescribeEventSubscriptions), Endpoint(DescribeEndpoints),
        InstanceProfile(DescribeInstanceProfiles), MigrationProject(DescribeMigrationProjects),
        ReplicationInstance(DescribeReplicationInstances),
        ReplicationSubnetGroup(DescribeReplicationSubnetGroups)
    ],
    "databrew" DataBrew => [
        Job(ListJobs), Project(ListProjects), Ruleset(ListRulesets), Schedule(ListSchedules)
    ],
    "datasync" DataSync => [Agent(ListAgents), Task(ListTasks)],
    "datazone" DataZone => [
        Domain(ListDomains), Project(ListProjects), Environment(ListEnvironments),
        EnvironmentProfile(ListEnvironmentProfiles), DataSource(ListDataSources)
    ],
    "dax" DAX => [
        Cluster(DescribeClusters), ParameterGroup(DescribeParameterGroups),
        SubnetGroup(DescribeSubnetGroups)
    ],
    "deadline" Deadline => [
        Farm(ListFarms), LicenseEndpoint(ListLicenseEndpoints), Monitor(ListMonitors),
        Fleet(ListFleets), Queue(ListQueues)
    ],
    "detective" Detective => [Graph(ListGraphs)],
    "devops-guru" DevOpsGuru => [NotificationChannel(ListNotificationChannels)],
    "direct-connect" DirectConnect => [
        Connection(DescribeConnections), DirectConnectGateway(DescribeDirectConnectGateways),
        Lag(DescribeLags)
    ],
    "dlm" DLM => [LifecyclePolicy(GetLifecyclePolicies)],
    "docdb-elastic" DocDBElastic => [Cluster(ListClusters)],
    "docdb" DocDB => [
        DBClusterParameterGroup(DescribeDBClusterParameterGroups), DBCluster(DescribeDBClusters),
        DBSubnetGroup(DescribeDBSubnetGroups), EventSubscription(DescribeEventSubscriptions),
        GlobalCluster(DescribeGlobalClusters)
    ],
    "drs" DRS => [
        LaunchConfigurationTemplate(DescribeLaunchConfigurationTemplates),
        ReplicationConfigurationTemplate(DescribeReplicationConfigurationTemplates)
    ],
    "dsql" DSQL => [Cluster(ListClusters)],
    "ecr-public" ECR => [PublicRepository(DescribeRepositories)],
    "ecr" ECR => [
        Repository(DescribeRepositories), PullThroughCacheRule(DescribePullThroughCacheRules),
        RepositoryCreationTemplate(DescribeRepositoryCreationTemplates)
    ],
    "efs" EFS => [
        FileSystem(DescribeFileSystems), AccessPoint(DescribeAccessPoints),
        MountTarget(DescribeMountTargets)
    ],
    "elastic-beanstalk" ElasticBeanstalk => [
        Application(DescribeApplications), ApplicationVersion(DescribeApplicationVersions),
        Environment(DescribeEnvironments)
    ],
    "elastic-load-balancing" ElasticLoadBalancing => [LoadBalancer(DescribeLoadBalancers)],
    "elasticache" ElastiCache => [
        CacheCluster(DescribeCacheClusters), ParameterGroup(DescribeCacheParameterGroups),
        SecurityGroup(DescribeCacheSecurityGroups), SubnetGroup(DescribeCacheSubnetGroups),
        GlobalReplicationGroup(DescribeGlobalReplicationGroups),
        ReplicationGroup(DescribeReplicationGroups), ServerlessCache(DescribeServerlessCaches),
        UserGroup(DescribeUserGroups), User(DescribeUsers)
    ],
    "elasticsearch-service" Elasticsearch => [Domain(ListDomainNames)],
    "eks" EKS => [
        AccessEntry(DescribeAccessEntry), Addon(DescribeAddon),
        FargateProfile(DescribeFargateProfile),
        IdentityProviderConfig(DescribeIdentityProviderConfig), Nodegroup(DescribeNodegroup)
    ],
    "emr-containers" EMRContainers => [VirtualCluster(ListVirtualClusters)],
    "emr-serverless" EMRServerless => [Application(ListApplications)],
    "emr" EMR => [
        Cluster(ListClusters), SecurityConfiguration(ListSecurityConfigurations),
        InstanceFleetConfig(ListInstanceFleets), InstanceGroupConfig(ListInstanceGroups),
        Step(ListSteps), Studio(ListStudios)
    ],
    "entityresolution" EntityResolution => [
        IdMappingWorkflow(ListIdMappingWorkflows), IdNamespace(ListIdNamespaces),
        MatchingWorkflow(ListMatchingWorkflows), SchemaMapping(ListSchemaMappings)
    ],
    "eventbridge" Events => [Endpoint(ListEndpoints)],
    "evs" EVS => [Environment(ListEnvironments)],
    "fis" FIS => [ExperimentTemplate(ListExperimentTemplates)],
    "fms" FMS => [Policy(ListPolicies), ResourceSet(ListResourceSets)],
    "forecast" Forecast => [DatasetGroup(ListDatasetGroups), Dataset(ListDatasets)],
    "frauddetector" FraudDetector => [
        Detector(GetDetectors), EntityType(GetEntityTypes), EventType(GetEventTypes),
        Label(GetLabels), Outcome(GetOutcomes), List(GetListsMetadata)
    ],
    "fsx" FSx => [
        DataRepositoryAssociation(DescribeDataRepositoryAssociations),
        FileCache(DescribeFileCaches), FileSystem(DescribeFileSystems),
        S3AccessPointAttachment(DescribeS3AccessPointAttachments), Snapshot(DescribeSnapshots),
        StorageVirtualMachine(DescribeStorageVirtualMachines), Volume(DescribeVolumes)
    ],
    "ec2" EC2 => [
        TransitGatewayRouteTablePropagation(GetTransitGatewayAttachmentPropagations),
        TransitGatewayRouteTableAssociation(GetTransitGatewayRouteTableAssociations)
    ],
    DMS => [ReplicationConfig, ReplicationTask],
];
