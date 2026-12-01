use super::support::{
    arn, bound, excluded, inventory, key, queried, reviewed_with_model_deferrals, token,
};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "detective",
        vec![
            queried(
                inventory(
                    "ListGraphs",
                    "GraphList",
                    arn("Arn")?,
                    token("NextToken", "NextToken")?,
                )?,
                &["Arn"],
            )?,
            queried(
                excluded(
                    inventory(
                        "ListInvitations",
                        "Invitations",
                        key(&["GraphArn", "AccountId"])?,
                        token("NextToken", "NextToken")?,
                    )?,
                    &["Invitations.EmailAddress"],
                )?,
                &["GraphArn", "AccountId", "Status"],
            )?,
            queried(
                inventory(
                    "ListOrganizationAdminAccounts",
                    "Administrators",
                    key(&["AccountId"])?,
                    token("NextToken", "NextToken")?,
                )?,
                &["AccountId", "GraphArn"],
            )?,
            queried(
                excluded(
                    bound(
                        inventory(
                            "ListMembers",
                            "MemberDetails",
                            key(&["GraphArn", "AccountId"])?,
                            token("NextToken", "NextToken")?,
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
