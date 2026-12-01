use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeAccessControlApplication",
            "Requires AwsAccountId and ApplicationId selectors; no reviewed account-rooted inventory binding emits the complete access-control application identity.",
        ),
        (
            "DescribeInboundConnector",
            "Requires AwsAccountId and InboundConnectorId selectors; no reviewed account-rooted inventory binding emits the complete connector identity.",
        ),
        (
            "DescribeKnowledgeBaseRefreshSchedule",
            "Requires account, knowledge-base, and schedule identifiers; no reviewed inventory binding discovers the complete schedule identity.",
        ),
        (
            "GetPolicyAssignment",
            "Requires account and policy-assignment selectors not bound by a reviewed inventory root.",
        ),
        (
            "ListAccessControlApplications",
            "Requires AwsAccountId and a reviewed account-rooted enumeration binding; none currently emits complete application identity.",
        ),
        (
            "ListInboundConnectorApplicationAssociations",
            "Requires account and connector identifiers not supplied by a reviewed inventory binding.",
        ),
        (
            "ListInboundConnectors",
            "Requires AwsAccountId and a reviewed account-rooted enumeration binding; none currently emits complete connector identity.",
        ),
        (
            "ListKnowledgeBaseRefreshSchedules",
            "Requires account and knowledge-base identifiers not supplied by a reviewed inventory binding.",
        ),
        (
            "ListPrincipalsForPolicy",
            "Requires account and policy ARN selectors not supplied by a reviewed inventory binding.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "UpdateSpacePermissions",
            "UpdateSpaceResources",
            "UpdateTemplate",
            "UpdateTemplateAlias",
            "UpdateTemplatePermissions",
            "UpdateTheme",
            "UpdateThemeAlias",
            "UpdateThemePermissions",
            "UpdateTopic",
            "UpdateTopicPermissions",
            "UpdateTopicPermissionsV2",
            "UpdateTopicRefreshSchedule",
            "UpdateTopicV2",
            "UpdateUser",
            "UpdateUserCustomPermission",
            "UpdateVPCConnection",
            "BatchDeletePolicyAssignmentByPolicy",
            "BatchPutPolicyAssignmentByPolicy",
            "CreateAccessControlApplication",
            "CreateAccessControlApplicationSecret",
            "CreateInboundConnector",
            "CreateKnowledgeBaseRefreshSchedule",
            "DeleteAccessControlApplication",
            "DeleteAccessControlApplicationSecret",
            "DeleteInboundConnector",
            "DeleteKnowledgeBaseRefreshSchedule",
            "DeletePolicyAssignment",
            "PutPolicyAssignment",
            "UpdateAccessControlApplication",
            "UpdateAccessControlApplicationSecret",
            "UpdateInboundConnector",
            "UpdateInboundConnectorApplicationAssociations",
            "UpdateKnowledgeBaseRefreshSchedule",
        ],
    )],
};
