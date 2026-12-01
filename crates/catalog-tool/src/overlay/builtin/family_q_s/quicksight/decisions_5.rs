use super::super::construction::Decision;
use crate::classes::DenyReason;

pub(super) const DECISIONS: &[(&str, Decision)] = &[
    (
        "UpdateSpacePermissions",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateSpaceResources",
        Decision::Denied(DenyReason::Mutating),
    ),
    ("UpdateTemplate", Decision::Denied(DenyReason::Mutating)),
    (
        "UpdateTemplateAlias",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateTemplatePermissions",
        Decision::Denied(DenyReason::Mutating),
    ),
    ("UpdateTheme", Decision::Denied(DenyReason::Mutating)),
    ("UpdateThemeAlias", Decision::Denied(DenyReason::Mutating)),
    (
        "UpdateThemePermissions",
        Decision::Denied(DenyReason::Mutating),
    ),
    ("UpdateTopic", Decision::Denied(DenyReason::Mutating)),
    (
        "UpdateTopicPermissions",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateTopicPermissionsV2",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateTopicRefreshSchedule",
        Decision::Denied(DenyReason::Mutating),
    ),
    ("UpdateTopicV2", Decision::Denied(DenyReason::Mutating)),
    ("UpdateUser", Decision::Denied(DenyReason::Mutating)),
    (
        "UpdateUserCustomPermission",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateVPCConnection",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "DescribeAccessControlApplication",
        Decision::Deferred(
            "Requires AwsAccountId and ApplicationId selectors; no reviewed account-rooted inventory binding emits the complete access-control application identity.",
        ),
    ),
    (
        "DescribeInboundConnector",
        Decision::Deferred(
            "Requires AwsAccountId and InboundConnectorId selectors; no reviewed account-rooted inventory binding emits the complete connector identity.",
        ),
    ),
    (
        "DescribeKnowledgeBaseRefreshSchedule",
        Decision::Deferred(
            "Requires account, knowledge-base, and schedule identifiers; no reviewed inventory binding discovers the complete schedule identity.",
        ),
    ),
    (
        "GetPolicyAssignment",
        Decision::Deferred(
            "Requires account and policy-assignment selectors not bound by a reviewed inventory root.",
        ),
    ),
    (
        "ListAccessControlApplications",
        Decision::Deferred(
            "Requires AwsAccountId and a reviewed account-rooted enumeration binding; none currently emits complete application identity.",
        ),
    ),
    (
        "ListInboundConnectorApplicationAssociations",
        Decision::Deferred(
            "Requires account and connector identifiers not supplied by a reviewed inventory binding.",
        ),
    ),
    (
        "ListInboundConnectors",
        Decision::Deferred(
            "Requires AwsAccountId and a reviewed account-rooted enumeration binding; none currently emits complete connector identity.",
        ),
    ),
    (
        "ListKnowledgeBaseRefreshSchedules",
        Decision::Deferred(
            "Requires account and knowledge-base identifiers not supplied by a reviewed inventory binding.",
        ),
    ),
    (
        "ListPrincipalsForPolicy",
        Decision::Deferred(
            "Requires account and policy ARN selectors not supplied by a reviewed inventory binding.",
        ),
    ),
    (
        "BatchDeletePolicyAssignmentByPolicy",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "BatchPutPolicyAssignmentByPolicy",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "CreateAccessControlApplication",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "CreateAccessControlApplicationSecret",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "CreateInboundConnector",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "CreateKnowledgeBaseRefreshSchedule",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "DeleteAccessControlApplication",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "DeleteAccessControlApplicationSecret",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "DeleteInboundConnector",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "DeleteKnowledgeBaseRefreshSchedule",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "DeletePolicyAssignment",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "PutPolicyAssignment",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateAccessControlApplication",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateAccessControlApplicationSecret",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateInboundConnector",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateInboundConnectorApplicationAssociations",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateKnowledgeBaseRefreshSchedule",
        Decision::Denied(DenyReason::Mutating),
    ),
];
