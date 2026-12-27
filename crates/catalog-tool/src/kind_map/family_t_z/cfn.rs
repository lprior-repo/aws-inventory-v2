use crate::kind_map::MappingSource;

pub(super) const SOURCE: MappingSource<'static> = crate::kind_map::source::canonical_rows![
    ..super::super::EMPTY;
    "textract" Textract => [Adapter(ListAdapters, GetAdapter)],
    "timestream-influxdb" Timestream => [
        InfluxDBBackup(ListDbBackups, GetDbBackup), InfluxDBCluster(ListDbClusters, GetDbCluster),
        InfluxDBInstance(ListDbInstances, GetDbInstance, ListDbInstancesForCluster)
    ],
    "transcribe" Transcribe => [
        Vocabulary(ListVocabularies), MedicalVocabulary(ListMedicalVocabularies),
        VocabularyFilter(ListVocabularyFilters),
        CallAnalyticsCategory(ListCallAnalyticsCategories, GetCallAnalyticsCategory)
    ],
    "transfer" Transfer => [
        Agreement(DescribeAgreement, ListAgreements),
        Certificate(ListCertificates, DescribeCertificate),
        Connector(ListConnectors, DescribeConnector), Profile(ListProfiles, DescribeProfile),
        Server(ListServers, DescribeServer), WebApp(ListWebApps, DescribeWebApp),
        Workflow(ListWorkflows, DescribeWorkflow), User(ListUsers, DescribeUser),
        HostKey(ListHostKeys, DescribeHostKey)
    ],
    "translate" Translate => [ParallelData(ListParallelData), Terminology(ListTerminologies)],
    "verifiedpermissions" VerifiedPermissions => [
        PolicyStore(ListPolicyStores, GetPolicyStore),
        PolicyStoreAlias(ListPolicyStoreAliases, GetPolicyStoreAlias),
        IdentitySource(ListIdentitySources, GetIdentitySource), PolicyTemplate(ListPolicyTemplates),
        Policy(ListPolicies)
    ],
    "voice-id" VoiceID => [Domain(ListDomains, DescribeDomain)],
    "vpc-lattice" VpcLattice => [
        DomainVerification(ListDomainVerifications, GetDomainVerification),
        ResourceConfiguration(ListResourceConfigurations, GetResourceConfiguration),
        ResourceGateway(ListResourceGateways, GetResourceGateway),
        ServiceNetworkResourceAssociation(ListServiceNetworkResourceAssociations, GetServiceNetworkResourceAssociation),
        ServiceNetwork(ListServiceNetworks, GetServiceNetwork), Service(ListServices, GetService),
        TargetGroup(ListTargetGroups, GetTargetGroup), Listener(ListListeners),
        ServiceNetworkServiceAssociation(ListServiceNetworkServiceAssociations, GetServiceNetworkServiceAssociation),
        ServiceNetworkVpcAssociation(ListServiceNetworkVpcAssociations, GetServiceNetworkVpcAssociation)
    ],
    "waf" WAF => [
        ByteMatchSet(ListByteMatchSets, GetByteMatchSet), IPSet(ListIPSets, GetIPSet),
        Rule(ListRules, GetRule), SizeConstraintSet(ListSizeConstraintSets, GetSizeConstraintSet),
        SqlInjectionMatchSet(ListSqlInjectionMatchSets, GetSqlInjectionMatchSet),
        WebACL(ListWebACLs, GetWebACL), XssMatchSet(ListXssMatchSets, GetXssMatchSet)
    ],
    "waf-regional" WAFRegional => [
        ByteMatchSet(ListByteMatchSets, GetByteMatchSet),
        GeoMatchSet(ListGeoMatchSets, GetGeoMatchSet), IPSet(ListIPSets, GetIPSet),
        RateBasedRule(ListRateBasedRules, GetRateBasedRule),
        RegexPatternSet(ListRegexPatternSets, GetRegexPatternSet), Rule(ListRules, GetRule),
        SizeConstraintSet(ListSizeConstraintSets, GetSizeConstraintSet),
        SqlInjectionMatchSet(ListSqlInjectionMatchSets, GetSqlInjectionMatchSet),
        WebACL(ListWebACLs, GetWebACL), XssMatchSet(ListXssMatchSets, GetXssMatchSet)
    ],
    "wellarchitected" WellArchitected => [
        Profile(ListProfiles), ReviewTemplate(ListReviewTemplates), Workload(ListWorkloads)
    ],
    "wickr" Wickr => [Network(ListNetworks, GetNetwork)],
    "workspaces-instances" WorkspacesInstances => [
        WorkspaceInstance(ListWorkspaceInstances, GetWorkspaceInstance)
    ],
    "workspaces-web" WorkSpacesWeb => [
        BrowserSettings(ListBrowserSettings, GetBrowserSettings),
        DataProtectionSettings(ListDataProtectionSettings, GetDataProtectionSettings),
        IpAccessSettings(ListIpAccessSettings, GetIpAccessSettings),
        NetworkSettings(ListNetworkSettings, GetNetworkSettings),
        Portal(ListPortals, GetPortal, GetPortalServiceProviderMetadata),
        SessionLogger(ListSessionLoggers, GetSessionLogger),
        TrustStore(ListTrustStores, GetTrustStore),
        UserAccessLoggingSettings(ListUserAccessLoggingSettings, GetUserAccessLoggingSettings),
        UserSettings(ListUserSettings, GetUserSettings), IdentityProvider(ListIdentityProviders)
    ],
    "workspaces" WorkSpaces => [
        ConnectionAlias(DescribeConnectionAliases), WorkspaceIpGroup(DescribeIpGroups),
        Directory(DescribeWorkspaceDirectories), Workspace(DescribeWorkspaces),
        WorkspacesPool(DescribeWorkspacesPools)
    ],
    "xray" XRay => [
        Group(GetGroups, GetGroup), SamplingRule(GetSamplingRules),
        ResourcePolicy(ListResourcePolicies)
    ],
    "timestream-write" Timestream => [
        Database(ListDatabases, DescribeDatabase), Table(ListTables, DescribeTable)
    ],
    "timestream-query" Timestream => [ScheduledQuery(ListScheduledQueries, DescribeScheduledQuery)],
    "wafv2" WAFv2 => [
        IPSet(ListIPSets, GetIPSet),
        LoggingConfiguration(ListLoggingConfigurations, GetLoggingConfiguration),
        RegexPatternSet(ListRegexPatternSets, GetRegexPatternSet),
        RuleGroup(ListRuleGroups, GetRuleGroup), WebACL(ListWebACLs, GetWebACL)
    ],
];
