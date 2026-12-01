pub(super) const ENTRIES: &[(&str, &str)] = &[
    (
        "DeleteNotificationChannel",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Deletes an Firewall Manager association with the IAM role and the Amazon Simple Notification Service (SNS) topic that is used to record Firewall Manager SNS logs.",
    ),
    (
        "DisassociateAdminAccount",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Disassociates an Firewall Manager administrator account.",
    ),
    (
        "GetAdminAccount",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Returns the Organizations account that is associated with Firewall Manager as the Firewall Manager default administrator.",
    ),
    (
        "ListAdminAccountsForOrganization",
        "Lists organization-wide administrator assignments, which are organization relationships rather than independently identifiable Firewall Manager inventory resources. Pinned operation: Returns a AdminAccounts object that lists the Firewall Manager administrators within the organization that are onboarded to Firewall Manager by AssociateAdminAccount .",
    ),
    (
        "ListAdminsManagingAccount",
        "Lists accounts managing an Organizations member account; these are cross-account administrative relationships, not Firewall Manager-owned inventory resources. Pinned operation: Lists the accounts that are managing the specified Organizations member account.",
    ),
    (
        "ListMemberAccounts",
        "Returns AWS Organizations member-account identifiers, which are organization reference data rather than Firewall Manager-owned inventory resources. Pinned operation: Returns a MemberAccounts object that lists the member accounts in the administrator's Amazon Web Services organization.",
    ),
];
