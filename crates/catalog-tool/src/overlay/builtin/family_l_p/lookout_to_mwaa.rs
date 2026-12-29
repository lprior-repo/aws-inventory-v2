use super::policy::{Id, Input, Resource};
use crate::classes::DenyReason;

services! {
    "lookoutequipment" {
        calls [
            Region ListDatasets("DatasetSummaries", Next,
                Arn["DatasetArn", "DatasetName", "Status"]),
            Region ListInferenceSchedulers("InferenceSchedulerSummaries", Next, Arn[
                "InferenceSchedulerArn", "ModelName", "ModelArn", "InferenceSchedulerName", "Status",
            ]),
            Region ListModels("ModelSummaries", Next, Arn[
                "ModelArn", "ModelName", "DatasetName", "DatasetArn", "Status",
                "ActiveModelVersionArn", "LatestScheduledRetrainingStatus",
                "RetrainingSchedulerStatus",
            ]),
            Region ListLabelGroups("LabelGroupSummaries", Next,
                Arn["LabelGroupArn", "LabelGroupName"]),
            Region ListRetrainingSchedulers("RetrainingSchedulerSummaries", Next,
                Arn["ModelArn", "ModelName", "Status"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateDataset, CreateInferenceScheduler, CreateLabel, CreateLabelGroup, CreateModel,
            CreateRetrainingScheduler, DeleteDataset, DeleteInferenceScheduler, DeleteLabel,
            DeleteLabelGroup, DeleteModel, DeleteResourcePolicy, DeleteRetrainingScheduler,
            ImportDataset, ImportModelVersion, PutResourcePolicy, StartDataIngestionJob,
            StartInferenceScheduler, StartRetrainingScheduler, StopInferenceScheduler,
            StopRetrainingScheduler, TagResource, UntagResource, UpdateActiveModelVersion,
            UpdateInferenceScheduler, UpdateLabelGroup, UpdateModel, UpdateRetrainingScheduler,
        ],
        context("JobId") => [DescribeDataIngestionJob],
        context("DatasetName") => [DescribeDataset, ListSensorStatistics],
        context("InferenceSchedulerName") => [DescribeInferenceScheduler, ListInferenceExecutions],
        deny(DenyReason::Content) => [DescribeLabel, ListLabels],
        context("LabelGroupName") => [DescribeLabelGroup],
        context("ModelName") => [DescribeModel, DescribeRetrainingScheduler, ListModelVersions],
        context("ModelName, ModelVersion") => [DescribeModelVersion],
        context("ResourceArn") => [DescribeResourcePolicy, ListTagsForResource],
        summary => [ListDataIngestionJobs],
        context("InferenceSchedulerName, IntervalStartTime, IntervalEndTime") => [ListInferenceEvents],
    }

    "m2" {
        calls [
            Region ListApplications("applications", LowerNext, Arn[
                "applicationArn", "name", "applicationId", "status", "engineType", "environmentId",
                "versionStatus", "deploymentStatus", "roleArn",
            ]),
            Region ListEnvironments("environments", LowerNext, Arn[
                "environmentArn", "name", "environmentId", "instanceType", "status", "engineType",
                "networkType",
            ]),
            Region GetEnvironment("$", None, Arn[
                "environmentArn", "name", "environmentId", "instanceType", "status", "engineType",
                "vpcId", "loadBalancerArn", "kmsKeyId", "networkType",
            ], tags: "tags", bindings: &[("environmentId", "ListEnvironments", "environmentId")]),
        ]
        deny(DenyReason::Mutating) => [
            CancelBatchJobExecution, CreateApplication, CreateDataSetExportTask,
            CreateDataSetImportTask, CreateDeployment, CreateEnvironment, DeleteApplication,
            DeleteApplicationFromEnvironment, DeleteEnvironment, StartApplication, StartBatchJob,
            StopApplication, TagResource, UntagResource, UpdateApplication, UpdateEnvironment,
        ],
        deny(DenyReason::Content) => [GetApplication, GetApplicationVersion, GetDataSetDetails],
        context("applicationId, executionId") => [GetBatchJobExecution, ListBatchJobRestartPoints],
        context("applicationId, taskId") => [GetDataSetExportTask, GetDataSetImportTask],
        context("deploymentId, applicationId") => [GetDeployment],
        summary => [GetSignedBluinsightsUrl, ListEngineVersions],
        context("applicationId") => [
            ListApplicationVersions, ListBatchJobDefinitions, ListBatchJobExecutions,
            ListDataSetExportHistory, ListDataSetImportHistory, ListDataSets, ListDeployments,
        ],
        context("resourceArn") => [ListTagsForResource],
    }

    "machine-learning" {
        calls [
            Region DescribeMLModels("Results", Next,
                Key["MLModelId", "TrainingDataSourceId", "Name", "Status", "MLModelType"]),
            Region DescribeEvaluations("Results", Next,
                Key["EvaluationId", "MLModelId", "EvaluationDataSourceId", "Name", "Status"]),
            Region DescribeBatchPredictions("Results", Next, Key[
                "BatchPredictionId", "MLModelId", "BatchPredictionDataSourceId", "Name", "Status",
            ]),
        ]
        deny(DenyReason::Mutating) => [
            AddTags, CreateBatchPrediction, CreateDataSourceFromRDS, CreateDataSourceFromRedshift,
            CreateDataSourceFromS3, CreateEvaluation, CreateMLModel, CreateRealtimeEndpoint,
            DeleteBatchPrediction, DeleteDataSource, DeleteEvaluation, DeleteMLModel,
            DeleteRealtimeEndpoint, DeleteTags, UpdateBatchPrediction, UpdateDataSource,
            UpdateEvaluation, UpdateMLModel,
        ],
        summary => [DescribeDataSources],
        context("ResourceId, ResourceType") => [DescribeTags],
        context("BatchPredictionId") => [GetBatchPrediction],
        context("DataSourceId") => [GetDataSource],
        context("EvaluationId") => [GetEvaluation],
        context("MLModelId") => [GetMLModel],
        deny(DenyReason::Paid) => [Predict],
    }

    "macie2" {
        calls [
            Region ListAllowLists("allowLists", LowerNext, Arn["arn", "id", "name"], page: 10),
            Region ListClassificationJobs("items", LowerNext,
                Key["jobId", "jobStatus", "jobType", "name"]),
            Region ListCustomDataIdentifiers("items", LowerNext, Arn["arn", "id", "name"]),
            Region ListFindingsFilters("findingsFilterListItems", LowerNext,
                Arn["arn", "id", "name"], tags: "tags"),
            Region ListMembers("members", LowerNext,
                Arn["arn", "accountId", "relationshipStatus"], tags: "tags",
                fixed: &[Input::String("onlyAssociated", "false")], exclude: &["members.email"]),
            Region ListClassificationScopes("classificationScopes", LowerNext, Key["id", "name"]),
            Region ListSensitivityInspectionTemplates("sensitivityInspectionTemplates", LowerNext,
                Key["id", "name"]),
        ]
        deny(DenyReason::Mutating) => [
            AcceptInvitation, BatchUpdateAutomatedDiscoveryAccounts,
            CreateAllowList, CreateClassificationJob, CreateCustomDataIdentifier, CreateFindingsFilter,
            CreateInvitations, CreateMember, CreateSampleFindings, DeclineInvitations, DeleteAllowList,
            DeleteCustomDataIdentifier, DeleteFindingsFilter, DeleteInvitations, DeleteMember,
            DisableMacie, DisableOrganizationAdminAccount, DisassociateFromAdministratorAccount,
            DisassociateFromMasterAccount, DisassociateMember, EnableMacie,
            EnableOrganizationAdminAccount, PutClassificationExportConfiguration,
            PutFindingsPublicationConfiguration, TagResource, UntagResource, UpdateAllowList,
            UpdateAutomatedDiscoveryConfiguration, UpdateClassificationJob, UpdateClassificationScope,
            UpdateFindingsFilter, UpdateMacieSession, UpdateMemberSession,
            UpdateOrganizationConfiguration, UpdateResourceProfile, UpdateResourceProfileDetections,
            UpdateRevealConfiguration, UpdateSensitivityInspectionTemplate,
        ],
        summary => [
            DescribeBuckets, DescribeOrganizationConfiguration, GetAdministratorAccount,
            GetAutomatedDiscoveryConfiguration, GetBucketStatistics,
            GetClassificationExportConfiguration, GetFindingsPublicationConfiguration,
            GetInvitationsCount, GetMacieSession, GetMasterAccount, GetRevealConfiguration,
            GetUsageStatistics, GetUsageTotals, ListAutomatedDiscoveryAccounts, ListFindings,
            ListInvitations, ListManagedDataIdentifiers, ListOrganizationAdminAccounts, SearchResources,
        ],
        context("jobId") => [DescribeClassificationJob],
        context("id") => [
            GetAllowList, GetClassificationScope, GetCustomDataIdentifier, GetFindingsFilter, GetMember,
            GetSensitivityInspectionTemplate,
        ],
        context("groupBy") => [GetFindingStatistics],
        deny(DenyReason::Content) => [GetFindings, GetSensitiveDataOccurrences],
        context("resourceArn") => [
            GetResourceProfile, ListResourceProfileArtifacts, ListResourceProfileDetections,
            ListTagsForResource,
        ],
        context("findingId") => [GetSensitiveDataOccurrencesAvailability],
        context("regex, sampleText") => [TestCustomDataIdentifier],
            defer("Read-only batch response requires per-item ownership and error semantics review before inventory emission.") => [BatchGetCustomDataIdentifiers],
}

    "mailmanager" {
        calls [
            Region ListAddonInstances("AddonInstances", Next,
                Arn["AddonInstanceArn", "AddonInstanceId", "AddonSubscriptionId", "AddonName"]),
            Region ListAddonSubscriptions("AddonSubscriptions", Next,
                Arn["AddonSubscriptionArn", "AddonSubscriptionId", "AddonName"]),
            Region ListAddressLists("AddressLists", Next,
                Arn["AddressListArn", "AddressListId", "AddressListName"]),
            Region ListArchives("Archives", Next, Key["ArchiveId", "ArchiveName", "ArchiveState"]),
            Region ListIngressPoints("IngressPoints", Next,
                Key["IngressPointId", "IngressPointName", "Status", "Type"]),
            Region ListRelays("Relays", Next, Key["RelayId", "RelayName"]),
            Region ListRuleSets("RuleSets", Next, Key["RuleSetId", "RuleSetName"]),
            Region ListTrafficPolicies("TrafficPolicies", Next,
                Key["TrafficPolicyId", "TrafficPolicyName"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateAddonInstance, CreateAddonSubscription, CreateAddressList, CreateAddressListImportJob,
            CreateArchive, CreateIngressPoint, CreateRelay, CreateRuleSet, CreateTrafficPolicy,
            DeleteAddonInstance, DeleteAddonSubscription, DeleteAddressList, DeleteArchive,
            DeleteIngressPoint, DeleteRelay, DeleteRuleSet, DeleteTrafficPolicy,
            DeregisterMemberFromAddressList, RegisterMemberToAddressList, StartAddressListImportJob,
            StartArchiveExport, StartArchiveSearch, StopAddressListImportJob, StopArchiveExport,
            StopArchiveSearch, TagResource, UntagResource, UpdateArchive, UpdateIngressPoint,
            UpdateRelay, UpdateRuleSet, UpdateTrafficPolicy,
        ],
        context("AddonInstanceId") => [GetAddonInstance],
        context("AddonSubscriptionId") => [GetAddonSubscription],
        context("AddressListId") => [GetAddressList, ListAddressListImportJobs],
        context("JobId") => [GetAddressListImportJob],
        context("ArchiveId") => [GetArchive, ListArchiveExports, ListArchiveSearches],
        context("ExportId") => [GetArchiveExport],
        deny(DenyReason::Content) => [
            GetArchiveMessage, GetArchiveMessageContent, GetArchiveSearchResults,
            ListMembersOfAddressList,
        ],
        context("SearchId") => [GetArchiveSearch],
        deny(DenyReason::Secret) => [GetIngressPoint, GetRelay],
        context("AddressListId, Address") => [GetMemberOfAddressList],
        context("RuleSetId") => [GetRuleSet],
        context("TrafficPolicyId") => [GetTrafficPolicy],
        context("ResourceArn") => [ListTagsForResource],
    }

    "managedblockchain-query" {
        deny(DenyReason::Paid) => [
            BatchGetTokenBalance, GetAssetContract, GetTokenBalance, GetTransaction, ListAssetContracts,
            ListFilteredTransactionEvents, ListTokenBalances, ListTransactionEvents, ListTransactions,
        ],
    }

    "managedblockchain" {
        calls [
            Region ListAccessors("Accessors", Next,
                Arn["Arn", "Id", "Type", "Status", "NetworkType"]),
            Region ListNetworks("Networks", Next, Arn["Arn", "Id", "Name", "Status"]),
            Region ListMembers("Members", Next, Arn["Arn", "Id", "Name", "Status"], bindings: &[("NetworkId", "ListNetworks", "Id")],
                fixed: &[Input::Boolean("IsOwned", true)]),
        ]
        deny(DenyReason::Mutating) => [
            CreateAccessor, CreateMember, CreateNetwork, CreateNode, CreateProposal, DeleteAccessor,
            DeleteMember, DeleteNode, RejectInvitation, TagResource, UntagResource, UpdateMember,
            UpdateNode, VoteOnProposal,
        ],
        deny(DenyReason::Secret) => [GetAccessor],
        context("NetworkId, MemberId") => [GetMember],
        context("NetworkId") => [GetNetwork, ListNodes, ListProposals],
        context("NetworkId, NodeId") => [GetNode],
        context("NetworkId, ProposalId") => [GetProposal, ListProposalVotes],
        summary => [ListInvitations],
        context("ResourceArn") => [ListTagsForResource],
    }

    marketplace_agreement {}

    "marketplace-catalog" {
        deny(DenyReason::Mutating) => [
            CancelChangeSet, DeleteResourcePolicy, PutResourcePolicy,
            StartAssessment, StartChangeSet, TagResource, UntagResource,
        ],
        defer("Entity enumeration requires explicit EntityType dispatch across product, offer and authorization variants; a single fixed type would silently omit entity families.") => [
            DescribeAssessment, DescribeChangeSet, DescribeEntity, GetResourcePolicy, ListAssessments,
            BatchDescribeEntities, ListChangeSets, ListEntities, ListTagsForResource,
        ],
    }

    "marketplace-commerce-analytics" {
        deny(DenyReason::Mutating) => [GenerateDataSet, StartSupportDataExport],
    }

    "marketplace-deployment" {
        defer("Deployment creates registration-token access and tag reads require externally supplied resource ARN; no resource discovery operation exists.") => [
            ListTagsForResource,
        ],
        deny(DenyReason::Mutating) => [
            PutDeploymentParameter, StartDeploymentConfigurationJob, TagResource, UntagResource,
        ],
        defer("Requires deployment-configuration or job identifiers not produced by a reviewed inventory root; returned configuration details are not an approved standalone resource.") => [
            GetDeploymentConfiguration, GetDeploymentConfigurationJob, ListDeploymentConfigurationJobs,
        ],
    }

    "marketplace-discovery" {
        deny(DenyReason::ReferenceData) => [
            GetListing, GetOffer, GetOfferSet, GetOfferTerms, GetProduct, ListFulfillmentOptions,
            ListPurchaseOptions,
        ],
        defer("Product and offer catalog is reference data, not caller-owned resource inventory.") => [
            SearchFacets, SearchListings,
        ],
        defer("Returns product reference attributes rather than caller-owned inventory resources.") => [
            ListListingAttributes,
        ],
    }

    "marketplace-entitlement-service" {
        defer("GetEntitlements requires seller ProductCode; no product discovery or account-scoped inventory operation supplies it.") => [
            GetEntitlements,
        ],
    }

    "marketplace-metering" {
        deny(DenyReason::Mutating) => [BatchMeterUsage, RegisterUsage],
        defer("Metering submits billable consumption or resolves a supplied registration token; no metadata resource discovery exists.") => [
            MeterUsage, ResolveCustomer,
        ],
    }

    "marketplace-reporting" {
        defer("Buyer dashboard is an embedded commerce-report URL, not resource inventory.") => [
            GetBuyerDashboard,
        ],
    }

    "mediaconnect" {
        calls [
            Region ListBridges("Bridges", Next,
                Arn["BridgeArn", "BridgeState", "BridgeType", "Name", "PlacementArn"]),
            Region ListFlows("Flows", Next, Arn["FlowArn", "Name", "SourceType", "Status"]),
            Region ListGateways("Gateways", Next, Arn["GatewayArn", "GatewayState", "Name"]),
            Region ListRouterInputs("RouterInputs", Next, Arn[
                "Arn", "Name", "Id", "InputType", "State", "RegionName", "NetworkInterfaceArn",
                "MaintenanceScheduleType",
            ]),
            Region ListRouterNetworkInterfaces("RouterNetworkInterfaces", Next,
                Arn["Arn", "Name", "Id", "NetworkInterfaceType", "State", "RegionName"]),
            Region ListRouterOutputs("RouterOutputs", Next, Arn[
                "Arn", "Name", "Id", "OutputType", "State", "RoutedState", "RegionName",
                "RoutedInputArn", "NetworkInterfaceArn", "MaintenanceScheduleType",
            ]),
            Region ListGatewayInstances("Instances", Next,
                Arn["GatewayInstanceArn", "GatewayArn", "InstanceId", "InstanceState"]),
            Region ListSourceEndpoints("SourceEndpoints", Next,
                Arn["Arn", "Id", "Name", "ResourceShareOwnership"]),
            Region ListDestinationEndpoints("DestinationEndpoints", Next,
                Arn["Arn", "Id", "Name", "ResourceShareOwnership"]),
        ]
        deny(DenyReason::Mutating) => [
            AddBridgeOutputs, AddBridgeSources, AddFlowMediaStreams, AddFlowOutputs, AddFlowSources,
            AddFlowVpcInterfaces, ConnectEndpoints, CreateBridge, CreateFlow, CreateGateway, CreateRouterInput,
            CreateRouterNetworkInterface, CreateRouterOutput, DeleteBridge, DeleteFlow, DeleteGateway,
            DeleteRouterInput, DeleteRouterNetworkInterface, DeleteRouterOutput,
            DeregisterDestinationEndpoint, DeregisterGatewayInstance, DeregisterSourceEndpoint,
            DisconnectEndpoints, GrantFlowEntitlements, PurchaseOffering, RegisterDestinationEndpoint,
            RegisterSourceEndpoint, RemoveBridgeOutput, RemoveBridgeSource, RemoveFlowMediaStream,
            RemoveFlowOutput, RemoveFlowSource, RemoveFlowVpcInterface, RestartRouterInput,
            RestartRouterOutput, RevokeFlowEntitlement, StartFlow, StartRouterInput, StartRouterOutput,
            StopFlow, StopRouterInput, StopRouterOutput, TagGlobalResource, TagResource,
            TakeRouterInput, UntagGlobalResource, UntagResource, UpdateBridge, UpdateBridgeOutput,
            UpdateBridgeSource, UpdateBridgeState, UpdateDestinationEndpoint, UpdateFlow,
            UpdateFlowEntitlement, UpdateFlowMediaStream, UpdateFlowOutput, UpdateFlowSource,
            UpdateGatewayInstance, UpdateRouterInput, UpdateRouterNetworkInterface, UpdateRouterOutput,
            UpdateSourceEndpoint,
        ],
        context("BridgeArn") => [DescribeBridge],
        context("FlowArn") => [DescribeFlow, DescribeFlowSourceMetadata, DescribeFlowSourceThumbnail],
        context("GatewayArn") => [DescribeGateway],
        context("GatewayInstanceArn") => [DescribeGatewayInstance],
        context("OfferingArn") => [DescribeOffering],
        context("ReservationArn") => [DescribeReservation],
        context("Arn") => [
            GetDestinationEndpoint, GetRouterInput, GetRouterInputSourceMetadata,
            GetRouterInputThumbnail, GetRouterNetworkInterface, GetRouterOutput, GetSourceEndpoint,
        ],
        summary => [ListEntitlements, ListOfferings, ListReservations],
        context("ResourceArn") => [ListTagsForGlobalResource, ListTagsForResource],
            defer("Read-only batch response requires per-item ownership and error semantics review before inventory emission.") => [BatchGetDestinationEndpoint, BatchGetRouterInput, BatchGetRouterNetworkInterface, BatchGetRouterOutput, BatchGetSourceEndpoint],
}

    "mediaconvert" {
        calls [
            Region ListQueues("Queues", Next, Arn["Arn", "Name", "Status", "Type"]),
            Region GetQueue("Queue", None, Arn["Arn", "Name", "Status", "Type"], bindings: &[("Name", "ListQueues", "Name")]),
        ]
        deny(DenyReason::Mutating) => [
            AssociateCertificate, CancelJob, CreateJob, CreateJobTemplate, CreatePreset, CreateQueue,
            CreateResourceShare, DeleteJobTemplate, DeletePolicy, DeletePreset, DeleteQueue,
            DisassociateCertificate, PutPolicy, StartJobsQuery, TagResource, UntagResource,
            UpdateJobTemplate, UpdatePreset, UpdateQueue,
        ],
        summary => [DescribeEndpoints, GetPolicy, ListVersions, Probe, SearchJobs],
        deny(DenyReason::Secret) => [
            GetJob, GetJobTemplate, GetPreset, ListJobTemplates, ListJobs, ListPresets,
        ],
        context("Id") => [GetJobsQueryResults],
        context("Arn") => [ListTagsForResource],
    }

    "medialive" {
        calls [
            Region ListChannels("Channels", Next, Arn["Arn", "Id", "Name", "RoleArn", "State"], tags: "Tags"),
            Region ListInputDevices("InputDevices", Next, Arn[
                "Arn", "ConnectionState", "DeviceSettingsSyncState", "DeviceUpdateStatus", "Id",
                "Name", "Type", "OutputType",
            ], tags: "Tags"),
            Region ListInputSecurityGroups("InputSecurityGroups", Next,
                Arn["Arn", "Id", "State"], tags: "Tags"),
            Region ListInputs("Inputs", Next, Arn[
                "Arn", "Id", "InputSourceType", "Name", "RoleArn", "State", "Type",
            ], tags: "Tags"),
            Region ListMultiplexes("Multiplexes", Next, Arn["Arn", "Id", "Name", "State"], tags: "Tags"),
            Region ListNetworks("Networks", Next, Arn["Arn", "Id", "Name", "State"]),
            Region ListClusters("Clusters", Next,
                Arn["Arn", "ClusterType", "Id", "InstanceRoleArn", "Name", "State"]),
            Region ListSdiSources("SdiSources", Next, Arn["Arn", "Id", "Name", "State", "Type"]),
            Region ListSignalMaps("SignalMaps", Next,
                Arn["Arn", "Id", "MonitorDeploymentStatus", "Name", "Status"], tags: "Tags"),
            Region ListCloudWatchAlarmTemplates("CloudWatchAlarmTemplates", Next, Arn[
                "Arn", "GroupId", "Id", "MetricName", "Name", "TargetResourceType",
            ], tags: "Tags"),
            Region ListCloudWatchAlarmTemplateGroups("CloudWatchAlarmTemplateGroups", Next,
                Arn["Arn", "Id", "Name"], tags: "Tags"),
            Region ListEventBridgeRuleTemplates("EventBridgeRuleTemplates", Next,
                Arn["Arn", "EventType", "GroupId", "Id", "Name"], tags: "Tags"),
            Region ListEventBridgeRuleTemplateGroups("EventBridgeRuleTemplateGroups", Next,
                Arn["Arn", "Id", "Name"], tags: "Tags"),
            Region ListChannelPlacementGroups("ChannelPlacementGroups", Next,
                Arn["Arn", "Id", "ClusterId", "Name", "State"],
                bindings: &[("ClusterId", "ListClusters", "Id")]),
            Region ListNodes("Nodes", Next, Arn["Arn", "Id", "ClusterId", "Name", "State"],
                bindings: &[("ClusterId", "ListClusters", "Id")]),
        ]
        deny(DenyReason::Mutating) => [
            AcceptInputDeviceTransfer, BatchDelete, BatchStart, BatchStop, BatchUpdateSchedule,
            CancelInputDeviceTransfer, ClaimDevice, CreateChannel, CreateChannelPlacementGroup,
            CreateCloudWatchAlarmTemplate, CreateCloudWatchAlarmTemplateGroup, CreateCluster,
            CreateEventBridgeRuleTemplate, CreateEventBridgeRuleTemplateGroup, CreateInput,
            CreateInputSecurityGroup, CreateMultiplex, CreateMultiplexProgram, CreateNetwork,
            CreateNode, CreateNodeRegistrationScript, CreatePartnerInput, CreateSdiSource,
            CreateSignalMap, CreateTags, DeleteChannel, DeleteChannelPlacementGroup,
            DeleteCloudWatchAlarmTemplate, DeleteCloudWatchAlarmTemplateGroup, DeleteCluster,
            DeleteEventBridgeRuleTemplate, DeleteEventBridgeRuleTemplateGroup, DeleteInput,
            DeleteInputSecurityGroup, DeleteMultiplex, DeleteMultiplexProgram, DeleteNetwork,
            DeleteNode, DeleteReservation, DeleteSchedule, DeleteSdiSource, DeleteSignalMap, DeleteTags,
            PurchaseOffering, RebootInputDevice, RejectInputDeviceTransfer, RestartChannelPipelines,
            StartChannel, StartDeleteMonitorDeployment, StartInputDevice,
            StartInputDeviceMaintenanceWindow, StartMonitorDeployment, StartMultiplex,
            StartUpdateSignalMap, StopChannel, StopInputDevice, StopMultiplex, TransferInputDevice,
            UpdateAccountConfiguration, UpdateChannel, UpdateChannelClass, UpdateChannelPlacementGroup,
            UpdateCloudWatchAlarmTemplate, UpdateCloudWatchAlarmTemplateGroup, UpdateCluster,
            UpdateEventBridgeRuleTemplate, UpdateEventBridgeRuleTemplateGroup, UpdateInput,
            UpdateInputDevice, UpdateInputSecurityGroup, UpdateMultiplex, UpdateMultiplexProgram,
            UpdateNetwork, UpdateNode, UpdateNodeState, UpdateReservation, UpdateSdiSource,
        ],
        summary => [DescribeAccountConfiguration, ListOfferings, ListReservations, ListVersions],
        context("ChannelId") => [DescribeChannel, DescribeSchedule, ListAlerts],
        context("ChannelPlacementGroupId, ClusterId") => [DescribeChannelPlacementGroup],
        context("ClusterId") => [DescribeCluster, ListClusterAlerts],
        context("InputId") => [DescribeInput],
        context("InputDeviceId") => [DescribeInputDevice],
        context("InputDeviceId, Accept") => [DescribeInputDeviceThumbnail],
        context("InputSecurityGroupId") => [DescribeInputSecurityGroup],
        context("MultiplexId") => [DescribeMultiplex, ListMultiplexAlerts, ListMultiplexPrograms],
        context("MultiplexId, ProgramName") => [DescribeMultiplexProgram],
        context("NetworkId") => [DescribeNetwork],
        context("ClusterId, NodeId") => [DescribeNode],
        context("OfferingId") => [DescribeOffering],
        context("ReservationId") => [DescribeReservation],
        context("SdiSourceId") => [DescribeSdiSource],
        context("ChannelId, PipelineId, ThumbnailType") => [DescribeThumbnails],
        context("Identifier") => [
            GetCloudWatchAlarmTemplate, GetCloudWatchAlarmTemplateGroup, GetEventBridgeRuleTemplate,
            GetEventBridgeRuleTemplateGroup, GetSignalMap,
        ],
        context("TransferType") => [ListInputDeviceTransfers],
        context("ResourceArn") => [ListTagsForResource],
    }

    "mediapackage-vod" {
        calls [
            Region ListAssets("Assets", Next,
                Arn["Arn", "Id", "PackagingGroupId", "ResourceId", "SourceArn"], tags: "Tags"),
            Region ListPackagingConfigurations("PackagingConfigurations", Next,
                Arn["Arn", "Id", "PackagingGroupId"], tags: "Tags"),
            Region ListPackagingGroups("PackagingGroups", Next, Arn["Arn", "DomainName", "Id"], tags: "Tags"),
        ]
        deny(DenyReason::Mutating) => [
            ConfigureLogs, CreateAsset, CreatePackagingConfiguration, CreatePackagingGroup, DeleteAsset,
            DeletePackagingConfiguration, DeletePackagingGroup, TagResource, UntagResource,
            UpdatePackagingGroup,
        ],
        context("Id") => [DescribeAsset, DescribePackagingConfiguration, DescribePackagingGroup],
        context("ResourceArn") => [ListTagsForResource],
    }

    "mediapackage" {
        calls [
            Region ListOriginEndpoints("OriginEndpoints", Next,
                Arn["Arn", "ChannelId", "Id", "ManifestName"], tags: "Tags", page: 50),
        ]
        deny(DenyReason::Mutating) => [
            ConfigureLogs, CreateChannel, CreateHarvestJob, CreateOriginEndpoint, DeleteChannel,
            DeleteOriginEndpoint, RotateChannelCredentials, RotateIngestEndpointCredentials,
            TagResource, UntagResource, UpdateChannel, UpdateOriginEndpoint,
        ],
        deny(DenyReason::Secret) => [DescribeChannel, ListChannels],
        context("Id") => [DescribeHarvestJob, DescribeOriginEndpoint],
        summary => [ListHarvestJobs],
        context("ResourceArn") => [ListTagsForResource],
    }

    "mediapackagev2" {
        calls [
            Region ListChannelGroups("Items", Next, Arn["Arn", "ChannelGroupName"]),
            Region ListChannels("Items", Next,
                Arn["Arn", "ChannelName", "ChannelGroupName", "InputType"],
                bindings: &[("ChannelGroupName", "ListChannelGroups", "ChannelGroupName")]),
            Region ListOriginEndpoints("Items", Next, Arn[
                "Arn", "ChannelGroupName", "ChannelName", "OriginEndpointName", "ContainerType",
            ],
                bindings: &[("ChannelGroupName", "ListChannels", "ChannelGroupName"), ("ChannelName", "ListChannels", "ChannelName")]),
        ]
        deny(DenyReason::Mutating) => [
            CancelHarvestJob, CreateChannel, CreateChannelGroup, CreateHarvestJob, CreateOriginEndpoint,
            DeleteChannel, DeleteChannelGroup, DeleteChannelPolicy, DeleteOriginEndpoint,
            DeleteOriginEndpointPolicy, PutChannelPolicy, PutOriginEndpointPolicy, ResetChannelState,
            ResetOriginEndpointState, TagResource, UntagResource, UpdateChannel, UpdateChannelGroup,
            UpdateOriginEndpoint,
        ],
        context("ChannelGroupName, ChannelName") => [GetChannel, GetChannelPolicy],
        context("ChannelGroupName") => [GetChannelGroup, ListHarvestJobs],
        context("ChannelGroupName, ChannelName, OriginEndpointName, HarvestJobName") => [GetHarvestJob],
        context("ChannelGroupName, ChannelName, OriginEndpointName") => [
            GetOriginEndpoint, GetOriginEndpointPolicy,
        ],
        context("ResourceArn") => [ListTagsForResource],
    }

    "mediastore-data" {
        deny(DenyReason::Mutating) => [DeleteObject, PutObject],
        deny(DenyReason::Content) => [DescribeObject, GetObject, ListItems],
    }

    "mediastore" {
        calls [
            Region ListContainers("Containers", Next, Arn["ARN", "Name", "Status"]),
            Region DescribeContainer("Container", None, Arn["ARN", "Name", "Status"], bindings: &[("ContainerName", "ListContainers", "Name")]),
        ]
        deny(DenyReason::Mutating) => [
            CreateContainer, DeleteContainer, DeleteContainerPolicy, DeleteCorsPolicy,
            DeleteLifecyclePolicy, DeleteMetricPolicy, PutContainerPolicy, PutCorsPolicy,
            PutLifecyclePolicy, PutMetricPolicy, StartAccessLogging, StopAccessLogging, TagResource,
            UntagResource,
        ],
        context("ContainerName") => [GetContainerPolicy, GetCorsPolicy, GetLifecyclePolicy, GetMetricPolicy],
        context("Resource") => [ListTagsForResource],
    }

    "mediatailor" {
        calls [
            Region ListChannels("Items", Next, Arn["Arn", "ChannelName", "ChannelState"], tags: "Tags"),
            Region ListSourceLocations("Items", Next, Arn["Arn", "SourceLocationName"], tags: "Tags"),
        ]
        deny(DenyReason::Mutating) => [
            ConfigureLogsForChannel, ConfigureLogsForPlaybackConfiguration, CreateChannel,
            CreateLiveSource, CreatePrefetchSchedule, CreateProgram, CreateSourceLocation,
            CreateVodSource, DeleteChannel, DeleteChannelPolicy, DeleteFunction, DeleteLiveSource,
            DeletePlaybackConfiguration, DeletePrefetchSchedule, DeleteProgram, DeleteSourceLocation,
            DeleteVodSource, PutChannelPolicy, PutFunction, PutPlaybackConfiguration, StartChannel,
            StopChannel, TagResource, UntagResource, UpdateChannel, UpdateLiveSource, UpdateProgram,
            UpdateSourceLocation, UpdateVodSource,
        ],
        context("ChannelName") => [DescribeChannel, GetChannelPolicy, GetChannelSchedule],
        context("LiveSourceName, SourceLocationName") => [DescribeLiveSource],
        context("ChannelName, ProgramName") => [DescribeProgram],
        context("SourceLocationName") => [DescribeSourceLocation, ListLiveSources, ListVodSources],
        context("SourceLocationName, VodSourceName") => [DescribeVodSource],
        context("FunctionId") => [GetFunction],
        context("Name") => [GetPlaybackConfiguration],
        context("Name, PlaybackConfigurationName") => [GetPrefetchSchedule],
        context("ResourceArn") => [ListAlerts, ListTagsForResource],
        summary => [ListFunctions, ListPlaybackConfigurations],
        context("PlaybackConfigurationName") => [ListPrefetchSchedules],
    }

    medical_imaging {}

    "memorydb" {
        calls [
            Region DescribeClusters("Clusters", Next, Arn[
                "ARN", "Name", "Status", "MultiRegionClusterName", "NodeType", "ParameterGroupName",
                "ParameterGroupStatus", "SubnetGroupName", "KmsKeyId", "SnsTopicArn",
                "SnsTopicStatus", "ACLName", "NetworkType",
            ]),
            Region DescribeMultiRegionClusters("MultiRegionClusters", Next, Arn[
                "ARN", "MultiRegionClusterName", "Status", "NodeType",
                "MultiRegionParameterGroupName",
            ]),
            Region DescribeParameterGroups("ParameterGroups", Next, Arn["ARN", "Name"]),
            Region DescribeSubnetGroups("SubnetGroups", Next, Arn["ARN", "Name", "VpcId"]),
            Region DescribeACLs("ACLs", Next, Arn["ARN", "Name", "Status"]),
            Region DescribeUsers("Users", Next, Arn["ARN", "Name", "Status"]),
            Region DescribeSnapshots("Snapshots", Next, Arn["ARN", "Name", "Status", "KmsKeyId"]),
        ]
        deny(DenyReason::Mutating) => [
            BatchUpdateCluster, CopySnapshot, CreateACL, CreateCluster, CreateMultiRegionCluster,
            CreateParameterGroup, CreateSnapshot, CreateSubnetGroup, CreateUser, DeleteACL,
            DeleteCluster, DeleteMultiRegionCluster, DeleteParameterGroup, DeleteSnapshot,
            DeleteSubnetGroup, DeleteUser, FailoverShard, PurchaseReservedNodesOffering,
            ResetParameterGroup, TagResource, UntagResource, UpdateACL, UpdateCluster,
            UpdateMultiRegionCluster, UpdateParameterGroup, UpdateSubnetGroup, UpdateUser,
        ],
        summary => [
            DescribeEngineVersions, DescribeEvents, DescribeMultiRegionParameterGroups,
            DescribeReservedNodes, DescribeReservedNodesOfferings, DescribeServiceUpdates,
        ],
        context("MultiRegionParameterGroupName") => [DescribeMultiRegionParameters],
        context("ParameterGroupName") => [DescribeParameters],
        context("MultiRegionClusterName") => [ListAllowedMultiRegionClusterUpdates],
        context("ClusterName") => [ListAllowedNodeTypeUpdates],
        context("ResourceArn") => [ListTags],
    }

    "mgn" {
        calls [
            Region DescribeSourceServers("items", LowerNext, Arn[
                "arn", "sourceServerID", "replicationType", "vcenterClientID", "applicationID",
                "userProvidedID",
            ], tags: "tags"),
            Region DescribeReplicationConfigurationTemplates("items", LowerNext, Arn[
                "arn", "replicationConfigurationTemplateID", "stagingAreaSubnetId",
                "replicationServerInstanceType", "defaultLargeStagingDiskType",
                "ebsEncryptionKeyArn",
            ], tags: "tags"),
            Region DescribeLaunchConfigurationTemplates("items", LowerNext, Arn[
                "arn", "launchConfigurationTemplateID", "mapAutoTaggingMpeID", "ec2LaunchTemplateID",
            ], tags: "tags"),
            Region DescribeVcenterClients("items", LowerNext, Arn[
                "arn", "vcenterClientID", "hostname", "vcenterUUID", "datacenterName",
            ], tags: "tags"),
            Region ListApplications("items", LowerNext,
                Arn["arn", "applicationID", "name", "waveID"], tags: "tags"),
            Region ListConnectors("items", LowerNext,
                Arn["arn", "connectorID", "name", "ssmInstanceID"], tags: "tags"),
            Region ListWaves("items", LowerNext, Arn["arn", "waveID", "name"], tags: "tags"),
        ]
        deny(DenyReason::Mutating) => [
            ArchiveApplication, ArchiveWave, AssociateApplications, AssociateSourceServers,
            ChangeServerLifeCycleState, CreateApplication, CreateConnector,
            CreateLaunchConfigurationTemplate, CreateNetworkMigrationDefinition,
            CreateRemoteSourceAction, CreateReplicationConfigurationTemplate, CreateWave,
            DeleteApplication, DeleteConnector, DeleteJob, DeleteLaunchConfigurationTemplate,
            DeleteNetworkMigrationDefinition, DeleteRemoteSourceAction,
            DeleteReplicationConfigurationTemplate, DeleteSourceServer, DeleteVcenterClient, DeleteWave,
            DisassociateApplications, DisassociateSourceServers, DisconnectFromService, FinalizeCutover,
            InitializeService, PauseReplication, PutSourceServerAction, PutTemplateAction,
            RemoveSourceServerAction, RemoveTemplateAction, ResumeReplication, RetryDataReplication,
            StartCutover, StartExport, StartImport, StartImportFileEnrichment,
            StartNetworkMigrationAnalysis, StartNetworkMigrationCodeGeneration,
            StartNetworkMigrationDeployment, StartNetworkMigrationMapping,
            StartNetworkMigrationMappingUpdate, StartRemoteSourceActionJob, StartReplication, StartTest,
            StopReplication, TagResource, TerminateTargetInstances, UntagResource, UpdateApplication,
            UpdateConnector, UpdateLaunchConfiguration, UpdateLaunchConfigurationDefaults,
            UpdateLaunchConfigurationTemplate, UpdateNetworkMigrationDefinition,
            UpdateNetworkMigrationMapperSegment, UpdateRemoteSourceAction,
            UpdateReplicationConfiguration, UpdateReplicationConfigurationTemplate, UpdateSourceServer,
            UpdateSourceServerReplicationType, UpdateWave,
        ],
        context("jobID") => [DescribeJobLogItems],
        summary => [
            DescribeJobs, ListExports, ListImportFileEnrichments, ListImports, ListManagedAccounts,
            ListNetworkMigrationDefinitions,
        ],
        context("sourceServerID") => [
            GetLaunchConfiguration, GetReplicationConfiguration, ListSourceServerActions,
            ],
        context("networkMigrationDefinitionID") => [
            GetNetworkMigrationDefinition, ListNetworkMigrationExecutions,
        ],
        context("networkMigrationDefinitionID, networkMigrationExecutionID, segmentID, constructID") => [
            GetNetworkMigrationMapperSegmentConstruct,
        ],
        context("exportID") => [ListExportErrors],
        context("importID") => [ListImportErrors],
        context("networkMigrationExecutionID, networkMigrationDefinitionID") => [
            ListNetworkMigrationAnalyses, ListNetworkMigrationAnalysisResults,
            ListNetworkMigrationCodeGenerationSegments, ListNetworkMigrationCodeGenerations,
            ListNetworkMigrationDeployedStacks, ListNetworkMigrationDeployments,
            ListNetworkMigrationMapperSegments, ListNetworkMigrationMappingUpdates,
            ListNetworkMigrationMappings,
        ],
        context("networkMigrationExecutionID, networkMigrationDefinitionID, segmentID") => [
            ListNetworkMigrationMapperSegmentConstructs,
        ],
        context("resourceArn") => [ListTagsForResource],
        context("launchConfigurationTemplateID") => [ListTemplateActions],
        defer("Returns multiple configuration structures without a unique inventory item identity.") => [
            GetLaunchConfigurationDefaults,
        ],
        defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
            ListNetworkMigrationInsights,
        ],
        defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
            ListRemoteSourceActionInvocationResults, ListRemoteSourceActionInvocations,
        ],
        defer("Output contains secret-bearing remote-source action data.") => [
            ListRemoteSourceActionJobs, ListRemoteSourceActions,
        ],
            deny(DenyReason::Mutating) => [MarkAsArchived, UnarchiveApplication, UnarchiveWave],
}

    "migration-hub-refactor-spaces" {
        calls [
            Region ListEnvironments("EnvironmentSummaryList", Next, Arn[
                "Arn", "Name", "EnvironmentId", "NetworkFabricType", "OwnerAccountId",
                "TransitGatewayId", "State",
            ], tags: "Tags"),
            Region ListApplications("ApplicationSummaryList", Next, Arn[
                "Arn", "Name", "OwnerAccountId", "CreatedByAccountId", "ApplicationId",
                "EnvironmentId", "VpcId", "ProxyType", "State",
            ], tags: "Tags", bindings: &[("EnvironmentIdentifier", "ListEnvironments", "EnvironmentId")]),
            Region ListServices("ServiceSummaryList", Next, Arn[
                "Arn", "ServiceId", "Name", "OwnerAccountId", "CreatedByAccountId", "EnvironmentId",
                "ApplicationId", "VpcId", "EndpointType", "State",
            ], tags: "Tags",
                bindings: &[("EnvironmentIdentifier", "ListApplications", "EnvironmentId"), ("ApplicationIdentifier", "ListApplications", "ApplicationId")]),
        ]
        deny(DenyReason::Mutating) => [
            CreateApplication, CreateEnvironment, CreateRoute, CreateService, DeleteApplication,
            DeleteEnvironment, DeleteResourcePolicy, DeleteRoute, DeleteService, PutResourcePolicy,
            TagResource, UntagResource, UpdateRoute,
        ],
        context("EnvironmentIdentifier, ApplicationIdentifier") => [GetApplication, ListRoutes],
        context("EnvironmentIdentifier") => [GetEnvironment, ListEnvironmentVpcs],
        context("Identifier") => [GetResourcePolicy],
        context("EnvironmentIdentifier, ApplicationIdentifier, RouteIdentifier") => [GetRoute],
        context("EnvironmentIdentifier, ApplicationIdentifier, ServiceIdentifier") => [GetService],
        context("ResourceArn") => [ListTagsForResource],
    }

    "migration-hub" {
        calls [
            HomeRegion ListProgressUpdateStreams("ProgressUpdateStreamSummaryList", Next,
                Key["ProgressUpdateStreamName"]),
            HomeRegion ListApplicationStates("ApplicationStateList", Next,
                Key["ApplicationId", "ApplicationStatus"]),
        ]
        deny(DenyReason::Mutating) => [
            AssociateCreatedArtifact, AssociateDiscoveredResource, AssociateSourceResource,
            CreateProgressUpdateStream, DeleteProgressUpdateStream, DisassociateCreatedArtifact,
            DisassociateDiscoveredResource, DisassociateSourceResource, ImportMigrationTask,
            NotifyApplicationState, NotifyMigrationTaskState, PutResourceAttributes,
        ],
        defer("Remaining migration-task detail requires progress-stream/task context; inventory emits stream and application-state summaries only.") => [
            DescribeApplicationState, DescribeMigrationTask, ListCreatedArtifacts,
            ListDiscoveredResources, ListMigrationTaskUpdates, ListMigrationTasks, ListSourceResources,
        ],
    }

    "migrationhub-config" {
        calls [
            HomeRegion DescribeHomeRegionControls("HomeRegionControls", Next,
                Key["ControlId", "HomeRegion"]),
        ]
        deny(DenyReason::Mutating) => [CreateHomeRegionControl, DeleteHomeRegionControl],
        summary => [GetHomeRegion],
    }

    "migrationhuborchestrator" {
        calls [
            HomeRegion ListWorkflows("migrationWorkflowSummary", LowerNext,
                Key["id", "name", "templateId", "adsApplicationConfigurationName", "status"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateTemplate, CreateWorkflow, CreateWorkflowStep, CreateWorkflowStepGroup, DeleteTemplate,
            DeleteWorkflow, DeleteWorkflowStep, DeleteWorkflowStepGroup, RetryWorkflowStep,
            StartWorkflow, StopWorkflow, TagResource, UntagResource, UpdateTemplate, UpdateWorkflow,
            UpdateWorkflowStep, UpdateWorkflowStepGroup,
        ],
        context("id") => [GetTemplate, GetWorkflow],
        context("id, templateId, stepGroupId") => [GetTemplateStep],
        context("templateId, id") => [GetTemplateStepGroup],
        context("workflowId, stepGroupId, id") => [GetWorkflowStep],
        context("id, workflowId") => [GetWorkflowStepGroup],
        summary => [ListPlugins, ListTemplates],
        context("resourceArn") => [ListTagsForResource],
        context("templateId") => [ListTemplateStepGroups],
        context("templateId, stepGroupId") => [ListTemplateSteps],
        context("workflowId") => [ListWorkflowStepGroups],
        context("workflowId, stepGroupId") => [ListWorkflowSteps],
    }

    "migrationhubstrategy" {
        calls [
            HomeRegion ListCollectors("Collectors", LowerNext, Key["collectorId", "hostName"]),
            HomeRegion ListAnalyzableServers("analyzableServers", LowerNext,
                Key["hostname", "ipAddress"]),
            HomeRegion ListServers("serverInfos", LowerNext, Key["id", "name"]),
            HomeRegion ListApplicationComponents("applicationComponentInfos", LowerNext,
                Key["id", "name"]),
            HomeRegion ListImportFileTask("taskInfos", LowerNext, Key["id", "status"]),
        ]
        context("applicationComponentId") => [
            GetApplicationComponentDetails, GetApplicationComponentStrategies,
        ],
        context("id") => [GetAssessment, GetImportFileTask, GetRecommendationReportDetails],
        defer("Settings and reference data, not a resource collection. Pinned operations: Gets settings, references, or state.") => [
            GetLatestAssessmentId, GetPortfolioPreferences, GetPortfolioSummary,
        ],
        context("serverId") => [GetServerDetails, GetServerStrategies],
        deny(DenyReason::Mutating) => [
            PutPortfolioPreferences, StartAssessment, StartImportFileTask,
            StartRecommendationReportGeneration, StopAssessment, UpdateApplicationComponentConfig,
            UpdateServerConfig,
        ],
    }

    "mpa" {
        calls [
            Region ListApprovalTeams("ApprovalTeams", Next, Arn["Arn", "Name", "Status"]),
            Region ListIdentitySources("IdentitySources", Next,
                Arn["IdentitySourceArn", "IdentitySourceType", "Status"]),
        ]
        deny(DenyReason::Mutating) => [
            CancelSession, CreateApprovalTeam, CreateIdentitySource, DeleteIdentitySource,
            DeleteInactiveApprovalTeamVersion, StartActiveApprovalTeamDeletion,
            StartApprovalTeamBaseline, TagResource, UntagResource, UpdateApprovalTeam,
        ],
        context("Arn") => [GetApprovalTeam],
        context("IdentitySourceArn") => [GetIdentitySource],
        context("PolicyVersionArn") => [GetPolicyVersion],
        context("ResourceArn, PolicyName, PolicyType") => [GetResourcePolicy],
        context("SessionArn") => [GetSession],
        summary => [ListPolicies],
        context("PolicyArn") => [ListPolicyVersions],
        context("ResourceArn") => [ListResourcePolicies, ListTagsForResource],
        context("ApprovalTeamArn") => [ListSessions],
    }

    "mq" {
        calls [
            Region ListBrokers("BrokerSummaries", Next, Arn[
                "BrokerArn", "BrokerId", "BrokerName", "BrokerState", "EngineType",
                "HostInstanceType",
            ]),
            Region ListConfigurations("Configurations", Next,
                Arn["Arn", "EngineType", "Id", "Name"], tags: "Tags"),
            Region DescribeBroker("$", None, Arn[
                "BrokerArn", "BrokerId", "BrokerName", "BrokerState", "EngineType",
                "HostInstanceType", "PendingHostInstanceType", "StorageType",
            ], tags: "Tags", bindings: &[("BrokerId", "ListBrokers", "BrokerId")]),
        ]
        deny(DenyReason::Mutating) => [
            CreateBroker, CreateConfiguration, CreateTags, CreateUser, DeleteBroker,
            DeleteConfiguration, DeleteTags, DeleteUser, Promote, RebootBroker, UpdateBroker,
            UpdateConfiguration, UpdateUser,
        ],
        summary => [DescribeBrokerEngineTypes, DescribeBrokerInstanceOptions],
        context("ConfigurationId") => [DescribeConfiguration, ListConfigurationRevisions],
        context("ConfigurationId, ConfigurationRevision") => [DescribeConfigurationRevision],
        context("BrokerId") => [DescribeSharedResources, ListUsers],
        context("BrokerId, Username") => [DescribeUser],
        context("ResourceArn") => [ListTags],
    }

    "mturk" {
        deny(DenyReason::Mutating) => [
            AcceptQualificationRequest, AssociateQualificationWithWorker,
            CreateAdditionalAssignmentsForHIT, CreateHIT, CreateHITType, CreateHITWithHITType,
            CreateQualificationType, CreateWorkerBlock, DeleteHIT, DeleteQualificationType,
            DeleteWorkerBlock, DisassociateQualificationFromWorker, NotifyWorkers, RejectAssignment,
            RejectQualificationRequest, SendBonus, SendTestEventNotification, UpdateExpirationForHIT,
            UpdateHITReviewStatus, UpdateHITTypeOfHIT, UpdateNotificationSettings,
            UpdateQualificationType,
        ],
        defer("Worker/assignment/HIT responses contain task questions, answers or worker records; no metadata-only infrastructure enumeration is available.") => [
            GetAccountBalance, GetQualificationScore, GetQualificationType,
            ListBonusPayments, ListQualificationRequests, ListQualificationTypes,
            ListReviewPolicyResultsForHIT, ListWorkerBlocks, ListWorkersWithQualificationType,
        ],
        deny(DenyReason::Content) => [
            GetAssignment, GetFileUploadURL, GetHIT, ListAssignmentsForHIT, ListHITs,
            ListHITsForQualificationType, ListReviewableHITs,
        ],
            deny(DenyReason::Mutating) => [ApproveAssignment],
}

    "mwaa-serverless" {
        calls [
            Region ListWorkflows("Workflows", Next, Arn["WorkflowArn", "Name", "WorkflowStatus"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateAirflowUiUrl, CreateWorkflow, DeleteWorkflow, StartWorkflowRun, StopWorkflowRun,
            TagResource, UntagResource, UpdateWorkflow,
        ],
        context("WorkflowArn, TaskInstanceId, RunId") => [GetTaskInstance],
        context("WorkflowArn") => [GetWorkflow, ListWorkflowRuns, ListWorkflowVersions],
        context("WorkflowArn, RunId") => [GetWorkflowRun, ListTaskInstances],
        context("ResourceArn") => [ListTagsForResource],
    }

    "mwaa" {
        calls [
            Region ListEnvironments("Environments", Next, Key["$"])
        ]
        deny(DenyReason::Mutating) => [
            CreateCliToken, CreateEnvironment, CreateWebLoginToken, DeleteEnvironment, InvokeRestApi,
            PublishMetrics, TagResource, UntagResource, UpdateEnvironment,
        ],
        deny(DenyReason::Secret) => [GetEnvironment],
        defer("Environment summaries are safe; GetEnvironment exposes arbitrary Airflow configuration values that may contain credentials.") => [
            ListTagsForResource,
        ],
    }
}
