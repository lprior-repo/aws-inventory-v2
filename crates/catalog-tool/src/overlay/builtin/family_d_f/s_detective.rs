use super::support::{inventory_rows, karn, kkey, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "detective",
        inventory_rows! {
            "ListGraphs" => listed("GraphList", karn("Arn"), tok2("NextToken", "NextToken"), &["Arn"]),
            "ListInvitations" => listed("Invitations", kkey(&["GraphArn", "AccountId"]),
                tok2("NextToken", "NextToken"), &["GraphArn", "AccountId", "Status"])
                .exclude(&["Invitations.EmailAddress"]),
            "ListOrganizationAdminAccounts" => listed("Administrators", kkey(&["AccountId"]),
                tok2("NextToken", "NextToken"), &["AccountId", "GraphArn"]),
            "ListMembers" => bound("MemberDetails", kkey(&["GraphArn", "AccountId"]),
                tok2("NextToken", "NextToken"), &[("GraphArn", "ListGraphs", "Arn")],
                &["GraphArn", "AccountId", "Status", "AdministratorId"]).exclude(&["MemberDetails.EmailAddress"]),
        }?,
        &[super::s_detective_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    AcceptInvitation, BatchGetGraphMemberDatasources, BatchGetMembershipDatasources, CreateMembers,
    DeleteGraph, DeleteMembers, DescribeOrganizationConfiguration, DisassociateMembership,
    EnableOrganizationAdminAccount, GetInvestigation, GetMembers, ListDatasourcePackages,
    ListIndicators, ListInvestigations, ListTagsForResource, RejectInvitation, StartInvestigation,
    StartMonitoringMember, TagResource, UntagResource, UpdateDatasourcePackages,
    UpdateInvestigationState, UpdateOrganizationConfiguration,
}
