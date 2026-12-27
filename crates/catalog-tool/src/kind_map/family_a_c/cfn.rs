use crate::kind_map::MappingSource;

pub(super) const SOURCE: MappingSource<'static> = crate::kind_map::source::canonical_rows![
    ..super::super::EMPTY;
    "accessanalyzer" AccessAnalyzer => [
        Analyzer(GetAnalyzer, ListAnalyzers), ArchiveRule(ListArchiveRules, GetArchiveRule)
    ],
    "acm-pca" ACMPCA => [CertificateAuthority(DescribeCertificateAuthority, ListCertificateAuthorities)],
    "acm" CertificateManager => [Certificate(DescribeCertificate, ListCertificates)],
    "aiops" AIOps => [InvestigationGroup(GetInvestigationGroup, ListInvestigationGroups)],
    "amp" APS => [Scraper(DescribeScraper, ListScrapers), Workspace(DescribeWorkspace, ListWorkspaces)],
    "api-gateway" ApiGateway => [
        Account(GetAccount), ApiKey(GetApiKeys), ClientCertificate(GetClientCertificates),
        DomainName(GetDomainName, GetDomainNames),
        DomainNameAccessAssociation(GetDomainNameAccessAssociations),
        RestApi(GetRestApi, GetRestApis), UsagePlan(GetUsagePlan, GetUsagePlans),
        VpcLink(GetVpcLink, GetVpcLinks)
    ],
    "apigatewayv2" ApiGatewayV2 => [
        Api(GetApi, GetApis), DomainName(GetDomainName, GetDomainNames),
        VpcLink(GetVpcLink, GetVpcLinks)
    ],
    "app-mesh" AppMesh => [
        Mesh(DescribeMesh, ListMeshes), VirtualGateway(ListVirtualGateways),
        VirtualNode(ListVirtualNodes), VirtualRouter(ListVirtualRouters),
        VirtualService(ListVirtualServices)
    ],
    "appconfig" AppConfig => [
        Application(GetApplication, ListApplications),
        DeploymentStrategy(GetDeploymentStrategy, ListDeploymentStrategies),
        Extension(GetExtension, ListExtensions),
        ExtensionAssociation(GetExtensionAssociation, ListExtensionAssociations),
        ConfigurationProfile(ListConfigurationProfiles), Environment(ListEnvironments)
    ],
    "appfabric" AppFabric => [
        AppBundle(GetAppBundle, ListAppBundles), AppAuthorization(ListAppAuthorizations),
        Ingestion(ListIngestions)
    ],
    "appflow" AppFlow => [
        ConnectorProfile(DescribeConnectorProfiles), Flow(DescribeFlow, ListFlows),
        Connector(ListConnectors)
    ],
    "appintegrations" AppIntegrations => [
        Application(GetApplication, ListApplications),
        EventIntegration(GetEventIntegration, ListEventIntegrations),
        DataIntegration(ListDataIntegrations)
    ],
    "application-insights" ApplicationInsights => [Application(DescribeApplication, ListApplications)],
    "application-signals" ApplicationSignals => [
        ServiceLevelObjective(GetServiceLevelObjective, ListServiceLevelObjectives)
    ],
    "apprunner" AppRunner => [
        AutoScalingConfiguration(DescribeAutoScalingConfiguration, ListAutoScalingConfigurations),
        ObservabilityConfiguration(DescribeObservabilityConfiguration, ListObservabilityConfigurations),
        VpcConnector(DescribeVpcConnector, ListVpcConnectors),
        VpcIngressConnection(DescribeVpcIngressConnection, ListVpcIngressConnections),
        Service(ListServices)
    ],
    "appstream" AppStream => [
        AppBlockBuilder(DescribeAppBlockBuilders), AppBlock(DescribeAppBlocks),
        Application(DescribeApplications), Entitlement(DescribeEntitlements), Fleet(DescribeFleets),
        ImageBuilder(DescribeImageBuilders), Stack(DescribeStacks)
    ],
    "appsync" AppSync => [
        Api(GetApi, ListApis), DomainName(GetDomainName, ListDomainNames),
        GraphQLApi(GetGraphqlApi, ListGraphqlApis), ChannelNamespace(ListChannelNamespaces)
    ],
    "arc-region-switch" ARCRegionSwitch => [Plan(ListPlans, ListPlansInRegion)],
    "athena" Athena => [
        CapacityReservation(ListCapacityReservations), DataCatalog(ListDataCatalogs),
        WorkGroup(ListWorkGroups)
    ],
    "auditmanager" AuditManager => [Assessment(ListAssessments)],
    "auto-scaling-plans" AutoScalingPlans => [ScalingPlan(DescribeScalingPlans)],
    "auto-scaling" AutoScaling => [
        AutoScalingGroup(DescribeAutoScalingGroups), ScalingPolicy(DescribePolicies),
        ScheduledAction(DescribeScheduledActions)
    ],
    "b2bi" B2BI => [
        Partnership(GetPartnership, ListPartnerships), Profile(GetProfile, ListProfiles),
        Capability(ListCapabilities)
    ],
    "backup-gateway" BackupGateway => [Hypervisor(GetHypervisor, ListHypervisors)],
    "backup" Backup => [
        BackupVault(DescribeBackupVault, ListBackupVaults),
        Framework(DescribeFramework, ListFrameworks),
        ReportPlan(DescribeReportPlan, ListReportPlans), BackupPlan(ListBackupPlans),
        RestoreTestingPlan(ListRestoreTestingPlans), TieringConfiguration(ListTieringConfigurations)
    ],
    "batch" Batch => [
        ComputeEnvironment(DescribeComputeEnvironments), JobQueue(DescribeJobQueues),
        ServiceEnvironment(DescribeServiceEnvironments),
        ConsumableResource(ListConsumableResources), SchedulingPolicy(ListSchedulingPolicies)
    ],
    "bcm-data-exports" BCMDataExports => [Export(ListExports)],
    "braket" Braket => [SpendingLimit(SearchSpendingLimits)],
    "bedrock" Bedrock => [
        IntelligentPromptRouter(ListPromptRouters),
        AutomatedReasoningPolicy(ListAutomatedReasoningPolicies), Guardrail(ListGuardrails),
        ApplicationInferenceProfile(ListInferenceProfiles)
    ],
    "bedrock-agent" Bedrock => [
        KnowledgeBase(GetKnowledgeBase, ListKnowledgeBases), Agent(ListAgents), Flow(ListFlows),
        Prompt(ListPrompts)
    ],
    "bedrock-agentcore-control" BedrockAgentCore => [
        BrowserCustom(GetBrowser, ListBrowsers),
        CodeInterpreterCustom(GetCodeInterpreter, ListCodeInterpreters), Runtime(ListAgentRuntimes),
        BrowserProfile(ListBrowserProfiles), CapacityProvider(ListCapacityProviders),
        ConfigurationBundle(ListConfigurationBundles), ConsentPortal(ListConsentPortals),
        Dataset(ListDatasets), Evaluator(ListEvaluators), Gateway(ListGateways),
        ApiKeyCredentialProvider(ListApiKeyCredentialProviders), Harness(ListHarnesses),
        Memory(ListMemories), OAuth2CredentialProvider(ListOauth2CredentialProviders),
        OnlineEvaluationConfig(ListOnlineEvaluationConfigs),
        PaymentCredentialProvider(ListPaymentCredentialProviders),
        PaymentManager(ListPaymentManagers), PolicyEngine(ListPolicyEngineSummaries),
        WorkloadIdentity(ListWorkloadIdentities)
    ],
    "bedrock-data-automation" Bedrock => [
        Blueprint(ListBlueprints), DataAutomationLibrary(ListDataAutomationLibraries),
        DataAutomationProject(ListDataAutomationProjects)
    ],
    "billing" Billing => [BillingView(ListBillingViews)],
    "billingconductor" BillingConductor => [
        BillingGroup(ListBillingGroups), CustomLineItem(ListCustomLineItems),
        PricingPlan(ListPricingPlans), PricingRule(ListPricingRules)
    ],
    "budgets" Budgets => [Budget(DescribeBudgets)],
    "chatbot" Chatbot => [
        SlackChannelConfiguration(DescribeSlackChannelConfigurations),
        CustomAction(ListCustomActions),
        MicrosoftTeamsChannelConfiguration(ListMicrosoftTeamsChannelConfigurations)
    ],
    "chime-sdk-voice" Chime => [
        SipMediaApplication(GetSipMediaApplication, ListSipMediaApplications),
        VoiceConnector(GetVoiceConnector, ListVoiceConnectors)
    ],
    "cleanrooms" CleanRooms => [
        Collaboration(GetCollaboration, ListCollaborations),
        ConfiguredTable(GetConfiguredTable, ListConfiguredTables),
        Membership(GetMembership, ListMemberships)
    ],
    "cloudformation" CloudFormation => [Stack(ListStacks), StackSet(ListStackSets)],
    "cloudtrail" CloudTrail => [
        Trail(DescribeTrails, GetTrail, ListTrails), Channel(GetChannel, ListChannels),
        EventDataStore(GetEventDataStore, ListEventDataStores), Dashboard(ListDashboards)
    ],
    "cloudwatch-events" Events => [
        ApiDestination(DescribeApiDestination, ListApiDestinations),
        Archive(DescribeArchive, ListArchives), EventBus(DescribeEventBus, ListEventBuses),
        Connection(ListConnections), Rule(ListRules)
    ],
    "cloudwatch-logs" Logs => [
        Delivery(DescribeDeliveries), DeliveryDestination(DescribeDeliveryDestinations),
        DeliverySource(DescribeDeliverySources), Destination(DescribeDestinations),
        LogGroup(DescribeLogGroups, ListLogGroups), LogStream(DescribeLogStreams),
        MetricFilter(DescribeMetricFilters), ResourcePolicy(DescribeResourcePolicies),
        SubscriptionFilter(DescribeSubscriptionFilters), Integration(ListIntegrations),
        LogAnomalyDetector(ListLogAnomalyDetectors), ScheduledQuery(ListScheduledQueries)
    ],
    "codeartifact" CodeArtifact => [
        Domain(DescribeDomain, ListDomains), Repository(DescribeRepository, ListRepositories)
    ],
    "codebuild" CodeBuild => [
        Fleet(ListFleets), Project(ListProjects), ReportGroup(ListReportGroups),
        SourceCredential(ListSourceCredentials)
    ],
    "codecommit" CodeCommit => [Repository(GetRepository, ListRepositories)],
    "codeconnections" CodeStarConnections => [
        Connection(GetConnection, ListConnections),
        RepositoryLink(GetRepositoryLink, ListRepositoryLinks)
    ],
    "codedeploy" CodeDeploy => [
        Application(GetApplication, ListApplications),
        DeploymentConfig(GetDeploymentConfig, ListDeploymentConfigs)
    ],
    "codeguru-reviewer" CodeGuruReviewer => [
        RepositoryAssociation(DescribeRepositoryAssociation, ListRepositoryAssociations)
    ],
    "codeguruprofiler" CodeGuruProfiler => [ProfilingGroup(DescribeProfilingGroup, ListProfilingGroups)],
    "codepipeline" CodePipeline => [Pipeline(ListPipelines), Webhook(ListWebhooks)],
    "codestar-notifications" CodeStarNotifications => [
        NotificationRule(DescribeNotificationRule, ListNotificationRules)
    ],
    "cognito-identity-provider" Cognito => [
        UserPoolClient(ListUserPoolClients), UserPool(ListUserPools)
    ],
    "cognito-identity" Cognito => [IdentityPool(DescribeIdentityPool, ListIdentityPools)],
    "comprehend" Comprehend => [
        DocumentClassifier(ListDocumentClassifiers), EntityRecognizer(ListEntityRecognizers),
        Flywheel(ListFlywheels)
    ],
    "config-service" Config => [
        AggregationAuthorization(DescribeAggregationAuthorizations),
        ConfigRule(DescribeConfigRules), ConfigurationAggregator(DescribeConfigurationAggregators),
        ConfigurationRecorder(DescribeConfigurationRecorders, ListConfigurationRecorders),
        ConformancePack(DescribeConformancePacks), DeliveryChannel(DescribeDeliveryChannels),
        OrganizationConfigRule(DescribeOrganizationConfigRules),
        OrganizationConformancePack(DescribeOrganizationConformancePacks),
        StoredQuery(ListStoredQueries)
    ],
    "connect" Connect => [
        Instance(DescribeInstance, ListInstances), ContactFlowModule(ListContactFlowModules),
        ContactFlow(ListContactFlows), HoursOfOperation(ListHoursOfOperations),
        PhoneNumber(ListPhoneNumbersV2), Prompt(ListPrompts), Queue(ListQueues),
        RoutingProfile(ListRoutingProfiles), SecurityProfile(ListSecurityProfiles),
        TrafficDistributionGroup(ListTrafficDistributionGroups)
    ],
    "connectcampaigns" ConnectCampaigns => [Campaign(DescribeCampaign, ListCampaigns)],
    "connectcampaignsv2" ConnectCampaignsV2 => [Campaign(DescribeCampaign, ListCampaigns)],
    "connectcases" Cases => [Domain(GetDomain, ListDomains)],
    "controltower" ControlTower => [
        EnabledBaseline(ListEnabledBaselines), EnabledControl(ListEnabledControls)
    ],
    "cost-and-usage-report-service" CUR => [ReportDefinition(DescribeReportDefinitions)],
    "customer-profiles" CustomerProfiles => [Domain(GetDomain, ListDomains)],
    "cloudfront" CloudFront => [Distribution(GetDistribution, ListDistributions)],
];
