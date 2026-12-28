use super::construction::{Input, arn, key};

policies! {
    "qapps" {
        selectors [
            DescribeQAppPermissions, GetLibraryItem, GetQApp, GetQAppSession,
            GetQAppSessionMetadata, ListCategories, ListLibraryItems, ListQAppSessionData,
            ListQApps, PredictQApp,
        ];
        tags [ListTagsForResource];
        rules {
            deny Mutating => [
                AssociateLibraryItemReview, AssociateQAppWithUser, BatchCreateCategory,
                BatchDeleteCategory, BatchUpdateCategory, CreateLibraryItem, CreatePresignedUrl,
                CreateQApp, DeleteLibraryItem, DeleteQApp, DisassociateLibraryItemReview,
                DisassociateQAppFromUser, ExportQAppSessionData, ImportDocument, StartQAppSession,
                StopQAppSession, TagResource, UntagResource, UpdateLibraryItem,
                UpdateLibraryItemMetadata, UpdateQApp, UpdateQAppPermissions, UpdateQAppSession,
                UpdateQAppSessionMetadata,
            ];
        }
    }

    "qbusiness" {
        calls [
            key("ListApplications", "applications", &["applicationId"]).lower(),
        ];
        selectors [
            CheckDocumentAccess, GetApplication, GetChatControlsConfiguration,
            GetChatResponseConfiguration, GetDataAccessor, GetDataSource, GetGroup, GetIndex,
            GetPlugin, GetPolicy, GetUser, GetWebExperience, ListAttachments,
            ListChatResponseConfigurations, ListConversations, ListDataAccessors,
            ListDataSourceSyncJobs, ListMessages, ListPluginActions, ListPluginTypeActions,
            ListSubscriptions,
        ];
        tags [ListTagsForResource];
        rules {
            defer GetRetriever => "Required selectors applicationId, retrieverId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members applicationId, retrieverId, retrieverArn, type, status, displayName, configuration, roleArn, createdAt, updatedAt. Pinned purpose: Gets information about an existing retriever used by an Amazon Q Business application.";
            defer ListDocuments => "Required selectors applicationId, indexId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members documentDetailList, nextToken. Pinned purpose: A list of documents attached to an index.";
            defer ListGroups => "Required selectors applicationId, indexId, updatedEarlierThan are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members nextToken, items. Pinned purpose: Provides a list of groups that are mapped to users.";
            deny Mutating => [
                AssociatePermission, BatchDeleteDocument, BatchPutDocument, CancelSubscription, Chat,
                ChatSync, CreateAnonymousWebExperienceUrl, CreateApplication,
                CreateChatResponseConfiguration, CreateDataAccessor, CreateDataSource, CreateIndex,
                CreatePlugin, CreateRetriever, CreateSubscription, CreateUser, CreateWebExperience,
                DeleteApplication, DeleteAttachment, DeleteChatControlsConfiguration,
                DeleteChatResponseConfiguration, DeleteConversation, DeleteDataAccessor,
                DeleteDataSource, DeleteGroup, DeleteIndex, DeletePlugin, DeleteRetriever, DeleteUser,
                DeleteWebExperience, DisassociatePermission,
            ];
            deny Content => [GetDocumentContent, GetMedia];
            deny ReferenceData => [ListPluginTypeMetadata];
            deny Mutating => [
                PutFeedback, PutGroup, StartDataSourceSyncJob, StopDataSourceSyncJob, TagResource,
                UntagResource, UpdateApplication, UpdateChatControlsConfiguration,
                UpdateChatResponseConfiguration, UpdateDataAccessor, UpdateDataSource, UpdateIndex,
                UpdatePlugin, UpdateRetriever, UpdateSubscription, UpdateUser, UpdateWebExperience,
            ];
            deny Content => [SearchRelevantContent];
        }
    }

    "qconnect" {
        calls [
            arn("ListAssistants", "assistantSummaries", "assistantArn")
                .lower()
                .tags("tags")
                .query(&["assistantId"]),
            arn("ListKnowledgeBases", "knowledgeBaseSummaries", "knowledgeBaseArn")
                .lower()
                .tags("tags"),
            arn("ListAssistantAssociations", "assistantAssociationSummaries",
                "assistantAssociationArn")
                .lower()
                .input(&[Input::Parent("assistantId", "ListAssistants", "assistantId")])
                .tags("tags")
                .query(&["assistantArn",
                    "associationData.knowledgeBaseAssociation.knowledgeBaseArn"]),
        ];
        selectors [
            ActivateMessageTemplate, DeactivateMessageTemplate, GetAIAgent, GetAIGuardrail,
            GetAIPrompt, GetAssistant, GetAssistantAssociation, GetImportJob, GetKnowledgeBase,
            GetNextMessage, GetQuickResponse, GetRecommendations, GetSession, ListAIAgentVersions,
            ListAIAgents, ListAIGuardrailVersions, ListAIGuardrails, ListContentAssociations,
            ListContents, ListImportJobs, ListMessageTemplateVersions, ListMessageTemplates,
            ListMessages, ListModels, ListQuickResponses, ListSpans, QueryAssistant,
            RenderMessageTemplate, SearchContent, SearchMessageTemplates, SearchQuickResponses,
            SearchSessions,
        ];
        rules {
            deny Mutating => [
                CreateAIAgent, CreateAIAgentVersion, CreateAIGuardrail, CreateAIGuardrailVersion,
                CreateAIPrompt, CreateAIPromptVersion, CreateAssistant, CreateAssistantAssociation,
                CreateContent, CreateContentAssociation, CreateKnowledgeBase, CreateMessageTemplate,
                CreateMessageTemplateAttachment, CreateMessageTemplateVersion, CreateQuickResponse,
                CreateSession, DeleteAIAgent, DeleteAIAgentVersion, DeleteAIGuardrail,
                DeleteAIGuardrailVersion, DeleteAIPrompt, DeleteAIPromptVersion, DeleteAssistant,
                DeleteAssistantAssociation, DeleteContent, DeleteContentAssociation, DeleteImportJob,
                DeleteKnowledgeBase, DeleteMessageTemplate, DeleteMessageTemplateAttachment,
                DeleteQuickResponse,
            ];
            deny Content => [GetContent, GetContentAssociation, GetContentSummary, GetMessageTemplate];
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for the specified resource.";
            deny Mutating => [
                NotifyRecommendationsReceived, PutFeedback, RegisterAssistantReplicaKey,
                RegisterKnowledgeBaseReplicaKey, RemoveAssistantAIAgent, RemoveKnowledgeBaseTemplateUri,
                SendMessage, StartContentUpload, StartImportJob, TagResource, UntagResource,
                UpdateAIAgent, UpdateAIGuardrail, UpdateAIPrompt, UpdateAssistantAIAgent, UpdateContent,
                UpdateKnowledgeBaseTemplateUri, UpdateMessageTemplate, UpdateMessageTemplateMetadata,
                UpdateQuickResponse, UpdateSession, UpdateSessionData,
            ];
            deny Content => [Retrieve];
        }
    }

    "quicksight" {
        calls [
            arn("ListAnalyses", "AnalysisSummaryList", "Arn")
                .input(&[Input::Account("AwsAccountId")]),
            arn("ListDashboards", "DashboardSummaryList", "Arn")
                .input(&[Input::Account("AwsAccountId")]),
            arn("ListDataSets", "DataSetSummaries", "Arn")
                .input(&[Input::Account("AwsAccountId")])
                .query(&["DataSetId"]),
            arn("ListDataSources", "DataSources", "Arn").input(&[Input::Account("AwsAccountId")]),
            arn("ListFolders", "FolderSummaryList", "Arn").input(&[Input::Account("AwsAccountId")]),
            arn("ListThemes", "ThemeSummaryList", "Arn")
                .input(&[Input::Account("AwsAccountId"), Input::String("Type", "CUSTOM")]),
            arn("ListNamespaces", "Namespaces", "Arn")
                .input(&[Input::Account("AwsAccountId")])
                .query(&["Name"]),
            arn("ListVPCConnections", "VPCConnectionSummaries", "Arn")
                .input(&[Input::Account("AwsAccountId")]),
            arn("ListCustomPermissions", "CustomPermissionsList", "Arn")
                .input(&[Input::Account("AwsAccountId")]),
            arn("ListApprovalPolicies", "Policies", "PolicyArn"),
        ];
        selectors [
            DescribeAccountCustomPermission, DescribeAccountCustomization, DescribeAccountSettings,
            DescribeAccountSubscription, DescribeActionConnector,
            DescribeActionConnectorPermissions, DescribeAgent, DescribeAgentPermissions,
            DescribeAnalysis, DescribeAnalysisDefinition, DescribeAnalysisPermissions, DescribeApp,
            DescribeAppPermissions, DescribeApprovalPolicy, DescribeAssetBundleExportJob,
            DescribeAutomationJob, DescribeBrand, DescribeBrandAssignment,
            DescribeBrandPublishedVersion, DescribeCustomPermissions, DescribeDashboard,
            DescribeDashboardDefinition, DescribeDashboardPermissions, DescribeDashboardSnapshotJob,
            DescribeDashboardSnapshotJobResult, DescribeDashboardsQAConfiguration, DescribeDataSet,
            DescribeDataSetPermissions, DescribeDataSetRefreshProperties, DescribeDataSource,
            DescribeDataSourcePermissions, DescribeDefaultQBusinessApplication, DescribeDlpSetting,
            DescribeFlow, DescribeFolder, DescribeFolderPermissions,
            DescribeFolderResolvedPermissions, DescribeGroup, DescribeGroupMembership,
            DescribeIAMPolicyAssignment, DescribeIngestion, DescribeIpRestriction,
            DescribeKeyRegistration, DescribeKnowledgeBase, DescribeKnowledgeBasePermissions,
            DescribeLimitsProfile, DescribeNamespace, DescribeOAuthClientApplication,
            DescribeQPersonalizationConfiguration, DescribeQuickSightQSearchConfiguration,
            DescribeRefreshSchedule, DescribeResourcePermissions, DescribeRoleCustomPermission,
            DescribeSelfUpgradeConfiguration, DescribeSpace, DescribeSpacePermissions,
            DescribeTemplate, DescribeTemplateAlias, DescribeTemplateDefinition,
            DescribeTemplatePermissions, DescribeTheme, DescribeThemeAlias,
            DescribeThemePermissions, DescribeTopic, DescribeTopicPermissions,
            DescribeTopicPermissionsV2, DescribeTopicRefresh, DescribeTopicV2, DescribeUser,
            DescribeVPCConnection, GetFlowMetadata, GetFlowPermissions, GetIdentityContext,
            ListAssetBundleExportJobs, ListAssetBundleImportJobs, ListDashboardVersions,
            ListFolderMembers, ListFoldersForResource, ListGroupMemberships,
            ListIAMPolicyAssignments, ListIAMPolicyAssignmentsForUser,
            ListIdentityPropagationConfigs, ListIngestions, ListKnowledgeBases, ListRoleMemberships,
            ListSelfUpgrades, ListSpaceResources, ListTemplateAliases, ListTemplateVersions,
            ListThemeAliases, ListThemeVersions, ListTopicRefreshSchedules,
            ListTopicReviewedAnswers, ListUserGroups, ListUsers, ListUsersIndexCapacity,
            PredictQAResults, SearchActionConnectors, SearchAgents, SearchAnalyses, SearchApps,
            SearchDashboards, SearchDataSets, SearchDataSources, SearchFlows, SearchFolders,
            SearchGroups, SearchKnowledgeBases, SearchSpaces, SearchTopics, SearchTopicsV2,
        ];
        rules {
            defer BatchDescribeUserLimits => "Required selectors accountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members userLimits, errors. Pinned purpose: Describes the effective resource limits for one or more Amazon Quick Sight users, including the limits that apply to each user based on their profile assignments.";
            deny Mutating => [
                BatchCreateTopicReviewedAnswer, BatchDeleteKnowledgeBase,
                BatchDeleteTopicReviewedAnswer, CancelIngestion, CreateAccountCustomization,
                CreateAccountSubscription, CreateActionConnector, CreateAgent, CreateAnalysis,
                CreateApprovalPolicy, CreateBrand, CreateCustomPermissions, CreateDashboard,
                CreateDataSet, CreateDataSource, CreateDlpSetting, CreateFlow, CreateFolder,
                CreateFolderMembership, CreateGroup, CreateGroupMembership, CreateIAMPolicyAssignment,
                CreateIngestion, CreateKnowledgeBase, CreateLimitsProfile, CreateNamespace,
                CreateOAuthClientApplication, CreateRefreshSchedule, CreateRoleMembership, CreateSpace,
                CreateTemplate, CreateTemplateAlias, CreateTheme, CreateThemeAlias, CreateTopic,
                CreateTopicRefreshSchedule, CreateTopicV2, CreateVPCConnection,
                DeleteAccountCustomPermission, DeleteAccountCustomization, DeleteAccountSubscription,
                DeleteActionConnector, DeleteAgent, DeleteAnalysis, DeleteApp, DeleteApprovalPolicy,
                DeleteBrand, DeleteBrandAssignment, DeleteCustomPermissions, DeleteDashboard,
                DeleteDataSet, DeleteDataSetRefreshProperties, DeleteDataSource,
                DeleteDefaultQBusinessApplication, DeleteDlpSetting, DeleteFlow, DeleteFolder,
                DeleteFolderMembership, DeleteGroup, DeleteGroupMembership, DeleteIAMPolicyAssignment,
                DeleteIdentityPropagationConfig, DeleteKnowledgeBase, DeleteLimitsProfile,
                DeleteNamespace, DeleteOAuthClientApplication, DeleteRefreshSchedule,
                DeleteRoleCustomPermission, DeleteRoleMembership, DeleteSpace, DeleteTemplate,
                DeleteTemplateAlias, DeleteTheme, DeleteThemeAlias, DeleteTopic,
                DeleteTopicRefreshSchedule, DeleteTopicV2, DeleteUser, DeleteUserByPrincipalId,
                DeleteUserCustomPermission, DeleteVPCConnection,
            ];
            deny Secret => [DescribeAssetBundleImportJob];
            deny Mutating => [DescribeTopicRefreshSchedule];
            deny Content => [
                GenerateEmbedUrlForAnonymousUser, GenerateEmbedUrlForRegisteredUser,
                GenerateEmbedUrlForRegisteredUserWithIdentity, GetDashboardEmbedUrl, GetSessionEmbedUrl,
            ];
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags assigned to a resource.";
            deny Mutating => [
                PutDataSetRefreshProperties, RegisterUser, RestoreAnalysis, StartAssetBundleExportJob,
                StartAssetBundleImportJob, StartAutomationJob, StartDashboardSnapshotJob,
                StartDashboardSnapshotJobSchedule, TagResource, UntagResource,
                UpdateAccountCustomPermission, UpdateAccountCustomization, UpdateAccountSettings,
                UpdateActionConnector, UpdateActionConnectorPermissions, UpdateAgent,
                UpdateAgentPermissions, UpdateAnalysis, UpdateAnalysisPermissions, UpdateAppPermissions,
                UpdateApplicationWithTokenExchangeGrant, UpdateApprovalPolicy, UpdateBrand,
                UpdateBrandAssignment, UpdateBrandPublishedVersion, UpdateCustomPermissions,
                UpdateDashboard, UpdateDashboardLinks, UpdateDashboardPermissions,
                UpdateDashboardPublishedVersion, UpdateDashboardsQAConfiguration, UpdateDataSet,
                UpdateDataSetPermissions, UpdateDataSource, UpdateDataSourcePermissions,
                UpdateDefaultQBusinessApplication, UpdateDlpSetting, UpdateFlow, UpdateFlowPermissions,
                UpdateFolder, UpdateFolderPermissions, UpdateGroup, UpdateIAMPolicyAssignment,
                UpdateIdentityPropagationConfig, UpdateIpRestriction, UpdateKeyRegistration,
                UpdateKnowledgeBase, UpdateKnowledgeBasePermissions, UpdateLimitsProfile,
                UpdateOAuthClientApplication, UpdatePublicSharingSettings,
                UpdateQPersonalizationConfiguration, UpdateQuickSightQSearchConfiguration,
                UpdateRefreshSchedule, UpdateResourcePermissions, UpdateRoleCustomPermission,
                UpdateSPICECapacityConfiguration, UpdateSelfUpgrade, UpdateSelfUpgradeConfiguration,
                UpdateSpace,
            ];
            defer DescribeAccessControlApplication => "Requires AwsAccountId and ApplicationId selectors; no reviewed account-rooted inventory binding emits the complete access-control application identity.";
            defer DescribeInboundConnector => "Requires AwsAccountId and InboundConnectorId selectors; no reviewed account-rooted inventory binding emits the complete connector identity.";
            defer DescribeKnowledgeBaseRefreshSchedule => "Requires account, knowledge-base, and schedule identifiers; no reviewed inventory binding discovers the complete schedule identity.";
            defer GetPolicyAssignment => "Requires account and policy-assignment selectors not bound by a reviewed inventory root.";
            defer ListAccessControlApplications => "Requires AwsAccountId and a reviewed account-rooted enumeration binding; none currently emits complete application identity.";
            defer ListInboundConnectorApplicationAssociations => "Requires account and connector identifiers not supplied by a reviewed inventory binding.";
            defer ListInboundConnectors => "Requires AwsAccountId and a reviewed account-rooted enumeration binding; none currently emits complete connector identity.";
            defer ListKnowledgeBaseRefreshSchedules => "Requires account and knowledge-base identifiers not supplied by a reviewed inventory binding.";
            defer ListPrincipalsForPolicy => "Requires account and policy ARN selectors not supplied by a reviewed inventory binding.";
            deny Mutating => [
                UpdateSpacePermissions, UpdateSpaceResources, UpdateTemplate, UpdateTemplateAlias,
                UpdateTemplatePermissions, UpdateTheme, UpdateThemeAlias, UpdateThemePermissions,
                UpdateTopic, UpdateTopicPermissions, UpdateTopicPermissionsV2,
                UpdateTopicRefreshSchedule, UpdateTopicV2, UpdateUser, UpdateUserCustomPermission,
                UpdateVPCConnection, BatchDeletePolicyAssignmentByPolicy,
                BatchPutPolicyAssignmentByPolicy, CreateAccessControlApplication,
                CreateAccessControlApplicationSecret, CreateInboundConnector,
                CreateKnowledgeBaseRefreshSchedule, DeleteAccessControlApplication,
                DeleteAccessControlApplicationSecret, DeleteInboundConnector,
                DeleteKnowledgeBaseRefreshSchedule, DeletePolicyAssignment, PutPolicyAssignment,
                UpdateAccessControlApplication, UpdateAccessControlApplicationSecret,
                UpdateInboundConnector, UpdateInboundConnectorApplicationAssociations,
                UpdateKnowledgeBaseRefreshSchedule,
            ];
        }
    }
}
