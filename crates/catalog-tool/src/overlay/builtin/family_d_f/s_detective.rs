use super::support::{entries, karn, kkey, op, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "detective",
        entries(&[
            op(
                "ListGraphs",
                "GraphList",
                karn("Arn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["Arn"]),
            op(
                "ListInvitations",
                "Invitations",
                kkey(&["GraphArn", "AccountId"]),
                tok2("NextToken", "NextToken"),
            )
            .exclude(&["Invitations.EmailAddress"])
            .query(&["GraphArn", "AccountId", "Status"]),
            op(
                "ListOrganizationAdminAccounts",
                "Administrators",
                kkey(&["AccountId"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&["AccountId", "GraphArn"]),
            op(
                "ListMembers",
                "MemberDetails",
                kkey(&["GraphArn", "AccountId"]),
                tok2("NextToken", "NextToken"),
            )
            .bind(&[("GraphArn", "ListGraphs", "Arn")])
            .exclude(&["MemberDetails.EmailAddress"])
            .query(&["GraphArn", "AccountId", "Status", "AdministratorId"]),
        ])?,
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
