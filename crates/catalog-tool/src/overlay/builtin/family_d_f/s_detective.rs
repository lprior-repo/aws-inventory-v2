use super::support::{
    arn_paged, bound, excluded, key_paged, queried, reviewed_with_model_deferrals,
};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "detective",
        vec![
            queried(
                arn_paged("ListGraphs", "GraphList", "Arn", "NextToken")?,
                &["Arn"],
            )?,
            queried(
                excluded(
                    key_paged(
                        "ListInvitations",
                        "Invitations",
                        &["GraphArn", "AccountId"],
                        "NextToken",
                    )?,
                    &["Invitations.EmailAddress"],
                )?,
                &["GraphArn", "AccountId", "Status"],
            )?,
            queried(
                key_paged(
                    "ListOrganizationAdminAccounts",
                    "Administrators",
                    &["AccountId"],
                    "NextToken",
                )?,
                &["AccountId", "GraphArn"],
            )?,
            queried(
                excluded(
                    bound(
                        key_paged(
                            "ListMembers",
                            "MemberDetails",
                            &["GraphArn", "AccountId"],
                            "NextToken",
                        )?,
                        &[("GraphArn", "ListGraphs", "Arn")],
                    )?,
                    &["MemberDetails.EmailAddress"],
                )?,
                &["GraphArn", "AccountId", "Status", "AdministratorId"],
            )?,
        ],
        &[super::s_detective_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AcceptInvitation",
    "BatchGetGraphMemberDatasources",
    "BatchGetMembershipDatasources",
    "CreateMembers",
    "DeleteGraph",
    "DeleteMembers",
    "DescribeOrganizationConfiguration",
    "DisassociateMembership",
    "EnableOrganizationAdminAccount",
    "GetInvestigation",
    "GetMembers",
    "ListDatasourcePackages",
    "ListIndicators",
    "ListInvestigations",
    "ListTagsForResource",
    "RejectInvitation",
    "StartInvestigation",
    "StartMonitoringMember",
    "TagResource",
    "UntagResource",
    "UpdateDatasourcePackages",
    "UpdateInvestigationState",
    "UpdateOrganizationConfiguration",
];
