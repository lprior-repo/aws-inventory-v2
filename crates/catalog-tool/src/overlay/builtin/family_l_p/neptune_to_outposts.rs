use super::policy::{Id, Input, Resource};
use crate::classes::DenyReason;

const GLOBAL_NETWORK_BINDING: &[(&str, &str, &str)] = &[(
    "GlobalNetworkId",
    "DescribeGlobalNetworks",
    "GlobalNetworkId",
)];

services! {
    "neptune-graph" {
        calls [
            Region ListGraphs("graphs", LowerNext, Arn["arn", "id", "name", "status"]),
            Region ListGraphSnapshots("graphSnapshots", LowerNext,
                Arn["arn", "id", "name", "sourceGraphId", "status"]),
            Region ListPrivateGraphEndpoints("privateGraphEndpoints", Id::Correlated(&["graphIdentifier"], &["vpcId"]), LowerNext,
                &["vpcId", "vpcEndpointId", "status"], bindings: &[("graphIdentifier", "ListGraphs", "id")]),
        ]
        deny(DenyReason::Mutating) => [
            CancelExportTask, CancelImportTask, CancelQuery, CreateGraph, CreateGraphSnapshot,
            CreateGraphUsingImportTask, CreatePrivateGraphEndpoint, DeleteGraph, DeleteGraphSnapshot,
            DeletePrivateGraphEndpoint, ResetGraph, RestoreGraphFromSnapshot, StartExportTask,
            StartGraph, StartImportTask, StopGraph, TagResource, UntagResource, UpdateGraph,
        ],
        deny(DenyReason::Content) => [ExecuteQuery, GetQuery],
        context("taskIdentifier") => [GetExportTask, GetImportTask],
        context("graphIdentifier") => [GetGraph, GetGraphSummary],
        context("snapshotIdentifier") => [GetGraphSnapshot],
        context("graphIdentifier, vpcId") => [GetPrivateGraphEndpoint],
        summary => [ListExportTasks, ListImportTasks],
        context("graphIdentifier, maxResults") => [ListQueries],
        context("resourceArn") => [ListTagsForResource],
    }

    "neptune" {
        calls [
            Region DescribeDBClusters("DBClusters", Marker, Arn[
                "DBClusterArn", "DBClusterIdentifier", "Engine", "CharacterSetName", "DatabaseName",
                "Status", "MasterUsername", "HostedZoneId", "KmsKeyId", "DbClusterResourceId",
                "CloneGroupId", "StorageType", "NetworkType",
            ], fixed: &[Input::Filter("Filters", "engine", &["neptune"])]),
            Region DescribeDBInstances("DBInstances", Id::Key(&["DbiResourceId"]), Marker,
            &[
                "DBInstanceArn", "DBInstanceIdentifier", "DBInstanceClass", "DBInstanceStatus",
                "DBSubnetGroup", "DbiResourceId", "Endpoint", "Engine", "EngineVersion", "KmsKeyId",
                "MasterUsername", "NetworkType", "PerformanceInsightsEnabled",
                "PerformanceInsightsKMSKeyId", "PromotionTier", "StorageEncrypted", "StorageType",
                "TdeCredentialArn", "VpcSecurityGroups",
            ], fixed: &[Input::Filter("Filters", "engine", &["neptune"])],
                exclude: &["DBInstances.PendingModifiedValues.MasterUserPassword"]),
            Region DescribeDBClusterEndpoints("DBClusterEndpoints", Marker, Arn[
                "DBClusterEndpointArn", "DBClusterIdentifier", "Status", "EndpointType",
                "CustomEndpointType",
            ],
                bindings: &[("DBClusterIdentifier", "DescribeDBClusters", "DBClusterIdentifier")]),
            Region DescribeDBClusterParameterGroups("DBClusterParameterGroups", Marker,
                Arn["DBClusterParameterGroupArn", "DBClusterParameterGroupName"]),
            Region DescribeDBParameterGroups("DBParameterGroups", Marker,
                Arn["DBParameterGroupArn", "DBParameterGroupName"]),
            Region DescribeDBSubnetGroups("DBSubnetGroups", Marker,
                Arn["DBSubnetGroupArn", "DBSubnetGroupName", "VpcId", "SubnetGroupStatus"]),
            Region DescribeDBClusterSnapshots("DBClusterSnapshots", Marker, Arn[
                "DBClusterSnapshotArn", "Status", "VpcId", "MasterUsername", "SnapshotType",
                "KmsKeyId", "SourceDBClusterSnapshotArn", "StorageType",
            ]),
            Region DescribeEventSubscriptions("EventSubscriptionsList", Marker, Arn[
                "EventSubscriptionArn", "CustomerAwsId", "CustSubscriptionId", "SnsTopicArn",
                "Status", "SourceType",
            ]),
            Region DescribeGlobalClusters("GlobalClusters", Marker, Arn[
                "GlobalClusterArn", "GlobalClusterResourceId", "Status", "DatabaseName",
            ], tags: "TagList"),
        ]
        deny(DenyReason::Mutating) => [
            AddRoleToDBCluster, AddSourceIdentifierToSubscription, AddTagsToResource,
            ApplyPendingMaintenanceAction, CopyDBClusterParameterGroup, CopyDBClusterSnapshot,
            CopyDBParameterGroup, CreateDBCluster, CreateDBClusterEndpoint,
            CreateDBClusterParameterGroup, CreateDBClusterSnapshot, CreateDBInstance,
            CreateDBParameterGroup, CreateDBSubnetGroup, CreateEventSubscription, CreateGlobalCluster,
            DeleteDBCluster, DeleteDBClusterEndpoint, DeleteDBClusterParameterGroup,
            DeleteDBClusterSnapshot, DeleteDBInstance, DeleteDBParameterGroup, DeleteDBSubnetGroup,
            DeleteEventSubscription, DeleteGlobalCluster, FailoverDBCluster, FailoverGlobalCluster,
            ModifyDBCluster, ModifyDBClusterEndpoint, ModifyDBClusterParameterGroup,
            ModifyDBClusterSnapshotAttribute, ModifyDBInstance, ModifyDBParameterGroup,
            ModifyDBSubnetGroup, ModifyEventSubscription, ModifyGlobalCluster,
            PromoteReadReplicaDBCluster, RebootDBInstance, RemoveFromGlobalCluster,
            RemoveRoleFromDBCluster, RemoveSourceIdentifierFromSubscription, RemoveTagsFromResource,
            ResetDBClusterParameterGroup, ResetDBParameterGroup, RestoreDBClusterFromSnapshot,
            RestoreDBClusterToPointInTime, StartDBCluster, StopDBCluster, SwitchoverGlobalCluster,
        ],
        context("DBClusterParameterGroupName") => [DescribeDBClusterParameters],
        context("DBClusterSnapshotIdentifier") => [DescribeDBClusterSnapshotAttributes],
        summary => [
            DescribeDBEngineVersions, DescribeEventCategories, DescribeEvents,
            DescribePendingMaintenanceActions,
        ],
        context("DBParameterGroupName") => [DescribeDBParameters],
        context("DBParameterGroupFamily") => [
            DescribeEngineDefaultClusterParameters, DescribeEngineDefaultParameters,
        ],
        context("Engine") => [DescribeOrderableDBInstanceOptions],
        context("DBInstanceIdentifier") => [DescribeValidDBInstanceModifications],
        context("ResourceName") => [ListTagsForResource],
        defer("Returns engine platform version metadata rather than identified Neptune resources; no reviewed inventory identity or dependency binding is available.") => [
            DescribeServerlessV2PlatformVersions,
        ],
    }

    "neptunedata" {
        deny(DenyReason::Mutating) => [
            CancelGremlinQuery, CancelIndexRebuild, CancelLoaderJob, CancelMLDataProcessingJob,
            CancelMLModelTrainingJob, CancelMLModelTransformJob, CancelOpenCypherQuery,
            CreateMLEndpoint, DeleteMLEndpoint, DeletePropertygraphStatistics, DeleteSparqlStatistics,
            ExecuteFastReset, ExecuteGremlinExplainQuery, ExecuteGremlinProfileQuery,
            ExecuteGremlinQuery, ExecuteOpenCypherExplainQuery, ExecuteOpenCypherQuery,
            ManagePropertygraphStatistics, ManageSparqlStatistics, StartIndexRebuild, StartLoaderJob,
            StartMLDataProcessingJob, StartMLModelTrainingJob, StartMLModelTransformJob,
        ],
        defer("Database data plane requires a discovered per-cluster endpoint and query/job context; regional control-plane endpoints cannot execute these operations safely.") => [
            GetEngineStatus, GetGremlinQueryStatus, GetIndexRebuildStatus, GetLoaderJobStatus,
            GetMLDataProcessingJob, GetMLEndpoint, GetMLModelTrainingJob, GetMLModelTransformJob,
            GetOpenCypherQueryStatus, GetPropertygraphStatistics, GetPropertygraphSummary,
            GetRDFGraphSummary, GetSparqlStatistics, GetStorageInfo, ListGremlinQueries,
            ListIndexRebuilds, ListLoaderJobs, ListMLDataProcessingJobs, ListMLEndpoints,
            ListMLModelTrainingJobs, ListMLModelTransformJobs, ListOpenCypherQueries,
        ],
        deny(DenyReason::Content) => [GetPropertygraphStream, GetSparqlStream],
    }

    "network-firewall" {
        calls [
            Region ListFirewalls("Firewalls", Next,
                Arn["FirewallArn", "FirewallName", "TransitGatewayAttachmentId"]),
            Region ListFirewallPolicies("FirewallPolicies", Next, Arn["Arn", "Name"]),
            Region ListFirewallPoliciesV2("FirewallPoliciesV2", Next, Arn["Arn", "Name"]),
            Region ListContainerAssociations("ContainerAssociations", Next, Arn["Arn", "Name"]),
            Region ListRuleGroups("RuleGroups", Next, Arn["Arn", "Name", "VendorName"]),
            Region ListTLSInspectionConfigurations("TLSInspectionConfigurations", Next,
                Arn["Arn", "Name"]),
            Region ListVpcEndpointAssociations("VpcEndpointAssociations", Next,
                Arn["VpcEndpointAssociationArn"]),
        ]
        deny(DenyReason::Mutating) => [
            AcceptNetworkFirewallTransitGatewayAttachment, AssociateAvailabilityZones,
            AssociateFirewallPolicy, AssociateSubnets, CreateContainerAssociation, CreateFirewall,
            CreateFirewallPolicy, CreateFirewallPolicyV2, CreateRuleGroup,
            CreateTLSInspectionConfiguration, CreateVpcEndpointAssociation, DeleteContainerAssociation,
            DeleteFirewall, DeleteFirewallPolicy, DeleteFirewallPolicyV2,
            DeleteNetworkFirewallTransitGatewayAttachment, DeleteProxy, DeleteResourcePolicy,
            DeleteRuleGroup, DeleteTLSInspectionConfiguration, DeleteVpcEndpointAssociation,
            DisassociateAvailabilityZones, DisassociateSubnets, PutResourcePolicy,
            RejectNetworkFirewallTransitGatewayAttachment, StartAnalysisReport, StartFlowCapture,
            StartFlowFlush, TagResource, UntagResource, UpdateAvailabilityZoneChangeProtection,
            UpdateContainerAssociation, UpdateFirewallAnalysisSettings, UpdateFirewallDeleteProtection,
            UpdateFirewallDescription, UpdateFirewallEncryptionConfiguration, UpdateFirewallPolicy,
            UpdateFirewallPolicyChangeProtection, UpdateFirewallPolicyV2, UpdateLoggingConfiguration,
            UpdateProxySettings, UpdateRuleGroup, UpdateSubnetChangeProtection,
            UpdateTLSInspectionConfiguration,
        ],
        summary => [
            DescribeContainerAssociation, DescribeFirewall, DescribeFirewallMetadata,
            DescribeFirewallPolicy, DescribeFirewallPolicyV2, DescribeLoggingConfiguration,
            DescribeProxy, DescribeRuleGroup, DescribeRuleGroupMetadata, DescribeRuleGroupSummary,
            DescribeTLSInspectionConfiguration, ListAnalysisReports,
        ],
        context("FirewallArn, FlowOperationId") => [DescribeFlowOperation, ListFlowOperationResults],
        context("ResourceArn") => [DescribeResourcePolicy, ListTagsForResource],
        context("VpcEndpointAssociationArn") => [DescribeVpcEndpointAssociation],
        context("AnalysisReportId") => [GetAnalysisReportResults],
        context("FirewallArn") => [ListFlowOperations],
        defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
            ListContextStores, ListResourcesInContextStore,
        ],
    }

    "network-security-manager" {
        calls [
            Region ListScopes("scopes", LowerNext,
                Arn["scopeArn", "scopeId", "scopeName", "status"]),
            Region ListPolicies("policies", LowerNext,
                Arn["policyArn", "policyId", "policyName", "status", "firewallType"]),
            Region ListRules("rules", LowerNext,
                Arn["ruleArn", "ruleId", "ruleName", "firewallType", "ruleType", "status"]),
            Region ListDeployments("deployments", LowerNext,
                Arn["deploymentArn", "deploymentId", "deploymentName", "status"]),
            Region GetDeployment("$", None,
                Arn["deploymentArn", "deploymentId", "deploymentName", "status"],
                bindings: &[("deploymentIdentifier", "ListDeployments", "deploymentArn")]),
            Region GetPolicy("$", None,
                Arn["policyArn", "policyId", "policyName", "status", "firewallType"],
                bindings: &[("policyIdentifier", "ListPolicies", "policyArn")]),
            Region GetRule("$", None,
                Arn["ruleArn", "ruleId", "ruleName", "firewallType", "ruleType", "status"],
                bindings: &[("ruleIdentifier", "ListRules", "ruleArn")]),
            Region GetScope("$", None, Arn["scopeArn", "scopeId", "scopeName", "status"],
                bindings: &[("scopeIdentifier", "ListScopes", "scopeArn")]),
        ]
        deny(DenyReason::Mutating) => [
            CreateDeployment, CreateDeploymentSnapshot, CreatePolicy, CreatePolicySnapshot, CreateRule,
            CreateRuleSnapshot, CreateScope, CreateScopeSnapshot, CreateTemplate,
            CreateTemplateSnapshot, DeleteAdminAccount, DeleteDeployment, DeletePolicy, DeleteRule,
            DeleteScope, DeleteTemplate, GenerateRuleConfiguration, PutAdminAccount, TagResource,
            UntagResource, UpdateDeployment, UpdatePolicy, UpdateRule, UpdateScope, UpdateTemplate,
        ],
        context("accountId") => [GetAdminAccount],
        context("templateIdentifier") => [GetTemplate, ListTemplateSnapshots],
        summary => [ListAdminAccounts, ListAggregateResourceSynchronizationStatuses, ListTemplates],
        context("resourceIdentifier") => [ListResourceAssociations],
        context("resourceArn") => [ListTagsForResource],
        defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
            ListEntityCoverages, ListProtectedResourceCoverages,
        ],
        defer("Deployment snapshots are version history, not current deployment configuration.") => [
            ListDeploymentSnapshots,
        ],
        defer("Policy snapshots are version history, not current policy configuration.") => [
            ListPolicySnapshots,
        ],
        defer("Rule snapshots are version history, not current rule configuration.") => [ListRuleSnapshots],
        defer("Scope snapshots are version history, not current scope configuration.") => [
            ListScopeSnapshots,
        ],
        defer("Resource synchronization responses are status records, not durable resource configuration.") => [
            ListResourceSynchronizationStatuses,
        ],
    }

    "networkflowmonitor" {
        calls [
            Region ListMonitors("monitors", LowerNext,
                Arn["monitorArn", "monitorName", "monitorStatus"]),
            Region ListScopes("scopes", LowerNext, Arn["scopeArn", "scopeId", "status"]),
            Region ListPerformanceMonitors("monitors", LowerNext, Key["monitorName"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateMonitor, CreatePerformanceMonitor, CreateScope, DeleteMonitor,
            DeletePerformanceMonitor, DeleteScope, StartQueryMonitorTopContributors,
            StartQueryPerformanceMonitor, StartQueryWorkloadInsightsTopContributors,
            StartQueryWorkloadInsightsTopContributorsData, StopQueryMonitorTopContributors,
            StopQueryPerformanceMonitor, StopQueryWorkloadInsightsTopContributors,
            StopQueryWorkloadInsightsTopContributorsData, TagResource, UntagResource, UpdateMonitor,
            UpdatePerformanceMonitor, UpdateScope,
        ],
        context("monitorName") => [GetMonitor],
        context("monitorName, queryId") => [
            GetQueryResultsMonitorTopContributors, GetQueryStatusMonitorTopContributors,
        ],
        context("scopeId, queryId") => [
            GetQueryResultsWorkloadInsightsTopContributors,
            GetQueryResultsWorkloadInsightsTopContributorsData,
            GetQueryStatusWorkloadInsightsTopContributors,
            GetQueryStatusWorkloadInsightsTopContributorsData,
        ],
        context("scopeId") => [GetScope],
        context("resourceArn") => [ListTagsForResource],
        defer("The modeled performance-monitor operation has no reviewed resource identity and response projection.") => [
            GetMonitorScopeSuggestions, GetPerformanceMonitor, GetQueryResultsPerformanceMonitor,
            GetQueryStatusPerformanceMonitor,
        ],
    }

    "networkmanager" {
        calls [
            Account DescribeGlobalNetworks("GlobalNetworks", Next,
                Arn["GlobalNetworkArn", "GlobalNetworkId", "State"], tags: "Tags"),
            Account ListAttachments("Attachments", Next, Key[
                "AttachmentId", "CoreNetworkId", "CoreNetworkArn", "OwnerAccountId",
                "AttachmentType", "State", "ResourceArn", "SegmentName", "NetworkFunctionGroupName",
            ], tags: "Tags"),
            Account ListConnectPeers("ConnectPeers", Next, Key[
                "ConnectPeerId", "CoreNetworkId", "ConnectAttachmentId", "ConnectPeerState",
                "SubnetArn",
            ], tags: "Tags"),
            Account ListPeerings("Peerings", Next, Key[
                "PeeringId", "CoreNetworkId", "CoreNetworkArn", "OwnerAccountId", "PeeringType",
                "State", "ResourceArn",
            ], tags: "Tags"),
            Account GetSites("Sites", Next,
                Arn["SiteArn", "SiteId", "GlobalNetworkId", "State"], tags: "Tags",
                bindings: GLOBAL_NETWORK_BINDING),
            Account GetDevices("Devices", Next, Arn[
                "DeviceArn", "DeviceId", "GlobalNetworkId", "Type", "SiteId", "State",
            ], tags: "Tags",
                bindings: GLOBAL_NETWORK_BINDING),
            Account GetLinks("Links", Next, Arn[
                "LinkArn", "LinkId", "GlobalNetworkId", "SiteId", "Type", "State",
            ], tags: "Tags",
                bindings: GLOBAL_NETWORK_BINDING),
            Account GetConnections("Connections", Next, Arn[
                "ConnectionArn", "ConnectionId", "GlobalNetworkId", "DeviceId", "ConnectedDeviceId",
                "LinkId", "ConnectedLinkId", "State",
            ], tags: "Tags", bindings: GLOBAL_NETWORK_BINDING),
            Account ListContextStores("ContextStores", Next,
                Arn["ContextStoreArn", "ContextStoreId", "GlobalNetworkId"]),
            Account ListSseConnectTransitGatewayAttachments("SseConnectTransitGatewayAttachments", Next, Arn[
                "SseConnectTransitGatewayAttachmentArn", "SseConnectTransitGatewayAttachmentId",
                "SseConnectId", "State",
            ]),
            Account ListSseConnects("SseConnects", Next,
                Arn["SseConnectArn", "SseConnectId", "Description", "State"], page: 100),
        ]
        deny(DenyReason::Mutating) => [
            AcceptAttachment, AssociateConnectPeer, AssociateCustomerGateway, AssociateLink,
            AssociateTransitGatewayConnectPeer, AssociateContextStore, CreateConnectAttachment,
            CreateConnectPeer, CreateConnection, CreateContextStore, CreateCoreNetwork,
            CreateCoreNetworkPrefixListAssociation, CreateDevice, CreateDirectConnectGatewayAttachment,
            CreateGlobalNetwork, CreateLink, CreateSite, CreateSiteToSiteVpnAttachment,
            CreateTransitGatewayPeering, CreateSseConnect, CreateSseConnectAttachment,
            CreateSseConnectTransitGatewayAttachment, CreateTransitGatewayRouteTableAttachment,
            CreateVpcAttachment, DeleteAttachment, DeleteConnectPeer, DeleteConnection,
            DeleteCoreNetwork, DeleteCoreNetworkPolicyVersion, DeleteCoreNetworkPrefixListAssociation,
            DeleteDevice, DeleteGlobalNetwork, DeleteLink, DeletePeering, DeleteResourcePolicy,
            DeleteContextStore, DeleteSseConnect, DeleteSseConnectTransitGatewayAttachment, DeleteSite,
            DeregisterTransitGateway, DisassociateConnectPeer, DisassociateCustomerGateway,
            DisassociateLink, DisassociateTransitGatewayConnectPeer, DisassociateContextStore,
            ExecuteCoreNetworkChangeSet, PutAttachmentRoutingPolicyLabel, PutCoreNetworkPolicy,
            PutResourcePolicy, RegisterTransitGateway, RejectAttachment,
            RemoveAttachmentRoutingPolicyLabel, RestoreCoreNetworkPolicyVersion,
            StartOrganizationServiceAccessUpdate, StartRouteAnalysis, TagResource, UntagResource,
            UpdateAttachmentNatConfiguration, UpdateConnection, UpdateCoreNetwork, UpdateDevice,
            UpdateDirectConnectGatewayAttachment, UpdateGlobalNetwork, UpdateLink,
            UpdateNetworkResourceMetadata, UpdateSite, UpdateVpcAttachment, UpdateContextStore,
            UpdateSseConnect,
        ],
        context("AttachmentId") => [
            GetConnectAttachment, GetDirectConnectGatewayAttachment, GetSiteToSiteVpnAttachment,
            GetTransitGatewayRouteTableAttachment, GetVpcAttachment,
        ],
        context("ConnectPeerId") => [GetConnectPeer],
        context("GlobalNetworkId") => [
            GetConnectPeerAssociations, GetCustomerGatewayAssociations, GetLinkAssociations,
            GetNetworkResourceCounts, GetNetworkResourceRelationships, GetNetworkResources,
            GetNetworkTelemetry, GetTransitGatewayConnectPeerAssociations,
            GetTransitGatewayRegistrations,
        ],
        context("CoreNetworkId") => [
            GetCoreNetwork, GetCoreNetworkPolicy, ListAttachmentRoutingPolicyAssociations,
            ListCoreNetworkPolicyVersions, ListCoreNetworkPrefixListAssociations,
        ],
        context("CoreNetworkId, PolicyVersionId") => [GetCoreNetworkChangeEvents, GetCoreNetworkChangeSet],
        context("GlobalNetworkId, RouteTableIdentifier") => [GetNetworkRoutes],
        context("ResourceArn") => [GetResourcePolicy, ListTagsForResource],
        context("GlobalNetworkId, RouteAnalysisId") => [GetRouteAnalysis],
        context("PeeringId") => [GetTransitGatewayPeering],
        summary => [ListAttachmentNatConfigurations, ListOrganizationServiceAccessStatus],
        context("CoreNetworkId, SegmentName, EdgeLocation") => [ListCoreNetworkRoutingInformation],
        defer("The modeled collection includes owned and shared core networks without an account-owner request filter; no owned-only selector is available.") => [
            ListCoreNetworks,
        ],
        defer("Requires a modeled context-store or SSE-connect identifier not produced by a reviewed inventory root.") => [
            GetContextStore, GetContextStoreAssociation, GetContextVersion, GetSseConnect,
            GetSseConnectAttachment, GetSseConnectRoutes, GetSseConnectTransitGatewayAttachment,
            ListContextChanges, ListContextStoreAssociations, ListContexts, ListSSERegions,
        ],
    }

    "networkmonitor" {
        calls [
            Region ListMonitors("monitors", LowerNext,
                Arn["monitorArn", "monitorName", "state"], tags: "tags"),
            Region GetMonitor("probes", None, Arn["probeArn", "probeId", "sourceArn", "state"], tags: "tags",
                bindings: &[("monitorName", "ListMonitors", "monitorName")]),
        ]
        deny(DenyReason::Mutating) => [
            CreateMonitor, CreateProbe, DeleteMonitor, DeleteProbe, TagResource, UntagResource,
            UpdateMonitor, UpdateProbe,
        ],
        context("monitorName, probeId") => [GetProbe],
        context("resourceArn") => [ListTagsForResource],
    }

    notifications {}

    "notificationscontacts" {
        calls [
            Account ListEmailContacts("emailContacts", LowerNext, Arn["arn", "name", "status"], exclude: &["emailContacts.address"]),
            Account GetEmailContact("emailContact", None, Arn["arn", "name", "status"], bindings: &[("arn", "ListEmailContacts", "arn")],
                exclude: &["emailContact.address"]),
        ]
        deny(DenyReason::Mutating) => [
            ActivateEmailContact, CreateEmailContact, DeleteEmailContact, SendActivationCode,
            TagResource, UntagResource,
        ],
        context("arn") => [ListTagsForResource],
    }

    "nova-act" {
        calls [
            Region ListWorkflowDefinitions("workflowDefinitionSummaries", LowerNext,
                Arn["workflowDefinitionArn", "workflowDefinitionName", "status"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateAct, CreateSession, CreateWorkflowDefinition, CreateWorkflowRun,
            DeleteWorkflowDefinition, DeleteWorkflowRun, InvokeActStep, UpdateAct, UpdateWorkflowRun,
        ],
        context("workflowDefinitionName") => [GetWorkflowDefinition, ListActs, ListWorkflowRuns],
        context("workflowDefinitionName, workflowRunId") => [GetWorkflowRun, ListSessions],
        context("clientCompatibilityVersion") => [ListModels],
    }

    "oam" {
        calls [
            Region ListLinks("Items", Next, Arn["Arn", "Id", "SinkArn"]),
            Region ListSinks("Items", Next, Arn["Arn", "Id", "Name"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateLink, CreateSink, DeleteLink, DeleteSink, PutSinkPolicy, TagResource, UntagResource,
            UpdateLink,
        ],
        context("Identifier") => [GetLink, GetSink],
        context("SinkIdentifier") => [GetSinkPolicy, ListAttachedLinks],
        context("ResourceArn") => [ListTagsForResource],
    }

    "observabilityadmin" {
        calls [
            Region ListCentralizationRulesForOrganization("CentralizationRuleSummaries", Next, Arn[
                "RuleArn", "RuleName", "CreatorAccountId", "CreatedRegion", "TagPropagationStatus",
                "ContextGraphStatus", "DestinationAccountId", "DestinationRegion",
            ]),
            Region ListTelemetryRules("TelemetryRuleSummaries", Next,
                Arn["RuleArn", "RuleName", "ResourceType", "TelemetryType"]),
            Region ListTelemetryRulesForOrganization("TelemetryRuleSummaries", Next,
                Arn["RuleArn", "RuleName", "ResourceType", "TelemetryType"]),
            Region ListTelemetryPipelines("PipelineSummaries", Next,
                Arn["Arn", "Name", "Status"], tags: "Tags"),
            Region ListS3TableIntegrations("IntegrationSummaries", Next, Arn["Arn", "Status"]),
            Region ListDatasetIntegrations("DatasetIntegrationSummaries", Next,
                Arn["Arn", "RoleArn"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateCentralizationRuleForOrganization, CreateDatasetIntegration, CreateS3TableIntegration,
            CreateTelemetryPipeline, CreateConnector, CreateTelemetryRule,
            CreateTelemetryRuleForOrganization, DeleteCentralizationRuleForOrganization,
            DeleteDatasetIntegration, DeleteConnector, DeleteS3TableIntegration,
            DeleteTelemetryPipeline, DeleteTelemetryRule, DeleteTelemetryRuleForOrganization,
            PutConnectorTelemetryManifest, StartTelemetryEnrichment, StartTelemetryEvaluation,
            StartTelemetryEvaluationForOrganization, StartTelemetryPipelineRefresh,
            StartThirdPartyTelemetryEnrichment, StopTelemetryEnrichment, StopTelemetryEvaluation,
            StopTelemetryEvaluationForOrganization, StopThirdPartyTelemetryEnrichment, TagResource,
            UntagResource, UpdateCentralizationRuleForOrganization, UpdateDatasetIntegration,
            UpdateTelemetryPipeline, UpdateTelemetryRule, UpdateTelemetryRuleForOrganization,
        ],
        context("RuleIdentifier") => [
            GetCentralizationRuleForOrganization, GetTelemetryRule, GetTelemetryRuleForOrganization,
        ],
        context("Arn") => [GetDatasetIntegration, GetS3TableIntegration],
        summary => [
            GetTelemetryEnrichmentStatus, GetTelemetryEvaluationStatus,
            GetTelemetryEvaluationStatusForOrganization, ListResourceTelemetry,
            ListResourceTelemetryForOrganization,
        ],
        context("PipelineIdentifier") => [GetTelemetryPipeline],
        context("ResourceARN") => [ListTagsForResource],
        context("Records, Configuration") => [TestTelemetryPipeline],
        context("Configuration") => [ValidateTelemetryPipelineConfiguration],
        defer("Connector or third-party enrichment identifiers and response contents are not approved for inventory persistence.") => [
            GetConnector, GetConnectorTelemetryManifest, GetConnectorTelemetrySetup,
            GetThirdPartyTelemetryEnrichment, ListConnectors, ListResourcesByConnector,
            ListThirdPartyTelemetryEnrichments,
        ],
    }

    "odb" {
        calls [
            Region ListCloudAutonomousVmClusters("cloudAutonomousVmClusters", LowerNext, Arn[
                "cloudAutonomousVmClusterArn", "cloudAutonomousVmClusterId", "odbNetworkId",
                "odbNetworkArn", "ociResourceAnchorName", "displayName", "status",
                "cloudExadataInfrastructureId", "cloudExadataInfrastructureArn", "hostname", "ocid",
            ]),
            Region ListCloudExadataInfrastructures("cloudExadataInfrastructures", LowerNext, Arn[
                "cloudExadataInfrastructureArn", "cloudExadataInfrastructureId", "displayName",
                "status", "availabilityZoneId", "lastMaintenanceRunId", "nextMaintenanceRunId",
                "ociResourceAnchorName", "ocid", "databaseServerType", "storageServerType",
            ], exclude: &["cloudExadataInfrastructures.customerContactsToSendToOCI.email"]),
            Region ListCloudVmClusters("cloudVmClusters", LowerNext, Arn[
                "cloudVmClusterArn", "cloudVmClusterId", "displayName", "status",
                "cloudExadataInfrastructureId", "cloudExadataInfrastructureArn",
                "exascaleDbStorageVaultId", "exascaleDbStorageVaultArn", "storageManagementType",
                "vmFileSystemStorageType", "vmBackupStorageType", "clusterName", "hostname",
                "lastUpdateHistoryEntryId", "ocid", "ociResourceAnchorName", "scanDnsName",
                "scanDnsRecordId", "odbNetworkId", "odbNetworkArn",
            ]),
            Region ListOdbNetworks("odbNetworks", LowerNext, Arn[
                "odbNetworkArn", "odbNetworkId", "displayName", "status", "availabilityZoneId",
                "customDomainName", "ociNetworkAnchorId", "ociResourceAnchorName", "ociVcnId",
            ]),
            Region ListOdbPeeringConnections("odbPeeringConnections", LowerNext, Arn[
                "odbPeeringConnectionArn", "odbPeeringConnectionId", "displayName", "status",
                "odbNetworkArn", "peerNetworkArn", "odbPeeringConnectionType",
            ]),
            Region ListAutonomousDatabases("autonomousDatabases", LowerNext, Arn[
                "autonomousDatabaseArn", "autonomousDatabaseId", "ociResourceAnchorName", "ocid",
                "displayName", "dbName", "sourceId", "status", "databaseType",
                "autonomousMaintenanceScheduleType", "dataSafeStatus", "databaseManagementStatus",
                "operationsInsightsStatus", "availabilityZoneId", "resourcePoolLeaderId",
                "odbNetworkId", "odbNetworkArn", "localDisasterRecoveryType", "refreshableStatus",
            ], exclude: &["autonomousDatabases.customerContacts.email"]),
            Region ListExadbVmClusters("exadbVmClusters", LowerNext, Arn[
                "exadbVmClusterArn", "exadbVmClusterId", "clusterName", "displayName",
                "exascaleDbStorageVaultArn", "exascaleDbStorageVaultId", "gridImageId",
                "gridImageType", "hostname", "lastUpdateHistoryEntryId", "ocid",
                "ociResourceAnchorName", "odbNetworkArn", "odbNetworkId", "scanDnsName",
                "scanDnsRecordId", "status",
            ]),
            Region ListExascaleDbStorageVaults("exascaleDbStorageVaults", LowerNext, Arn[
                "exascaleDbStorageVaultArn", "exascaleDbStorageVaultId", "availabilityZoneId",
                "cloudExadataInfrastructureArn", "cloudExadataInfrastructureId", "displayName",
                "ocid", "ociResourceAnchorName", "status", "vaultType",
            ]),
        ]
        deny(DenyReason::Mutating) => [
            AcceptMarketplaceRegistration, AssociateIamRoleToResource,
            AssociateVirtualMachinesToCloudVmCluster, AssociateVirtualMachinesToExadbVmCluster,
            CreateAutonomousDatabase, CreateAutonomousDatabaseBackup, CreateAutonomousDatabaseWallet,
            CreateCloudAutonomousVmCluster, CreateCloudExadataInfrastructure, CreateCloudVmCluster,
            CreateExadbVmCluster, CreateExascaleDbStorageVault, CreateOdbNetwork,
            CreateOdbPeeringConnection, DeleteAutonomousDatabase, DeleteAutonomousDatabaseBackup,
            DeleteCloudAutonomousVmCluster, DeleteCloudExadataInfrastructure, DeleteCloudVmCluster,
            DeleteExadbVmCluster, DeleteExascaleDbStorageVault, DeleteOdbNetwork,
            DeleteOdbPeeringConnection, DisassociateIamRoleFromResource,
            DisassociateVirtualMachinesFromCloudVmCluster,
            DisassociateVirtualMachinesFromExadbVmCluster, FailoverAutonomousDatabase,
            InitializeService, RebootAutonomousDatabase, RebootDbNode, RestoreAutonomousDatabase,
            ShrinkAutonomousDatabase, StartAutonomousDatabaseRefresh, StartAutonomousDatabase,
            StartDbNode, StopAutonomousDatabase, StopDbNode, SwitchoverAutonomousDatabase, TagResource,
            UntagResource, UpdateAutonomousDatabase, UpdateAutonomousDatabaseBackup,
            UpdateCloudAutonomousVmCluster, UpdateCloudExadataInfrastructure,
            UpdateCloudExadataInfrastructureStorageCapacity, UpdateCloudVmCluster, UpdateExadbVmCluster,
            UpdateExascaleCloudExadataInfrastructure, UpdateExascaleDbStorageVault, UpdateOdbNetwork,
            UpdateOdbPeeringConnection,
        ],
        context("autonomousDatabaseId") => [
            GetAutonomousDatabase, ListAutonomousDatabaseBackups, ListAutonomousDatabaseClones,
            ListAutonomousDatabasePeers,
        ],
        defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
            ListAutonomousDatabaseRefreshableClones,
        ],
        context("autonomousDatabaseBackupId") => [GetAutonomousDatabaseBackup],
        deny(DenyReason::Secret) => [GetAutonomousDatabaseWalletDetails],
        context("cloudAutonomousVmClusterId") => [
            GetCloudAutonomousVmCluster, ListAutonomousVirtualMachines,
        ],
        context("cloudExadataInfrastructureId") => [
            GetCloudExadataInfrastructure, GetCloudExadataInfrastructureUnallocatedResources,
            ListDbServers,
        ],
        context("cloudVmClusterId") => [GetCloudVmCluster],
        context("dbNodeId") => [GetDbNode],
        context("cloudExadataInfrastructureId, dbServerId") => [GetDbServer],
        context("exadbVmClusterId") => [GetExadbVmCluster],
        context("exascaleDbStorageVaultId") => [GetExascaleDbStorageVault],
        summary => [
            GetOciOnboardingStatus, ListAutonomousDatabaseCharacterSets, ListAutonomousDatabaseVersions,
            ListDbNodes, ListDbSystemShapes, ListFlexComponents, ListGiVersions,
        ],
        context("odbNetworkId") => [GetOdbNetwork],
        context("odbPeeringConnectionId") => [GetOdbPeeringConnection],
        context("giVersion") => [ListGiMinorVersions],
        context("giVersion, shape") => [ListSystemVersions],
        context("resourceArn") => [ListTagsForResource],
    }

    "omics" {
        calls [
            Region ListAnnotationStores("annotationStores", LowerNext,
                Arn["storeArn", "id", "status", "name"]),
            Region ListReferenceStores("referenceStores", LowerNext, Arn["arn", "id", "name"]),
            Region ListSequenceStores("sequenceStores", LowerNext,
                Arn["arn", "id", "name", "status"]),
            Region ListVariantStores("variantStores", LowerNext,
                Arn["storeArn", "id", "status", "name"]),
            Region ListWorkflows("items", ("startingToken", "nextToken"), Arn[
                "arn", "id", "name", "status", "type",
            ], fixed: &[Input::String("type", "PRIVATE")]),
            Region ListRunGroups("items", ("startingToken", "nextToken"), Arn["arn", "id", "name"]),
            Region ListRunCaches("items", ("startingToken", "nextToken"),
                Arn["arn", "id", "name", "status"]),
            Region ListAnnotationStoreVersions("annotationStoreVersions", LowerNext,
                Arn["versionArn", "id", "name", "versionName", "status"],
                bindings: &[("name", "ListAnnotationStores", "name")]),
            Region ListReferences("references", LowerNext,
                Arn["arn", "id", "referenceStoreId", "status"],
                bindings: &[("referenceStoreId", "ListReferenceStores", "id")]),
            Region ListWorkflowVersions("items", ("startingToken", "nextToken"),
                Arn["arn", "workflowId", "versionName", "status"],
                bindings: &[("workflowId", "ListWorkflows", "id")],
                fixed: &[Input::String("type", "PRIVATE")]),
            Region ListConfigurations("items", ("startingToken", "nextToken"),
                Arn["arn", "name", "status"]),
        ]
        deny(DenyReason::Mutating) => [
            AbortMultipartReadSetUpload, AcceptShare, BatchDeleteReadSet, CancelAnnotationImportJob,
            CancelRun, CancelRunBatch, CancelVariantImportJob, CompleteMultipartReadSetUpload,
            CreateAnnotationStore, CreateAnnotationStoreVersion, CreateConfiguration,
            CreateMultipartReadSetUpload, CreateReferenceStore, CreateRunCache, CreateRunGroup,
            CreateSequenceStore, CreateShare, CreateVariantStore, CreateWorkflow, CreateWorkflowVersion,
            DeleteAnnotationStore, DeleteAnnotationStoreVersions, DeleteBatch, DeleteConfiguration,
            DeleteReference, DeleteReferenceStore, DeleteRun, DeleteRunBatch, DeleteRunCache,
            DeleteRunGroup, DeleteS3AccessPolicy, DeleteSequenceStore, DeleteShare, DeleteVariantStore,
            DeleteWorkflow, DeleteWorkflowVersion, PutS3AccessPolicy, StartAnnotationImportJob,
            StartReadSetActivationJob, StartReadSetExportJob, StartReadSetImportJob,
            StartReferenceImportJob, StartRun, StartRunBatch, StartVariantImportJob, TagResource,
            UntagResource, UpdateAnnotationStore, UpdateAnnotationStoreVersion, UpdateRunCache,
            UpdateRunGroup, UpdateSequenceStore, UpdateVariantStore, UpdateWorkflow,
            UpdateWorkflowVersion, UploadReadSetPart,
        ],
        context("jobId") => [GetAnnotationImportJob, GetVariantImportJob],
        context("name") => [GetAnnotationStore, GetConfiguration, GetVariantStore],
        context("name, versionName") => [GetAnnotationStoreVersion],
        context("batchId") => [GetBatch, ListRunsInBatch],
        deny(DenyReason::Content) => [GetReadSet, GetReference, GetRunTask, GetWorkflow, GetWorkflowVersion],
        context("id, sequenceStoreId") => [GetReadSetActivationJob, GetReadSetImportJob, GetReadSetMetadata],
        context("sequenceStoreId, id") => [GetReadSetExportJob],
        context("id, referenceStoreId") => [GetReferenceImportJob, GetReferenceMetadata],
        context("id") => [
            GetReferenceStore, GetRun, GetRunCache, GetRunGroup, GetSequenceStore, ListRunTasks,
        ],
        context("s3AccessPointArn") => [GetS3AccessPolicy],
        context("shareId") => [GetShare],
        context("sequenceStoreId") => [
            ListMultipartReadSetUploads, ListReadSetActivationJobs, ListReadSetExportJobs,
            ListReadSetImportJobs,
        ],
        context("sequenceStoreId, uploadId, partSource") => [ListReadSetUploadParts],
        context("referenceStoreId") => [ListReferenceImportJobs],
        context("resourceOwner") => [ListShares],
        context("resourceArn") => [ListTagsForResource],
        deny(DenyReason::Content) => [ListReadSets],
        defer("Workflow runs are execution records, not durable infrastructure configuration.") => [
            ListRuns,
        ],
        defer("Run batches are execution records, not durable infrastructure configuration.") => [ListBatch],
        defer("Annotation import jobs are transient job records, not durable infrastructure configuration.") => [
            ListAnnotationImportJobs,
        ],
        defer("Variant import jobs are transient job records, not durable infrastructure configuration.") => [
            ListVariantImportJobs,
        ],
    }

    "opensearch" {
        calls [
            Region ListDomainNames("DomainNames", None, Key["DomainName", "EngineType"]),
            Region ListApplications("ApplicationSummaries", LowerNext,
                Arn["arn", "id", "name", "status"]),
            Region ListVpcEndpoints("VpcEndpointSummaryList", Next,
                Key["VpcEndpointId", "DomainArn", "Status"]),
            Region ListDirectQueryDataSources("DirectQueryDataSources", Next,
                Arn["DataSourceArn", "DataSourceName"], tags: "TagList"),
        ]
        deny(DenyReason::Mutating) => [
            AcceptInboundConnection, AddDataSource, AddDirectQueryDataSource, AddReplicationPeer,
            AddTags, AssociatePackage, AssociatePackages, AttachDataSource, AuthorizeVpcEndpointAccess,
            CancelDomainConfigChange, CancelServiceSoftwareUpdate, CreateApplication, CreateDomain,
            CreateIndex, CreateOutboundConnection, CreatePackage, CreateVpcEndpoint, DeleteApplication,
            DeleteDataSource, DeleteDirectQueryDataSource, DeleteDomain, DeleteInboundConnection,
            DeleteIndex, DeleteOutboundConnection, DeletePackage, DeleteVpcEndpoint,
            DeregisterCapability, DetachDataSource, DissociatePackage, DissociatePackages,
            FailoverReplication, PurchaseReservedInstanceOffering, PutDefaultApplicationSetting,
            RegisterCapability, RejectInboundConnection, RemoveReplicationPeer, RemoveTags,
            RevokeVpcEndpointAccess, RollbackServiceSoftwareUpdate, StartDomainMaintenance,
            StartMigration, StartServiceSoftwareUpdate, SwitchoverReplication, UpdateApplication,
            UpdateClone, UpdateDataSource, UpdateDirectQueryDataSource, UpdateDomainConfig, UpdateIndex,
            UpdatePackage, UpdatePackageScope, UpdateScheduledAction, UpdateVpcEndpoint,
        ],
        context("SourceDomainArn, TargetDomainArn, Categories") => [CompareDomainConfiguration],
        context("id, dataSourceArn") => [DescribeDataSourceAttachment],
        deny(DenyReason::Content) => [DescribeDomain, DescribeDomainConfig, DescribeDomains],
        context("DomainName") => [
            DescribeDomainAutoTunes, DescribeDomainChangeProgress, DescribeDomainHealth,
            DescribeDomainNodes, DescribeDomainReplication, DescribeDryRunProgress, GetUpgradeHistory,
            GetUpgradeStatus, ListDataSources, ListDomainMaintenances, ListPackagesForDomain,
            ListScheduledActions, ListVpcEndpointAccess, ListVpcEndpointsForDomain,
        ],
        summary => [
            DescribeInboundConnections, DescribeOutboundConnections, DescribePackages,
            DescribeReservedInstanceOfferings, DescribeReservedInstances, GetCompatibleVersions,
            GetDefaultApplicationSetting, ListVersions,
        ],
        context("Entity, InsightId") => [DescribeInsightDetails],
        context("InstanceType, EngineVersion") => [DescribeInstanceTypeLimits],
        context("VpcEndpointIds") => [DescribeVpcEndpoints],
        context("id") => [GetApplication, ListDataSourceAttachments],
        context("applicationId, capabilityName") => [GetCapability],
        context("DomainName, Name") => [GetDataSource],
        context("DataSourceName") => [GetDirectQueryDataSource],
        context("DomainName, MaintenanceId") => [GetDomainMaintenanceStatus],
        context("DomainName, IndexName") => [GetIndex],
        context("migrationId") => [GetMigration],
        context("PackageID") => [GetPackageVersionHistory, ListDomainsForPackage],
        context("Entity, InsightId, Thumbs") => [InsightFeedback],
        context("Entity") => [ListInsights],
        context("EngineVersion") => [ListInstanceTypeDetails],
        context("applicationId") => [ListMigrations],
        context("ARN") => [ListTags],
        context("DomainName, TargetVersion") => [UpgradeDomain],
    }

    opensearchserverless {}

    "opensearchmemory" {
        calls [
            Region ListSpaces("spaces", Id::Arn("arn"), LowerNext,
            &["spaceId", "name", "status", "createdAt"]),
        ]
        defer("Output contains secret-bearing memory or event content; no reviewed inventory projection is approved.") => [
            BatchGetEvent, GetEvent, GetMemory, GetSpace, SearchEvents, SearchMemories,
        ],
        defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
            ListEvents, ListMemories, ListTagsForResource,
        ],
        deny(DenyReason::Mutating) => [
            CreateEvent, CreateMemory, CreateSpace, DeleteEvent, DeleteMemory, DeleteSpace, TagResource,
            UntagResource, UpdateMemory, UpdateSpace,
        ],
    }

    "osis" {
        calls [
            Region ListPipelines("Pipelines", Next,
                Arn["PipelineArn", "Status", "PipelineName"], tags: "Tags"),
            Region ListPipelineEndpoints("PipelineEndpoints", Next,
                Key["EndpointId", "PipelineArn", "Status", "VpcId"]),
        ]
        deny(DenyReason::Mutating) => [
            CreatePipeline, CreatePipelineEndpoint, DeletePipeline, DeletePipelineEndpoint,
            DeleteResourcePolicy, PutResourcePolicy, RevokePipelineEndpointConnections, StartPipeline,
            StopPipeline, TagResource, UntagResource, UpdatePipeline,
        ],
        deny(DenyReason::Content) => [GetPipeline, GetPipelineBlueprint],
        context("PipelineName") => [GetPipelineChangeProgress],
        context("ResourceArn") => [GetResourcePolicy],
        summary => [ListPipelineBlueprints, ListPipelineEndpointConnections],
        context("Arn") => [ListTagsForResource],
        context("PipelineConfigurationBody") => [ValidatePipeline],
    }

    "outposts" {
        calls [
            Region ListOutposts("Outposts", Next, Arn[
                "OutpostArn", "OutpostId", "OwnerId", "SiteId", "Name", "LifeCycleStatus",
                "AvailabilityZoneId", "SiteArn", "SupportedHardwareType", "RackScalingType",
            ], tags: "Tags"),
            Region ListSites("Sites", Next, Arn[
                "SiteArn", "SiteId", "AccountId", "Name", "OperatingAddressStateOrRegion",
            ], tags: "Tags"),
            Region GetOutpost("Outpost", None, Arn[
                "OutpostArn", "OutpostId", "OwnerId", "SiteId", "Name", "LifeCycleStatus",
                "AvailabilityZoneId", "SiteArn", "SupportedHardwareType", "RackScalingType",
            ], tags: "Tags", bindings: &[("OutpostId", "ListOutposts", "OutpostId")]),
            Region GetSite("Site", None, Arn[
                "SiteArn", "SiteId", "AccountId", "Name", "OperatingAddressStateOrRegion",
            ], tags: "Tags",
                bindings: &[("SiteId", "ListSites", "SiteId")]),
        ]
        deny(DenyReason::Mutating) => [
            CancelCapacityTask, CancelOrder, CreateOrder, CreateOutpost,
            CreatePrivateConnectivityConfig, CreateQuote, CreateRenewal, CreateSite, DeleteOutpost,
            DeleteQuote, DeleteSite, StartCapacityTask, StartConnection, StartOutpostDecommission,
            TagResource, UntagResource, UpdateOutpost, UpdateQuote, UpdateSite, UpdateSiteAddress,
            UpdateSiteRackPhysicalProperties,
        ],
        context("CapacityTaskId, OutpostIdentifier") => [GetCapacityTask],
        context("CatalogItemId") => [GetCatalogItem],
        context("ConnectionId") => [GetConnection],
        context("OrderId") => [GetOrder],
        context("OutpostId") => [GetOutpostInstanceTypes, GetPrivateConnectivityConfig],
        context("OutpostIdentifier") => [
            GetOutpostBillingInformation, GetOutpostSupportedInstanceTypes, GetRenewalPricing,
            ListAssetInstances, ListAssets,
        ],
        context("QuoteIdentifier") => [GetQuote],
        context("SiteId, AddressType") => [GetSiteAddress],
        context("OutpostIdentifier, CapacityTaskId") => [ListBlockingInstancesForCapacityTask],
        summary => [ListCapacityTasks, ListCatalogItems, ListOrderableInstanceTypes, ListOrders, ListQuotes],
        context("ResourceArn") => [ListTagsForResource],
    }
}
