use super::support::{Review, corr, inventory_rows, karn, kkey, next_token, page};

service_policy! {
    "fms", inventory_rows! {
        "ListPolicies" => listed("PolicyList", karn("PolicyArn"), next_token(),
            &["PolicyArn", "PolicyId", "PolicyName", "ResourceType", "SecurityServiceType", "PolicyStatus"]),
        "ListResourceSets" => listed("ResourceSets", kkey(&["Id"]), next_token(),
            &["Id", "Name", "ResourceSetStatus"]),
        "ListAppsLists" => listed("AppsLists", karn("ListArn"), next_token(),
            &["ListArn", "ListId", "ListName"]).integer("MaxResults", 100),
        "ListProtocolsLists" => listed("ProtocolsLists", karn("ListArn"), next_token(),
            &["ListArn", "ListId", "ListName"]).integer("MaxResults", 100),
        "GetNotificationChannel" => listed("$", kkey(&["SnsTopicArn"]), page(),
            &["SnsTopicArn", "SnsRoleName"]),
        "ListResourceSetResources" => bound("Items", corr(&["Identifier"], &["URI"]),
            next_token(), &[("Identifier", "ListResourceSets", "Id")],
            &["URI", "AccountId"]),
    }?;
    defer {
        DeleteNotificationChannel => Review::Summary("Deletes an Firewall Manager association with the IAM role and the Amazon Simple Notification Service (SNS) topic that is used to record Firewall Manager SNS logs."),
        DisassociateAdminAccount => Review::Summary("Disassociates an Firewall Manager administrator account."),
        GetAdminAccount => Review::Summary("Returns the Organizations account that is associated with Firewall Manager as the Firewall Manager default administrator."),
        ListAdminAccountsForOrganization => Review::Custom("Lists organization-wide administrator assignments, which are organization relationships rather than independently identifiable Firewall Manager inventory resources.", "Returns a AdminAccounts object that lists the Firewall Manager administrators within the organization that are onboarded to Firewall Manager by AssociateAdminAccount ."),
        ListAdminsManagingAccount => Review::Custom("Lists accounts managing an Organizations member account; these are cross-account administrative relationships, not Firewall Manager-owned inventory resources.", "Lists the accounts that are managing the specified Organizations member account."),
        ListMemberAccounts => Review::Custom("Returns AWS Organizations member-account identifiers, which are organization reference data rather than Firewall Manager-owned inventory resources.", "Returns a MemberAccounts object that lists the member accounts in the administrator's Amazon Web Services organization."),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    AssociateAdminAccount, AssociateThirdPartyFirewall, BatchAssociateResource,
    BatchDisassociateResource, DeleteAppsList, DeletePolicy, DeleteProtocolsList, DeleteResourceSet,
    DisassociateThirdPartyFirewall, GetAdminScope, GetAppsList, GetComplianceDetail, GetPolicy,
    GetProtectionStatus, GetProtocolsList, GetResourceSet, GetThirdPartyFirewallAssociationStatus,
    GetViolationDetails, ListComplianceStatus, ListDiscoveredResources, ListTagsForResource,
    ListThirdPartyFirewallFirewallPolicies, PutAdminAccount, PutAppsList, PutNotificationChannel,
    PutPolicy, PutProtocolsList, PutResourceSet, TagResource, UntagResource,
}
