service_decisions! {
    defer {}
    deny {
        Mutating => [
            DeleteDlpSetting, DeleteFlow, DeleteFolder, DeleteFolderMembership, DeleteGroup,
            DeleteGroupMembership, DeleteIAMPolicyAssignment, DeleteIdentityPropagationConfig,
            DeleteKnowledgeBase, DeleteLimitsProfile, DeleteNamespace, DeleteOAuthClientApplication,
            DeleteRefreshSchedule, DeleteRoleCustomPermission, DeleteRoleMembership, DeleteSpace,
            DeleteTemplate, DeleteTemplateAlias, DeleteTheme, DeleteThemeAlias, DeleteTopic,
            DeleteTopicRefreshSchedule, DeleteTopicV2, DeleteUser, DeleteUserByPrincipalId,
            DeleteUserCustomPermission, DeleteVPCConnection,
        ],
        Secret => [DescribeAssetBundleImportJob],
    }
}
