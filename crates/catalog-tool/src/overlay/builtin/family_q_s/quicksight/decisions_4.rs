service_decisions! {
    defer {}
    deny {
        Mutating => [
            StartAutomationJob, StartDashboardSnapshotJob, StartDashboardSnapshotJobSchedule,
            TagResource, UntagResource, UpdateAccountCustomPermission, UpdateAccountCustomization,
            UpdateAccountSettings, UpdateActionConnector, UpdateActionConnectorPermissions,
            UpdateAgent, UpdateAgentPermissions, UpdateAnalysis, UpdateAnalysisPermissions,
            UpdateAppPermissions, UpdateApplicationWithTokenExchangeGrant, UpdateApprovalPolicy,
            UpdateBrand, UpdateBrandAssignment, UpdateBrandPublishedVersion,
            UpdateCustomPermissions, UpdateDashboard, UpdateDashboardLinks,
            UpdateDashboardPermissions, UpdateDashboardPublishedVersion,
            UpdateDashboardsQAConfiguration, UpdateDataSet, UpdateDataSetPermissions,
            UpdateDataSource, UpdateDataSourcePermissions, UpdateDefaultQBusinessApplication,
            UpdateDlpSetting, UpdateFlow, UpdateFlowPermissions, UpdateFolder,
            UpdateFolderPermissions, UpdateGroup, UpdateIAMPolicyAssignment,
            UpdateIdentityPropagationConfig, UpdateIpRestriction, UpdateKeyRegistration,
            UpdateKnowledgeBase, UpdateKnowledgeBasePermissions, UpdateLimitsProfile,
            UpdateOAuthClientApplication, UpdatePublicSharingSettings,
            UpdateQPersonalizationConfiguration, UpdateQuickSightQSearchConfiguration,
            UpdateRefreshSchedule, UpdateResourcePermissions, UpdateRoleCustomPermission,
            UpdateSPICECapacityConfiguration, UpdateSelfUpgrade, UpdateSelfUpgradeConfiguration,
            UpdateSpace,
        ],
    }
}
