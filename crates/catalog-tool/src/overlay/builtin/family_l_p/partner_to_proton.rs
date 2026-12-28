use super::policy::{Id, Input, Resource};
use crate::classes::DenyReason;

const PINPOINT_RETIRED: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Amazon Pinpoint reached full shutdown on October 30, 2026; recommender configuration listing and retrieval are retired.";

services! {
    "partnercentral-account" {
        deny(DenyReason::Mutating) => [
            AcceptConnectionInvitation, AssociateAwsTrainingCertificationEmailDomain, CancelConnection,
            CancelConnectionInvitation, CancelProfileUpdateTask, CreateConnectionInvitation,
            CreatePartner, DisassociateAwsTrainingCertificationEmailDomain, PutAllianceLeadContact,
            PutProfileVisibility, RejectConnectionInvitation, SendEmailVerificationCode,
            StartProfileUpdateTask, StartQualificationsAssociationTask,
            StartQualificationsDisassociationTask, StartVerification, TagResource, UntagResource,
            UpdateConnectionPreferences,
        ],
        defer("Partner account listing requires a catalog selection whose accepted value set is not pinned by this model; profile/contact bodies are not infrastructure inventory.") => [
            GetAllianceLeadContact, GetConnection, GetConnectionInvitation, GetConnectionPreferences,
            GetPartner, GetProfileUpdateTask, GetProfileVisibility, GetQualificationsAssociationDetails,
            GetQualificationsAssociationTask, GetQualificationsDisassociationTask, GetVerification,
            ListConnectionInvitations, ListConnections, ListPartners, ListTagsForResource,
        ],
    }

    "partnercentral-benefits" {
        deny(DenyReason::Mutating) => [
            AmendBenefitApplication, AssociateBenefitApplicationResource, CancelBenefitApplication,
            CreateBenefitApplication, DisassociateBenefitApplicationResource, RecallBenefitApplication,
            SubmitBenefitApplication, TagResource, UntagResource, UpdateBenefitApplication,
        ],
        defer("Benefit listing requires catalog selection not enumerated by the pinned model; application details contain customer business content.") => [
            GetBenefit, GetBenefitAllocation, GetBenefitApplication, ListBenefitAllocations,
            ListBenefitApplications, ListBenefits, ListTagsForResource,
        ],
    }

    "partnercentral-channel" {
        deny(DenyReason::Mutating) => [
            AcceptChannelHandshake, CancelChannelHandshake, CancelChannelContract,
            CreateChannelHandshake, CreateChannelContract, CreateProgramManagementAccount,
            CreateRelationship, DeleteProgramManagementAccount, DeleteRelationship,
            RejectChannelHandshake, TagResource, UntagResource, UpdateProgramManagementAccount,
            UpdateRelationship,
        ],
        defer("Relationship listing requires catalog selection not enumerated by the pinned model; do not guess a production or sandbox catalog.") => [
            GetRelationship, ListChannelHandshakes, ListProgramManagementAccounts, ListRelationships,
            ListTagsForResource,
        ],
        defer("Channel-contract responses are secret-bearing and have no reviewed metadata-only inventory projection.") => [
            GetChannelContract, ListChannelContracts,
        ],
    }

    "partnercentral-revenue-measurement" {
        calls [
            Account ListRevenueAttributions("RevenueAttributionSummaries", Next,
                Arn["Arn", "Id", "Name"], fixed: &[Input::String("Catalog", "AWS")]),
            Account ListMarketplaceRevenueShares("MarketplaceRevenueShareSummaries", Id::Arn("Arn"), Next,
                &["Id", "Catalog", "CreatedDate", "LastModifiedDate"],
                fixed: &[Input::String("Catalog", "AWS")]),
        ]
        deny(DenyReason::Mutating) => [
            CreateMarketplaceRevenueShare, CreateMarketplaceRevenueShareAllocation,
            CreateRevenueAttribution, UpdateMarketplaceRevenueShare,
            StartRevenueAttributionAllocationsTask, TagResource, UntagResource,
            UpdateMarketplaceRevenueShareAllocation, UpdateRevenueAttribution,
        ],
        context("Catalog, ProductId") => [
            GetMarketplaceRevenueShare, ListMarketplaceRevenueShareAllocations,
        ],
        context("Catalog, ProductId, MarketplaceRevenueShareAllocationId") => [
            GetMarketplaceRevenueShareAllocation,
        ],
        context("Catalog, Identifier") => [GetRevenueAttribution],
        context("Catalog, RevenueAttributionIdentifier, RevenueAttributionAllocationId") => [
            GetRevenueAttributionAllocation,
        ],
        context("Catalog, RevenueAttributionIdentifier") => [
            GetRevenueAttributionAllocationsTask, ListRevenueAttributionAllocations,
        ],
        context("resourceArn") => [ListTagsForResource],
    }

    "partnercentral-selling" {
        calls [
            Account ListSolutions("SolutionSummaries", Next,
                Arn["Arn", "Id", "Name", "Status", "AwsMarketplaceSolutionArn"],
                fixed: &[Input::String("Catalog", "AWS")]),
            Account ListEngagements("EngagementSummaryList", Next, Arn["Arn", "Id"], fixed: &[Input::String("Catalog", "AWS")]),
        ]
        deny(DenyReason::Mutating) => [
            AcceptEngagementInvitation, AssignOpportunity, AssociateOpportunity, CreateCustomerAccount,
            CreateEngagement, CreateEngagementContext, CreateEngagementInvitation, CreateOpportunity,
            CreateResourceSnapshot, CreateResourceSnapshotJob, DeleteCustomerAccount,
            DeleteResourceSnapshotJob, DisassociateOpportunity, PutSellingSystemSettings,
            RejectEngagementInvitation, StartEngagementByAcceptingInvitationTask,
            StartEngagementFromOpportunityTask, StartOpportunityFromEngagementTask,
            StartProspectingFromEngagementTask, StartCustomerAccountBulkJob, StartOpportunityBulkJob,
            StartResourceSnapshotJob, StopResourceSnapshotJob, SubmitOpportunity, TagResource,
            UntagResource, UpdateEngagementContext, UpdateCustomerAccount, UpdateOpportunity,
        ],
        context("Catalog, RelatedOpportunityIdentifier") => [GetAwsOpportunitySummary],
        context("Catalog, Identifier") => [
            GetEngagement, GetEngagementInvitation, GetOpportunity, ListEngagementMembers,
        ],
        context("Catalog, TaskIdentifier") => [GetProspectingFromEngagementTask],
        context("Catalog, EngagementIdentifier, ResourceType, ResourceIdentifier, ResourceSnapshotTemplateIdentifier") => [
            GetResourceSnapshot,
        ],
        context("Catalog, ResourceSnapshotJobIdentifier") => [GetResourceSnapshotJob],
        context("Catalog") => [
            GetSellingSystemSettings, ListEngagementByAcceptingInvitationTasks,
            ListEngagementFromOpportunityTasks, ListEngagementResourceAssociations, ListOpportunities,
            ListOpportunityFromEngagementTasks, ListProspectingFromEngagementTasks,
            ListResourceSnapshotJobs,
        ],
        context("Catalog, ParticipantType") => [ListEngagementInvitations],
        context("Catalog, EngagementIdentifier") => [ListResourceSnapshots],
        context("ResourceArn") => [ListTagsForResource],
        defer("Customer-account or bulk-job data has no reviewed inventory identity and may contain sensitive partner information.") => [
            GetCustomerAccount, GetCustomerAccountBulkJob, GetCustomerAccountBulkJobReportUrl,
            GetCustomerAccountStatistics, GetOpportunityBulkJobReportUrl,
            ListCustomerAccountBulkJobResults, ListCustomerAccountBulkJobs, ListEngagementGroups,
            ListOpportunityBulkJobResults, ListOpportunityBulkJobs, SearchCustomerAccounts,
            SearchEngagements, SearchOpportunities,
        ],
    }

    "partnercentral-marketing" {
        deny(DenyReason::Mutating) => [
            BatchCreateCampaignAsset, CreateCampaign, CreateSocialConnectionAuthorizationUrl,
            DeactivateCampaignAsset, DeleteCampaign, DeleteCampaignAsset, DeleteSocialConnection,
            StartCampaignAssetActivationTask, StartCampaignAssetExportTask, TagResource, UntagResource,
            UpdateCampaign, UpdateCampaignAsset,
        ],
        defer("No reviewed campaign resource identity or safe inventory projection is available; campaign content and social connections may contain sensitive data.") => [
            GetCampaign, GetCampaignAsset, GetCampaignAssetActivationTask, GetCampaignAssetExportTask,
            GetCampaignTemplate, ListCampaignAssets, ListCampaigns, ListSocialConnections,
            ListTagsForResource, SearchCampaignTemplates,
        ],
    }

    "payment-cryptography-data" {
        deny(DenyReason::Paid) => [
            DecryptData, EncryptData, GenerateAs2805KekValidation, GenerateAuthRequestCryptogram,
            GenerateCardValidationData, GenerateMac, GenerateMacEmvPinChange, GeneratePinData,
            ReEncryptData, TranslateKeyMaterial, TranslatePinData, VerifyAuthRequestCryptogram,
            VerifyCardValidationData, VerifyMac, VerifyPinData,
        ],
    }

    "payment-cryptography" {
        calls [
            Region ListKeys("Keys", Next,
                Arn["KeyArn", "KeyState", "MultiRegionKeyType", "PrimaryRegion"]),
            Region ListAliases("Aliases", Next, Key["AliasName", "KeyArn"]),
            Region GetAlias("Alias", None, Key["AliasName", "KeyArn"], bindings: &[("AliasName", "ListAliases", "AliasName")]),
        ]
        deny(DenyReason::Mutating) => [
            AddKeyReplicationRegions, AssociateMpaTeam, CreateAlias, CreateKey, DeleteAlias, DeleteKey,
            DeleteResourcePolicy, DisableDefaultKeyReplicationRegions, DisassociateMpaTeam,
            EnableDefaultKeyReplicationRegions, ExportKey, ImportKey, PutResourcePolicy,
            RemoveKeyReplicationRegions, RestoreKey, StartKeyUsage, StopKeyUsage, TagResource,
            UntagResource, UpdateAlias,
        ],
        context("KeyIdentifier, SigningAlgorithm, CertificateSubject") => [GetCertificateSigningRequest],
        summary => [GetDefaultKeyReplicationRegions],
        context("KeyIdentifier") => [GetKey, GetPublicKeyCertificate],
        context("Action") => [GetMpaTeamAssociation],
        context("KeyMaterialType, SigningKeyAlgorithm") => [GetParametersForExport],
        context("KeyMaterialType, WrappingKeyAlgorithm") => [GetParametersForImport],
        context("ResourceArn") => [GetResourcePolicy, ListTagsForResource],
    }

    "pca-connector-ad" {
        calls [
            Region ListConnectors("Connectors", Next,
                Arn["Arn", "CertificateAuthorityArn", "DirectoryId", "Status"]),
            Region ListDirectoryRegistrations("DirectoryRegistrations", Next,
                Arn["Arn", "DirectoryId", "Status"]),
            Region ListTemplates("Templates", Next, Arn["Arn", "ConnectorArn", "Name", "Status"],
                bindings: &[("ConnectorArn", "ListConnectors", "Arn")]),
            Region ListTemplateGroupAccessControlEntries("AccessControlEntries", Id::Correlated(&["TemplateArn"], &["GroupSecurityIdentifier"]), Next,
                &["TemplateArn", "GroupSecurityIdentifier", "GroupDisplayName"],
                bindings: &[("TemplateArn", "ListTemplates", "Arn")]),
            Region ListServicePrincipalNames("ServicePrincipalNames", Id::Correlated(&["DirectoryRegistrationArn"], &["ConnectorArn"]), Next,
                &["DirectoryRegistrationArn", "ConnectorArn", "Status"],
                bindings: &[("DirectoryRegistrationArn", "ListDirectoryRegistrations", "Arn")]),
        ]
        deny(DenyReason::Mutating) => [
            CreateConnector, CreateDirectoryRegistration, CreateServicePrincipalName, CreateTemplate,
            CreateTemplateGroupAccessControlEntry, DeleteConnector, DeleteDirectoryRegistration,
            DeleteServicePrincipalName, DeleteTemplate, DeleteTemplateGroupAccessControlEntry,
            TagResource, UntagResource, UpdateTemplate, UpdateTemplateGroupAccessControlEntry,
        ],
        context("ConnectorArn") => [GetConnector],
        context("DirectoryRegistrationArn") => [GetDirectoryRegistration],
        context("DirectoryRegistrationArn, ConnectorArn") => [GetServicePrincipalName],
        context("TemplateArn") => [GetTemplate],
        context("TemplateArn, GroupSecurityIdentifier") => [GetTemplateGroupAccessControlEntry],
        context("ResourceArn") => [ListTagsForResource],
    }

    "payments" {
        calls [
            Account ListPaymentInstruments("paymentInstrumentSummaries", Id::Arn("arn"), LowerNext,
            &["id", "paymentMethod", "status", "createdAt", "updatedAt"]),
        ]
        defer("Financial records, account balances, and payment instrument details require a reviewed sensitive-data projection before inventory persistence.") => [
            BatchGetFinancialRecord, GetAccountBalance, GetFinancialRecord, GetPaymentInstrument,
            ListFinancialRecords,
        ],
    }

    "pca-connector-scep" {
        calls [
            Region ListConnectors("Connectors", Next,
                Arn["Arn", "CertificateAuthorityArn", "Type", "Status"]),
            Region ListChallengeMetadata("Challenges", Next, Arn["Arn", "ConnectorArn"], bindings: &[("ConnectorArn", "ListConnectors", "Arn")]),
        ]
        deny(DenyReason::Mutating) => [
            CreateChallenge, CreateConnector, DeleteChallenge, DeleteConnector, TagResource,
            UntagResource,
        ],
        context("ChallengeArn") => [GetChallengeMetadata],
        deny(DenyReason::Secret) => [GetChallengePassword],
        context("ConnectorArn") => [GetConnector],
        context("ResourceArn") => [ListTagsForResource],
    }

    "pcs" {
        calls [
            Region ListClusters("clusters", LowerNext, Arn["arn", "name", "id", "status"]),
            Region ListComputeNodeGroups("computeNodeGroups", LowerNext,
                Arn["arn", "name", "id", "clusterId", "status"],
                bindings: &[("clusterIdentifier", "ListClusters", "id")]),
            Region ListQueues("queues", LowerNext, Arn["arn", "name", "id", "clusterId", "status"],
                bindings: &[("clusterIdentifier", "ListClusters", "id")]),
        ]
        deny(DenyReason::Mutating) => [
            CreateCluster, CreateComputeNodeGroup, CreateQueue, DeleteCluster, DeleteComputeNodeGroup,
            DeleteQueue, RegisterComputeNodeGroupInstance, TagResource, UntagResource, UpdateCluster,
            UpdateComputeNodeGroup, UpdateQueue,
        ],
        context("clusterIdentifier") => [GetCluster],
        context("clusterIdentifier, computeNodeGroupIdentifier") => [GetComputeNodeGroup],
        context("clusterIdentifier, queueIdentifier") => [GetQueue],
        context("resourceArn") => [ListTagsForResource],
    }

    "personalize-events" {
        deny(DenyReason::Mutating) => [PutActionInteractions, PutActions, PutEvents, PutItems, PutUsers],
    }

    "personalize-runtime" {
        deny(DenyReason::Paid) => [GetActionRecommendations, GetPersonalizedRanking, GetRecommendations],
    }

    "personalize" {
        calls [
            Region ListCampaigns("campaigns", LowerNext, Arn["campaignArn", "name", "status"]),
            Region ListDatasetGroups("datasetGroups", LowerNext,
                Arn["datasetGroupArn", "name", "status"]),
            Region ListDatasets("datasets", LowerNext,
                Arn["datasetArn", "name", "datasetType", "status"],
                bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")]),
            Region ListEventTrackers("eventTrackers", LowerNext,
                Arn["eventTrackerArn", "name", "status"],
                bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")]),
            Region ListFilters("Filters", LowerNext,
                Arn["filterArn", "name", "datasetGroupArn", "status"],
                bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")]),
            Region ListRecommenders("recommenders", LowerNext,
                Arn["recommenderArn", "name", "datasetGroupArn", "recipeArn", "status"]),
            Region ListSchemas("schemas", LowerNext, Arn["schemaArn", "name"]),
            Region ListSolutions("solutions", LowerNext,
                Arn["solutionArn", "name", "status", "recipeArn"]),
            Region ListSolutionVersions("solutionVersions", LowerNext,
                Arn["solutionVersionArn", "status", "trainingMode", "trainingType"]),
            Region ListMetricAttributions("metricAttributions", LowerNext,
                Arn["metricAttributionArn", "name", "status"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateBatchInferenceJob, CreateBatchSegmentJob, CreateCampaign, CreateDataDeletionJob,
            CreateDataset, CreateDatasetExportJob, CreateDatasetGroup, CreateDatasetImportJob,
            CreateEventTracker, CreateFilter, CreateMetricAttribution, CreateRecommender, CreateSchema,
            CreateSolution, CreateSolutionVersion, DeleteCampaign, DeleteDataset, DeleteDatasetGroup,
            DeleteEventTracker, DeleteFilter, DeleteMetricAttribution, DeleteRecommender, DeleteSchema,
            DeleteSolution, StartRecommender, StopRecommender, StopSolutionVersionCreation, TagResource,
            UntagResource, UpdateCampaign, UpdateDataset, UpdateMetricAttribution, UpdateRecommender,
            UpdateSolution,
        ],
        context("algorithmArn") => [DescribeAlgorithm],
        context("batchInferenceJobArn") => [DescribeBatchInferenceJob],
        context("batchSegmentJobArn") => [DescribeBatchSegmentJob],
        context("campaignArn") => [DescribeCampaign],
        context("dataDeletionJobArn") => [DescribeDataDeletionJob],
        context("datasetArn") => [DescribeDataset],
        context("datasetExportJobArn") => [DescribeDatasetExportJob],
        context("datasetGroupArn") => [DescribeDatasetGroup],
        context("datasetImportJobArn") => [DescribeDatasetImportJob],
        context("eventTrackerArn") => [DescribeEventTracker],
        context("featureTransformationArn") => [DescribeFeatureTransformation],
        context("filterArn") => [DescribeFilter],
        context("metricAttributionArn") => [DescribeMetricAttribution],
        context("recipeArn") => [DescribeRecipe],
        context("recommenderArn") => [DescribeRecommender],
        deny(DenyReason::Content) => [DescribeSchema],
        context("solutionArn") => [DescribeSolution],
        context("solutionVersionArn") => [DescribeSolutionVersion, GetSolutionMetrics],
        summary => [
            ListBatchInferenceJobs, ListBatchSegmentJobs, ListDataDeletionJobs, ListDatasetExportJobs,
            ListDatasetImportJobs, ListMetricAttributionMetrics, ListRecipes,
        ],
        context("resourceArn") => [ListTagsForResource],
    }

    "pi" {
        deny(DenyReason::Mutating) => [
            CreatePerformanceAnalysisReport, DeletePerformanceAnalysisReport, TagResource,
            UntagResource,
        ],
        deny(DenyReason::Content) => [
            DescribeDimensionKeys, GetDimensionKeyDetails, GetPerformanceAnalysisReport,
            GetResourceMetrics,
        ],
        defer("Performance Insights reads SQL/dimension values and metrics for an externally supplied database identifier; it is not infrastructure discovery.") => [
            GetResourceMetadata, ListAvailableResourceDimensions, ListAvailableResourceMetrics,
            ListPerformanceAnalysisReportRecommendations, ListPerformanceAnalysisReports,
            ListTagsForResource,
        ],
    }

    "pinpoint-email" {
        calls [
            Region ListConfigurationSets("ConfigurationSets", Next, Key["$"]),
            Region ListDedicatedIpPools("DedicatedIpPools", Next, Key["$"]),
            Region ListEmailIdentities("EmailIdentities", Next,
                Key["IdentityName", "IdentityType"]),
            Region GetConfigurationSet("$", None, Key["ConfigurationSetName"], tags: "Tags",
                bindings: &[("ConfigurationSetName", "ListConfigurationSets", "$")]),
        ]
        deny(DenyReason::Mutating) => [
            CreateConfigurationSet, CreateConfigurationSetEventDestination, CreateDedicatedIpPool,
            CreateDeliverabilityTestReport, CreateEmailIdentity, DeleteConfigurationSet,
            DeleteConfigurationSetEventDestination, DeleteDedicatedIpPool, DeleteEmailIdentity,
            PutAccountDedicatedIpWarmupAttributes, PutAccountSendingAttributes,
            PutConfigurationSetDeliveryOptions, PutConfigurationSetReputationOptions,
            PutConfigurationSetSendingOptions, PutConfigurationSetTrackingOptions, PutDedicatedIpInPool,
            PutDedicatedIpWarmupAttributes, PutDeliverabilityDashboardOption,
            PutEmailIdentityDkimAttributes, PutEmailIdentityFeedbackAttributes,
            PutEmailIdentityMailFromAttributes, SendEmail, TagResource, UntagResource,
            UpdateConfigurationSetEventDestination,
        ],
        summary => [
            GetAccount, GetDedicatedIps, GetDeliverabilityDashboardOptions,
            ListDeliverabilityTestReports,
        ],
        context("BlacklistItemNames") => [GetBlacklistReports],
        context("ConfigurationSetName") => [GetConfigurationSetEventDestinations],
        context("Ip") => [GetDedicatedIp],
        context("ReportId") => [GetDeliverabilityTestReport],
        context("CampaignId") => [GetDomainDeliverabilityCampaign],
        context("Domain, StartDate, EndDate") => [GetDomainStatisticsReport],
        context("EmailIdentity") => [GetEmailIdentity],
        context("StartDate, EndDate, SubscribedDomain") => [ListDomainDeliverabilityCampaigns],
        context("ResourceArn") => [ListTagsForResource],
    }

    "pinpoint-sms-voice-v2" {
        calls [
            Region DescribeConfigurationSets("ConfigurationSets", Next, Arn[
                "ConfigurationSetArn", "ConfigurationSetName", "DefaultMessageType",
                "DefaultSenderId", "ProtectConfigurationId",
            ]),
            Region DescribeNotifyConfigurations("NotifyConfigurations", Next, Arn[
                "NotifyConfigurationArn", "NotifyConfigurationId", "DisplayName", "UseCase",
                "Status", "PoolId",
            ]),
            Region DescribeOptOutLists("OptOutLists", Next,
                Arn["OptOutListArn", "OptOutListName"], fixed: &[Input::String("Owner", "SELF")]),
            Region DescribePhoneNumbers("PhoneNumbers", Next, Arn[
                "PhoneNumberArn", "PhoneNumberId", "Status", "MessageType", "NumberType",
                "TwoWayChannelArn", "OptOutListName", "PoolId", "RegistrationId",
            ], fixed: &[Input::String("Owner", "SELF")], exclude: &["PhoneNumbers.PhoneNumber"]),
            Region DescribePools("Pools", Next, Arn[
                "PoolArn", "PoolId", "Status", "MessageType", "TwoWayChannelArn", "OptOutListName",
            ],
                fixed: &[Input::String("Owner", "SELF")]),
            Region DescribeProtectConfigurations("ProtectConfigurations", Next,
                Arn["ProtectConfigurationArn", "ProtectConfigurationId"]),
            Region DescribeRcsAgents("RcsAgents", Next,
                Arn["RcsAgentArn", "RcsAgentId", "Status", "PoolId", "OptOutListName"],
                fixed: &[Input::String("Owner", "SELF")]),
            Region DescribeRegistrations("Registrations", Next,
                Arn["RegistrationArn", "RegistrationId", "RegistrationType", "RegistrationStatus"]),
            Region DescribeSenderIds("SenderIds", Next, Arn[
                "SenderIdArn", "SenderId", "RegistrationId",
            ], fixed: &[Input::String("Owner", "SELF")]),
            Region DescribeVerifiedDestinationNumbers("VerifiedDestinationNumbers", Next, Arn[
                "VerifiedDestinationNumberArn", "VerifiedDestinationNumberId", "Status",
                "RcsAgentId",
            ],
                exclude: &["VerifiedDestinationNumbers.DestinationPhoneNumber"]),
        ]
        deny(DenyReason::Mutating) => [
            AssociateOriginationIdentity, AssociateProtectConfiguration, CreateConfigurationSet,
            CreateEventDestination, CreateNotifyConfiguration, CreateOptOutList, CreatePool,
            CreateProtectConfiguration, CreateRcsAgent, CreateRegistration,
            CreateRegistrationAssociation, CreateRegistrationAttachment, CreateRegistrationVersion,
            CreateVerifiedDestinationNumber, DeleteAccountDefaultProtectConfiguration,
            DeleteConfigurationSet, DeleteDefaultMessageType, DeleteDefaultSenderId,
            DeleteEventDestination, DeleteKeyword, DeleteMediaMessageSpendLimitOverride,
            DeleteNotifyConfiguration, DeleteNotifyMessageSpendLimitOverride, DeleteOptOutList,
            DeleteOptedOutNumber, DeletePool, DeleteProtectConfiguration,
            DeleteProtectConfigurationRuleSetNumberOverride, DeleteRcsAgent,
            DeleteRcsMessageSpendLimitOverride, DeleteRegistration, DeleteRegistrationAttachment,
            DeleteRegistrationFieldValue, DeleteResourcePolicy, DeleteTextMessageSpendLimitOverride,
            DeleteVerifiedDestinationNumber, DeleteVoiceMessageSpendLimitOverride,
            DisassociateOriginationIdentity, DisassociateProtectConfiguration,
            DiscardRegistrationVersion, PutKeyword, PutMessageFeedback, PutOptedOutNumber,
            PutProtectConfigurationRuleSetNumberOverride, PutRegistrationFieldValue, PutResourcePolicy,
            ReleasePhoneNumber, ReleaseSenderId, RequestPhoneNumber, RequestSenderId,
            SendDestinationNumberVerificationCode, SendMediaMessage, SendNotifyTextMessage,
            SendNotifyVoiceMessage, SendRcsMessage, SendTextMessage, SendVoiceMessage,
            SetAccountDefaultProtectConfiguration, SetDefaultMessageFeedbackEnabled,
            SetDefaultMessageType, SetDefaultSenderId, SetMediaMessageSpendLimitOverride,
            SetNotifyMessageSpendLimitOverride, SetRcsMessageSpendLimitOverride,
            SetTextMessageSpendLimitOverride, SetVoiceMessageSpendLimitOverride,
            SubmitRegistrationVersion, TagResource, UntagResource, UpdateEventDestination,
            UpdateNotifyConfiguration, UpdatePhoneNumber, UpdatePool, UpdateProtectConfiguration,
            UpdateProtectConfigurationCountryRuleSet, UpdateRcsAgent, UpdateSenderId,
        ],
        deny(DenyReason::Paid) => [CarrierLookup],
        summary => [
            DescribeAccountAttributes, DescribeAccountLimits, DescribeNotifyTemplates,
            DescribeRegistrationAttachments, DescribeRegistrationTypeDefinitions, DescribeSpendLimits,
            ListNotifyCountries,
        ],
        context("OriginationIdentity") => [DescribeKeywords],
        context("OptOutListName") => [DescribeOptedOutNumbers],
        context("RcsAgentId") => [DescribeRcsAgentCountryLaunchStatus],
        context("RegistrationType") => [
            DescribeRegistrationFieldDefinitions, DescribeRegistrationSectionDefinitions,
        ],
        context("RegistrationId") => [
            DescribeRegistrationFieldValues, DescribeRegistrationVersions, ListRegistrationAssociations,
        ],
        context("ProtectConfigurationId, NumberCapability") => [GetProtectConfigurationCountryRuleSet],
        context("ResourceArn") => [GetResourcePolicy, ListTagsForResource],
        context("IsoCountryCode, NumberCapabilities, NumberType") => [ListAvailablePhoneNumbers],
        context("PoolId") => [ListPoolOriginationIdentities],
        context("ProtectConfigurationId") => [ListProtectConfigurationRuleSetNumberOverrides],
        context("VerifiedDestinationNumberId, VerificationCode") => [VerifyDestinationNumber],
    }

    "pinpoint-sms-voice" {
        calls [
            Region ListConfigurationSets("ConfigurationSets", Next, Key["$"]),
        ]
        deny(DenyReason::Mutating) => [
            CreateConfigurationSet, CreateConfigurationSetEventDestination, DeleteConfigurationSet,
            DeleteConfigurationSetEventDestination, SendVoiceMessage,
            UpdateConfigurationSetEventDestination,
        ],
        context("ConfigurationSetName") => [GetConfigurationSetEventDestinations],
    }

    "pinpoint" {
        calls [
            Region GetApps("ApplicationsResponse.Item", ("Token", "ApplicationsResponse.NextToken"),
                Arn["Arn", "Id", "Name"], tags: "tags"),
            Region GetApp("ApplicationResponse", None, Arn["Arn", "Id", "Name"], tags: "tags", bindings: &[("ApplicationId", "GetApps", "Id")]),
        ]
        deny(DenyReason::Mutating) => [
            CreateApp, CreateCampaign, CreateEmailTemplate, CreateExportJob, CreateImportJob,
            CreateInAppTemplate, CreateJourney, CreatePushTemplate, CreateRecommenderConfiguration,
            CreateSegment, CreateSmsTemplate, CreateVoiceTemplate, DeleteAdmChannel, DeleteApnsChannel,
            DeleteApnsSandboxChannel, DeleteApnsVoipChannel, DeleteApnsVoipSandboxChannel, DeleteApp,
            DeleteBaiduChannel, DeleteCampaign, DeleteEmailChannel, DeleteEmailTemplate, DeleteEndpoint,
            DeleteEventStream, DeleteGcmChannel, DeleteInAppTemplate, DeleteJourney, DeletePushTemplate,
            DeleteRecommenderConfiguration, DeleteSegment, DeleteSmsChannel, DeleteSmsTemplate,
            DeleteUserEndpoints, DeleteVoiceChannel, DeleteVoiceTemplate, PutEventStream, PutEvents,
            RemoveAttributes, SendMessages, SendOTPMessage, SendUsersMessages, TagResource,
            UntagResource, UpdateAdmChannel, UpdateApnsChannel, UpdateApnsSandboxChannel,
            UpdateApnsVoipChannel, UpdateApnsVoipSandboxChannel, UpdateApplicationSettings,
            UpdateBaiduChannel, UpdateCampaign, UpdateEmailChannel, UpdateEmailTemplate, UpdateEndpoint,
            UpdateEndpointsBatch, UpdateGcmChannel, UpdateInAppTemplate, UpdateJourney,
            UpdateJourneyState, UpdatePushTemplate, UpdateRecommenderConfiguration, UpdateSegment,
            UpdateSmsChannel, UpdateSmsTemplate, UpdateTemplateActiveVersion, UpdateVoiceChannel,
            UpdateVoiceTemplate,
        ],
        deny(DenyReason::Secret) => [
            GetAdmChannel, GetApnsChannel, GetApnsSandboxChannel, GetApnsVoipChannel,
            GetApnsVoipSandboxChannel, GetBaiduChannel, GetGcmChannel,
        ],
        context("ApplicationId") => [
            GetApplicationSettings, GetCampaigns, GetChannels, GetEmailChannel, GetEventStream,
            GetExportJobs, GetImportJobs, GetSegments, GetSmsChannel, GetVoiceChannel, ListJourneys,
        ],
        context("ApplicationId, KpiName") => [GetApplicationDateRangeKpi],
        context("ApplicationId, CampaignId") => [GetCampaign, GetCampaignActivities, GetCampaignVersions],
        context("ApplicationId, CampaignId, KpiName") => [GetCampaignDateRangeKpi],
        context("ApplicationId, CampaignId, Version") => [GetCampaignVersion],
        deny(DenyReason::Content) => [
            GetEmailTemplate, GetEndpoint, GetInAppMessages, GetInAppTemplate, GetPushTemplate,
            GetSmsTemplate, GetUserEndpoints, GetVoiceTemplate, ListTemplates,
        ],
        context("ApplicationId, JobId") => [GetExportJob, GetImportJob],
        context("ApplicationId, JourneyId") => [GetJourney, GetJourneyExecutionMetrics, GetJourneyRuns],
        context("ApplicationId, JourneyId, KpiName") => [GetJourneyDateRangeKpi],
        context("ApplicationId, JourneyActivityId, JourneyId") => [GetJourneyExecutionActivityMetrics],
        context("ApplicationId, JourneyActivityId, JourneyId, RunId") => [
            GetJourneyRunExecutionActivityMetrics,
        ],
        context("ApplicationId, JourneyId, RunId") => [GetJourneyRunExecutionMetrics],
        context("ApplicationId, SegmentId") => [
            GetSegment, GetSegmentExportJobs, GetSegmentImportJobs, GetSegmentVersions,
        ],
        context("ApplicationId, SegmentId, Version") => [GetSegmentVersion],
        context("ResourceArn") => [ListTagsForResource],
        context("TemplateName, TemplateType") => [ListTemplateVersions],
        context("NumberValidateRequest") => [PhoneNumberValidate],
        context("ApplicationId, VerifyOTPMessageRequestParameters") => [VerifyOTPMessage],
        defer(PINPOINT_RETIRED) => [GetRecommenderConfiguration, GetRecommenderConfigurations],
    }

    "pipes" {
        calls [
            Region ListPipes("Pipes", Next, Arn["Arn", "Name", "DesiredState", "CurrentState"]),
        ]
        deny(DenyReason::Mutating) => [
            CreatePipe, DeletePipe, StartPipe, StopPipe, TagResource, UntagResource, UpdatePipe,
        ],
        context("Name") => [DescribePipe],
        context("resourceArn") => [ListTagsForResource],
    }

    "polly" {
        calls [
            Region ListLexicons("Lexicons", Next, Arn["Attributes.LexiconArn", "Name", "Name"]),
        ]
        deny(DenyReason::Mutating) => [
            DeleteLexicon, CreateVoice, DeleteVoice, PutLexicon, StartSpeechSynthesisStream,
            TagResource, UntagResource,
        ],
        deny(DenyReason::ReferenceData) => [DescribeVoices],
        deny(DenyReason::Content) => [GetLexicon],
        context("TaskId") => [GetSpeechSynthesisTask],
        summary => [ListSpeechSynthesisTasks],
        context("ResourceArn") => [ListTagsForResource],
        deny(DenyReason::Paid) => [StartSpeechSynthesisTask, SynthesizeSpeech],
        defer("Voice response contains secret-bearing member data and is not approved for inventory persistence.") => [
            GetVoice,
        ],
    }

    "pricing-plan-manager" {
        calls [
            Account ListSubscriptions("subscriptionSummaries", LowerNext, Arn["arn", "status"]),
        ]
        context("arn, ifMatch") => [ApprovePaidSubscription],
        deny(DenyReason::Mutating) => [
            AssociateResourcesToSubscription, CancelSubscription, CancelSubscriptionChange,
            CreateSubscription, DisassociateResourcesFromSubscription, UpdateSubscription,
        ],
        context("arn") => [GetSubscription],
    }

    "pricing" {
        deny(DenyReason::ReferenceData) => [
            DescribeServices, GetAttributeValues, GetPriceListFileUrl, GetProducts, ListPriceLists,
        ],
    }

    proton {}
}
