use super::support::{Review, decisions};
decisions! {
    "DeleteNotificationChannel" => Review::summary("Deletes an Firewall Manager association with the IAM role and the Amazon Simple Notification Service (SNS) topic that is used to record Firewall Manager SNS logs."),
    "DisassociateAdminAccount" => Review::summary("Disassociates an Firewall Manager administrator account."),
    "GetAdminAccount" => Review::summary("Returns the Organizations account that is associated with Firewall Manager as the Firewall Manager default administrator."),
    "ListAdminAccountsForOrganization" => Review::custom("Lists organization-wide administrator assignments, which are organization relationships rather than independently identifiable Firewall Manager inventory resources.", "Returns a AdminAccounts object that lists the Firewall Manager administrators within the organization that are onboarded to Firewall Manager by AssociateAdminAccount ."),
    "ListAdminsManagingAccount" => Review::custom("Lists accounts managing an Organizations member account; these are cross-account administrative relationships, not Firewall Manager-owned inventory resources.", "Lists the accounts that are managing the specified Organizations member account."),
    "ListMemberAccounts" => Review::custom("Returns AWS Organizations member-account identifiers, which are organization reference data rather than Firewall Manager-owned inventory resources.", "Returns a MemberAccounts object that lists the member accounts in the administrator's Amazon Web Services organization."),
}
