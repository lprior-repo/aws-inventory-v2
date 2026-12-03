use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "DeleteDlpSetting",
                "DeleteFlow",
                "DeleteFolder",
                "DeleteFolderMembership",
                "DeleteGroup",
                "DeleteGroupMembership",
                "DeleteIAMPolicyAssignment",
                "DeleteIdentityPropagationConfig",
                "DeleteKnowledgeBase",
                "DeleteLimitsProfile",
                "DeleteNamespace",
                "DeleteOAuthClientApplication",
                "DeleteRefreshSchedule",
                "DeleteRoleCustomPermission",
                "DeleteRoleMembership",
                "DeleteSpace",
                "DeleteTemplate",
                "DeleteTemplateAlias",
                "DeleteTheme",
                "DeleteThemeAlias",
                "DeleteTopic",
                "DeleteTopicRefreshSchedule",
                "DeleteTopicV2",
                "DeleteUser",
                "DeleteUserByPrincipalId",
                "DeleteUserCustomPermission",
                "DeleteVPCConnection",
            ],
        ),
        (DenyReason::Secret, &["DescribeAssetBundleImportJob"]),
    ],
};
