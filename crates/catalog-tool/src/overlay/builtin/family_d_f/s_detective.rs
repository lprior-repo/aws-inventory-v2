use super::support::{Review, inventory_rows, karn, kkey, next_token};

service_policy! {
    "detective", inventory_rows! {
        "ListGraphs" => listed("GraphList", karn("Arn"), next_token(), &["Arn"]),
        "ListInvitations" => listed("Invitations", kkey(&["GraphArn", "AccountId"]),
            next_token(), &["GraphArn", "AccountId", "Status"])
            .exclude(&["Invitations.EmailAddress"]),
        "ListOrganizationAdminAccounts" => listed("Administrators", kkey(&["AccountId"]),
            next_token(), &["AccountId", "GraphArn"]),
        "ListMembers" => bound("MemberDetails", kkey(&["GraphArn", "AccountId"]),
            next_token(), &[("GraphArn", "ListGraphs", "Arn")],
            &["GraphArn", "AccountId", "Status", "AdministratorId"]).exclude(&["MemberDetails.EmailAddress"]),
    }?;
    defer {
        CreateGraph => Review::Summary("Creates a new behavior graph for the calling account, and sets that account as the administrator account."),
        DisableOrganizationAdminAccount => Review::Summary("Removes the Detective administrator account in the current Region."),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    AcceptInvitation, BatchGetGraphMemberDatasources, BatchGetMembershipDatasources, CreateMembers,
    DeleteGraph, DeleteMembers, DescribeOrganizationConfiguration, DisassociateMembership,
    EnableOrganizationAdminAccount, GetInvestigation, GetMembers, ListDatasourcePackages,
    ListIndicators, ListInvestigations, ListTagsForResource, RejectInvitation, StartInvestigation,
    StartMonitoringMember, TagResource, UntagResource, UpdateDatasourcePackages,
    UpdateInvestigationState, UpdateOrganizationConfiguration,
}
