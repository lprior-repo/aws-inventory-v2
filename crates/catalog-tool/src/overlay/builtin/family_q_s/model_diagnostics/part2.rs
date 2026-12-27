modeled_operations! {
    "s3vectors" => {
        selectors: [GetVectors],
        tags: [],
    },
    "sagemaker" => {
        selectors: [
            BatchDescribeModelPackage, BatchReplaceClusterNodes, DescribeAIBenchmarkJob,
            DescribeAIWorkloadConfig, DescribeAction, DescribeAlgorithm, DescribeApp,
            DescribeAppImageConfig, DescribeArtifact, DescribeAutoMLJob, DescribeAutoMLJobV2,
            DescribeCluster, DescribeClusterEvent, DescribeClusterExtension, DescribeClusterNode,
            DescribeClusterOperation, DescribeClusterSchedulerConfig, DescribeCodeRepository,
            DescribeCompilationJob, DescribeComputeQuota, DescribeContext,
            DescribeDataQualityJobDefinition, DescribeDevice, DescribeDeviceFleet, DescribeDomain,
            DescribeEdgeDeploymentPlan, DescribeEdgePackagingJob, DescribeExperiment,
            DescribeFeatureGroup, DescribeFeatureMetadata, DescribeFlowDefinition, DescribeHub,
            DescribeHubContent, DescribeHumanTaskUi, DescribeHyperParameterTuningJob, DescribeImage,
            DescribeImageVersion, DescribeInferenceComponent, DescribeInferenceExperiment,
            DescribeInferenceRecommendationsJob, DescribeJob, DescribeJobSchemaVersion,
            DescribeLabelingJob, DescribeLineageGroup, DescribeMlflowApp,
            DescribeMlflowTrackingServer, DescribeModel, DescribeModelBiasJobDefinition,
            DescribeModelCard, DescribeModelCardExportJob, DescribeModelExplainabilityJobDefinition,
            DescribeModelPackage, DescribeModelPackageGroup, DescribeModelQualityJobDefinition,
            DescribeMonitoringSchedule, DescribeNotebookInstance,
            DescribeNotebookInstanceLifecycleConfig, DescribeOptimizationJob, DescribePartnerApp,
            DescribePipeline, DescribePipelineDefinitionForExecution, DescribePipelineExecution,
            DescribeProcessingJob, DescribeProject, DescribeReservedCapacity, DescribeSpace,
            DescribeStudioLifecycleConfig, DescribeSubscribedWorkteam, DescribeTrainingJob,
            DescribeTrainingPlan, DescribeTrainingSession, DescribeTransformJob, DescribeTrial,
            DescribeTrialComponent, DescribeUserProfile, DescribeWorkforce, DescribeWorkteam,
            ExtendTrainingPlan, GetDeviceFleetReport, GetLineageGroupPolicy,
            GetModelPackageGroupPolicy, GetSearchSuggestions, ListClusterExtensionVersions,
            ListClusterOperations, ListHubContentVersions, ListHubContents,
            ListInferenceRecommendationsJobSteps, ListJobSchemaVersions, ListJobs,
            ListLabelingJobsForWorkteam, ListModelCardExportJobs, ListMonitoringAlerts,
            ListPipelineExecutions, ListPipelineParametersForExecution, ListStageDevices,
            ListTrainingJobsForHyperParameterTuningJob, ListUltraServersByReservedCapacity,
            RenderUiTemplate, RetryPipelineExecution, Search,
        ],
        tags: [],
    },
    "sagemaker-edge" => {
        selectors: [GetDeployments, GetDeviceRegistration],
        tags: [],
    },
    "sagemaker-geospatial" => {
        selectors: [
            GetEarthObservationJob, GetRasterDataCollection, GetTile, GetVectorEnrichmentJob,
            SearchRasterDataCollection,
        ],
        tags: [],
    },
    "sagemakertrainingsessionruntime" => {
        selectors: [
            GetSamplingOperationResult, GetTrainingOperationResult,
            SampleTrainingSessionWithResponseStream,
        ],
        tags: [],
    },
    "savingsplans" => {
        selectors: [DescribeSavingsPlanRates, ReturnSavingsPlan],
        tags: [],
    },
    "scheduler" => {
        selectors: [GetSchedule, GetScheduleGroup],
        tags: [],
    },
    "schemas" => {
        selectors: [
            DescribeCodeBinding, DescribeDiscoverer, DescribeRegistry, DescribeSchema,
            GetCodeBindingSource, GetDiscoveredSchema, ListSchemaVersions, SearchSchemas,
        ],
        tags: [],
    },
    "secrets-manager" => {
        selectors: [
            DescribeSecret, GetResourcePolicy, ListResourcePolicies, ListSecretVersionIds,
            ReplicateSecretToRegions, ValidateResourcePolicy,
        ],
        tags: [],
    },
    "security-ir" => {
        selectors: [
            BatchGetMemberAccountDetails, CloseCase, GetFindingMetrics, GetMembership,
            ListCaseEdits, ListComments, ListInvestigations,
        ],
        tags: [],
    },
    "securityagent" => {
        selectors: [
            BatchGetAgentSpaces, BatchGetArtifactMetadata, BatchGetCodeReviewJobTasks,
            BatchGetCodeReviewJobs, BatchGetCodeReviews, BatchGetFindings, BatchGetPentestJobTasks,
            BatchGetPentestJobs, BatchGetPentests, BatchGetSecurityRequirements,
            BatchGetTargetDomains, BatchGetThreatModelJobTasks, BatchGetThreatModelJobs,
            BatchGetThreatModels, BatchGetThreats, DescribePrivateConnection, GetApplication,
            GetArtifact, GetIntegration, GetSecurityRequirementPack, InitiateProviderRegistration,
            ListActorMessages, ListArtifacts, ListCodeReviewJobTasks,
            ListCodeReviewJobsForCodeReview, ListCodeReviews, ListDiscoveredEndpoints, ListFindings,
            ListIntegratedResources, ListMemberships, ListPentestJobTasks,
            ListPentestJobsForPentest, ListPentests, ListSecurityRequirements,
            ListThreatModelJobTasks, ListThreatModelJobs, ListThreatModels, ListThreats,
            VerifyTargetDomain,
        ],
        tags: [ListTagsForResource],
    },
    "securityhub" => {
        selectors: [
            BatchGetAutomationRules, BatchGetConfigurationPolicyAssociations,
            BatchGetSecurityControls, BatchGetStandardsControlAssociations,
            DescribeStandardsControls, GenerateRecommendedPolicyV2, GetAggregatorV2,
            GetAutomationRuleV2, GetConfigurationPolicy, GetConfigurationPolicyAssociation,
            GetConnector, GetConnectorV2, GetExportJobV2, GetFindingAggregator, GetFindingsTrendsV2,
            GetInsightResults, GetMembers, GetRecommendedPolicyV2, GetResourcesStatisticsV2,
            GetResourcesTrendsV2, GetSecurityControlDefinition, GetSoftwareResourcesV2,
            GetSoftwareStatisticsV2, InviteMembers, ListExposuresByRemediationV2,
        ],
        tags: [],
    },
    "securitylake" => {
        selectors: [GetSubscriber],
        tags: [],
    },
    "serverlessapplicationrepository" => {
        selectors: [
            GetApplication, GetApplicationPolicy, GetCloudFormationTemplate,
            ListApplicationDependencies, ListApplicationVersions, UnshareApplication,
        ],
        tags: [],
    },
    "service-catalog" => {
        selectors: [
            DescribeConstraint, DescribeCopyProductStatus, DescribePortfolio,
            DescribePortfolioShareStatus, DescribePortfolioShares, DescribeProductView,
            DescribeProvisionedProductPlan, DescribeRecord, DescribeServiceAction,
            DescribeServiceActionExecutionParameters, DescribeTagOption, ListBudgetsForResource,
            ListLaunchPaths, ListOrganizationPortfolioAccess, ListPortfolioAccess,
            ListPortfoliosForProduct, ListProvisioningArtifacts,
            ListProvisioningArtifactsForServiceAction, ListResourcesForTagOption,
            ListServiceActionsForProvisioningArtifact, ListStackInstancesForProvisionedProduct,
            NotifyProvisionProductEngineWorkflowResult,
            NotifyTerminateProvisionedProductEngineWorkflowResult,
            NotifyUpdateProvisionedProductEngineWorkflowResult,
        ],
        tags: [],
    },
    "service-catalog-appregistry" => {
        selectors: [
            GetApplication, GetAssociatedResource, GetAttributeGroup, ListAssociatedAttributeGroups,
            ListAssociatedResources, ListAttributeGroupsForApplication, SyncResource,
        ],
        tags: [],
    },
    "service-quotas" => {
        selectors: [
            GetAWSDefaultServiceQuota, GetQuotaUtilizationReport, GetRequestedServiceQuotaChange,
            GetServiceQuota, GetServiceQuotaIncreaseRequestFromTemplate,
            ListAWSDefaultServiceQuotas, ListRequestedServiceQuotaChangeHistoryByQuota,
            ListServiceQuotas,
        ],
        tags: [ListTagsForResource],
    },
    "servicediscovery" => {
        selectors: [
            GetInstance, GetInstancesHealthStatus, GetNamespace, GetOperation, GetService,
            GetServiceAttributes, ListInstances,
        ],
        tags: [],
    },
    "ses" => {
        selectors: [
            DescribeConfigurationSet, DescribeReceiptRule, DescribeReceiptRuleSet,
            GetIdentityDkimAttributes, GetIdentityMailFromDomainAttributes,
            GetIdentityNotificationAttributes, GetIdentityPolicies, ListIdentityPolicies,
            ReorderReceiptRuleSet, VerifyDomainDkim, VerifyEmailAddress,
        ],
        tags: [],
    },
    "sesv2" => {
        selectors: [
            BatchGetMetricData, GetBlacklistReports, GetConfigurationSet,
            GetConfigurationSetEventDestinations, GetContactList, GetDedicatedIp,
            GetDedicatedIpPool, GetDeliverabilityTestReport, GetDomainDeliverabilityCampaign,
            GetDomainStatisticsReport, GetEmailAddressInsights, GetEmailIdentity,
            GetEmailIdentityPolicies, GetExportJob, GetImportJob, GetMultiRegionEndpoint,
            GetReputationEntity, GetTenant, ListDomainDeliverabilityCampaigns, ListResourceTenants,
            ListTenantResources,
        ],
        tags: [],
    },
    "shield" => {
        selectors: [DescribeAttack, DescribeProtectionGroup, ListResourcesInProtectionGroup],
        tags: [],
    },
    "signer" => {
        selectors: [
            DescribeSigningJob, GetRevocationStatus, GetSigningPlatform, GetSigningProfile,
            ListProfilePermissions, SignPayload,
        ],
        tags: [],
    },
    "simpledbv2" => {
        selectors: [GetExport],
        tags: [],
    },
    "snow-device-management" => {
        selectors: [
            DescribeDevice, DescribeDeviceEc2Instances, DescribeExecution, DescribeTask,
            ListDeviceResources, ListExecutions,
        ],
        tags: [],
    },
    "snowball" => {
        selectors: [
            DescribeAddress, DescribeCluster, DescribeJob, DescribeReturnShippingLabel,
            GetJobManifest, GetJobUnlockCode, GetSoftwareUpdates, ListClusterJobs,
            ListServiceVersions,
        ],
        tags: [],
    },
    "socialmessaging" => {
        selectors: [
            DeprecateWhatsAppFlow, GetLinkedWhatsAppBusinessAccount,
            GetLinkedWhatsAppBusinessAccountPhoneNumber, GetWhatsAppBusinessPublicKey,
            GetWhatsAppCallPermission, GetWhatsAppFlow, GetWhatsAppFlowPreview,
            GetWhatsAppMessageMedia, GetWhatsAppMessageTemplate, ListWhatsAppFlowAssets,
            ListWhatsAppFlows, ListWhatsAppMessageTemplates, ListWhatsAppTemplateLibrary,
            PostWhatsAppMessageMedia, PublishWhatsAppFlow,
        ],
        tags: [],
    },
    "ssm" => {
        selectors: [
            DescribeAssociationExecutionTargets, DescribeAssociationExecutions,
            DescribeAutomationStepExecutions, DescribeDocument, DescribeDocumentPermission,
            DescribeEffectiveInstanceAssociations, DescribeEffectivePatchesForPatchBaseline,
            DescribeInstanceAssociationsStatus, DescribeInstancePatchStates,
            DescribeInstancePatchStatesForPatchGroup, DescribeInstancePatches,
            DescribeMaintenanceWindowExecutionTaskInvocations,
            DescribeMaintenanceWindowExecutionTasks, DescribeMaintenanceWindowExecutions,
            DescribeMaintenanceWindowsForTarget, DescribePatchGroupState, DescribePatchProperties,
            DescribeSessions, GetAutomationExecution, GetCalendarState, GetCloudConnector,
            GetConnectionStatus, GetDeployablePatchSnapshotForInstance, GetExecutionPreview,
            GetMaintenanceWindow, GetMaintenanceWindowExecution, GetMaintenanceWindowExecutionTask,
            GetMaintenanceWindowExecutionTaskInvocation, GetMaintenanceWindowTask, GetOpsMetadata,
            GetPatchBaseline, GetPatchBaselineForPatchGroup, GetServiceSetting,
            LabelParameterVersion, ListDocumentMetadataHistory, ListInventoryEntries,
            ListNodesSummary,
        ],
        tags: [ListTagsForResource],
    },
    "ssm-contacts" => {
        selectors: [
            ActivateContactChannel, DeactivateContactChannel, DescribeEngagement, DescribePage,
            GetContact, GetContactChannel, GetContactPolicy, GetRotation, GetRotationOverride,
            ListPreviewRotationShifts,
        ],
        tags: [],
    },
    "ssm-incidents" => {
        selectors: [
            BatchGetIncidentFindings, GetIncidentRecord, GetReplicationSet, GetResourcePolicies,
            GetResponsePlan, GetTimelineEvent, ListIncidentFindings, ListRelatedItems,
            ListTimelineEvents,
        ],
        tags: [],
    },
    "ssm-quicksetup" => {
        selectors: [GetConfiguration, GetConfigurationManager],
        tags: [ListTagsForResource],
    },
    "ssm-sap" => {
        selectors: [
            GetComponent, GetConfigurationCheckOperation, GetOperation, GetResourcePermission,
            ListConfigurationCheckOperations, ListOperationEvents, ListOperations,
            ListSubCheckResults, ListSubCheckRuleResults,
        ],
        tags: [],
    },
    "sso" => {
        selectors: [ListAccountRoles, ListAccounts],
        tags: [],
    },
    "sso-admin" => {
        selectors: [
            DescribeAccountAssignmentCreationStatus, DescribeAccountAssignmentDeletionStatus,
            DescribeApplication, DescribeApplicationAssignment, DescribeApplicationProvider,
            DescribeInstance, DescribeInstanceAccessControlAttributeConfiguration,
            DescribePermissionSet, DescribePermissionSetProvisioningStatus, DescribeRegion,
            DescribeTrustedTokenIssuer, GetApplicationAccessScope,
            GetApplicationAssignmentConfiguration, GetApplicationAuthenticationMethod,
            GetApplicationGrant, GetApplicationSessionConfiguration,
            GetInlinePolicyForPermissionSet, GetPermissionsBoundaryForPermissionSet,
            ListAccountAssignmentCreationStatus, ListAccountAssignmentDeletionStatus,
            ListPermissionSetProvisioningStatus, ListRegions,
        ],
        tags: [ListTagsForResource],
    },
    "storage-gateway" => {
        selectors: [
            ActivateGateway, AssignTapePool, DescribeAvailabilityMonitorTest,
            DescribeBandwidthRateLimit, DescribeBandwidthRateLimitSchedule, DescribeCache,
            DescribeCacheReport, DescribeCachediSCSIVolumes, DescribeFileSystemAssociations,
            DescribeGatewayInformation, DescribeMaintenanceStartTime, DescribeNFSFileShares,
            DescribeSMBFileShares, DescribeSMBSettings, DescribeSnapshotSchedule,
            DescribeStorediSCSIVolumes, DescribeTapeRecoveryPoints, DescribeTapes,
            DescribeUploadBuffer, DescribeVTLDevices, DescribeWorkingStorage, ListLocalDisks,
            ListVolumeInitiators, ListVolumeRecoveryPoints, RefreshCache, ShutdownGateway,
        ],
        tags: [],
    },
    "supplychain" => {
        selectors: [
            GetBillOfMaterialsImportJob, GetDataIntegrationFlowExecution,
            ListDataIntegrationFlowExecutions,
        ],
        tags: [],
    },
    "support" => {
        selectors: [
            CompleteAttachmentUpload, DescribeAttachmentUploadStatus, DescribeCreateCaseOptions,
            DescribeSupportedLanguages, DescribeTrustedAdvisorCheckRefreshStatuses,
            DescribeTrustedAdvisorCheckResult, DescribeTrustedAdvisorCheckSummaries,
            DescribeTrustedAdvisorChecks, RefreshTrustedAdvisorCheck,
        ],
        tags: [],
    },
    "supportauthz" => {
        selectors: [GetAction, GetSupportPermit, ListActions],
        tags: [ListTagsForResource],
    },
    "synthetics" => {
        selectors: [GetGroup, ListAssociatedGroups, ListGroupResources],
        tags: [],
    },
}
