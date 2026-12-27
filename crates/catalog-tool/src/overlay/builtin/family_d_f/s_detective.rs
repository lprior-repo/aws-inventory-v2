use super::support::{inventory_rows, karn, kkey, next_token, reviewed_with_model_deferrals};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "detective",
        inventory_rows! {
            "ListGraphs" => listed("GraphList", karn("Arn"), next_token(), &["Arn"]),
            "ListInvitations" => listed("Invitations", kkey(&["GraphArn", "AccountId"]),
                next_token(), &["GraphArn", "AccountId", "Status"])
                .exclude(&["Invitations.EmailAddress"]),
            "ListOrganizationAdminAccounts" => listed("Administrators", kkey(&["AccountId"]),
                next_token(), &["AccountId", "GraphArn"]),
            "ListMembers" => bound("MemberDetails", kkey(&["GraphArn", "AccountId"]),
                next_token(), &[("GraphArn", "ListGraphs", "Arn")],
                &["GraphArn", "AccountId", "Status", "AdministratorId"]).exclude(&["MemberDetails.EmailAddress"]),
        }?,
        &[super::s_detective_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    AcceptInvitation, BatchGetGraphMemberDatasources, BatchGetMembershipDatasources, CreateMembers,
    DeleteGraph, DeleteMembers, DescribeOrganizationConfiguration, DisassociateMembership,
    EnableOrganizationAdminAccount, GetInvestigation, GetMembers, ListDatasourcePackages,
    ListIndicators, ListInvestigations, ListTagsForResource, RejectInvitation, StartInvestigation,
    StartMonitoringMember, TagResource, UntagResource, UpdateDatasourcePackages,
    UpdateInvestigationState, UpdateOrganizationConfiguration,
}
