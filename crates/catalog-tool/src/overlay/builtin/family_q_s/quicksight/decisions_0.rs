service_decisions! {
    defer {
        BatchDescribeUserLimits => "Required selectors accountId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members userLimits, errors. Pinned purpose: Describes the effective resource limits for one or more Amazon Quick Sight users, including the limits that apply to each user based on their profile assignments.",
    }
    deny {
        Mutating => [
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
            DeleteDefaultQBusinessApplication,
        ],
    }
}
