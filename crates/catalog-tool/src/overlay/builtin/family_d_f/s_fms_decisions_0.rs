pub(super) const ENTRIES: &[(&str, &str)] = &[
    (
        "AssociateAdminAccount",
        "Requires AdminAccount; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Sets a Firewall Manager default administrator account.",
    ),
    (
        "AssociateThirdPartyFirewall",
        "Requires ThirdPartyFirewall; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Sets the Firewall Manager policy administrator as a tenant administrator of a third-party firewall service.",
    ),
    (
        "BatchAssociateResource",
        "Requires ResourceSetIdentifier, Items; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Associate resources to a Firewall Manager resource set.",
    ),
    (
        "BatchDisassociateResource",
        "Requires ResourceSetIdentifier, Items; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Disassociates resources from a Firewall Manager resource set.",
    ),
    (
        "DeleteAppsList",
        "Requires ListId; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Permanently deletes an Firewall Manager applications list.",
    ),
    (
        "DeleteNotificationChannel",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Deletes an Firewall Manager association with the IAM role and the Amazon Simple Notification Service (SNS) topic that is used to record Firewall Manager SNS logs.",
    ),
    (
        "DeletePolicy",
        "Requires PolicyId; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Permanently deletes an Firewall Manager policy.",
    ),
    (
        "DeleteProtocolsList",
        "Requires ListId; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Permanently deletes an Firewall Manager protocols list.",
    ),
    (
        "DeleteResourceSet",
        "Requires Identifier; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Deletes the specified ResourceSet .",
    ),
    (
        "DisassociateAdminAccount",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Disassociates an Firewall Manager administrator account.",
    ),
    (
        "DisassociateThirdPartyFirewall",
        "Requires ThirdPartyFirewall; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Disassociates a Firewall Manager policy administrator from a third-party firewall tenant.",
    ),
    (
        "GetAdminAccount",
        "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection. Pinned operation: Returns the Organizations account that is associated with Firewall Manager as the Firewall Manager default administrator.",
    ),
    (
        "GetAdminScope",
        "Requires AdminAccount; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Returns information about the specified account's administrative scope.",
    ),
    (
        "GetAppsList",
        "Requires ListId; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Returns information about the specified Firewall Manager applications list.",
    ),
    (
        "GetComplianceDetail",
        "Requires PolicyId, MemberAccount; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Returns detailed compliance information about the specified member account.",
    ),
    (
        "GetPolicy",
        "Requires PolicyId; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Returns information about the specified Firewall Manager policy.",
    ),
    (
        "GetProtectionStatus",
        "Requires PolicyId; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: If you created a Shield Advanced policy, returns policy-level attack summary information in the event of a potential DDoS attack.",
    ),
    (
        "GetProtocolsList",
        "Requires ListId; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Returns information about the specified Firewall Manager protocols list.",
    ),
    (
        "GetResourceSet",
        "Requires Identifier; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Gets information about a specific resource set.",
    ),
    (
        "GetThirdPartyFirewallAssociationStatus",
        "Requires ThirdPartyFirewall; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: The onboarding status of a Firewall Manager admin account to third-party firewall vendor tenant.",
    ),
    (
        "GetViolationDetails",
        "Requires PolicyId, MemberAccount, ResourceId, ResourceType; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Retrieves violations for a resource based on the specified Firewall Manager policy and Amazon Web Services account.",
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
        "ListComplianceStatus",
        "Requires PolicyId available from ListPolicies.PolicyId, but returns compliance findings/status across member accounts rather than independently owned Firewall Manager resources. Pinned operation: Returns an array of PolicyComplianceStatus objects.",
    ),
    (
        "ListDiscoveredResources",
        "Requires MemberAccountIds, ResourceType; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Returns an array of resources in the organization's accounts that are available to be associated with a resource set.",
    ),
    (
        "ListMemberAccounts",
        "Returns AWS Organizations member-account identifiers, which are organization reference data rather than Firewall Manager-owned inventory resources. Pinned operation: Returns a MemberAccounts object that lists the member accounts in the administrator's Amazon Web Services organization.",
    ),
    (
        "ListTagsForResource",
        "Requires ResourceArn; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Retrieves the list of tags for the specified Amazon Web Services resource.",
    ),
    (
        "ListThirdPartyFirewallFirewallPolicies",
        "Requires ThirdPartyFirewall with no account-independent literal or callable parent binding; the listed policies are vendor-managed policy reference data, not resources owned by this account. Pinned operation: Retrieves a list of all of the third-party firewall policies that are associated with the third-party firewall administrator's account.",
    ),
    (
        "PutAdminAccount",
        "Requires AdminAccount; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Creates or updates an Firewall Manager administrator account.",
    ),
    (
        "PutAppsList",
        "Requires AppsList; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Creates an Firewall Manager applications list.",
    ),
    (
        "PutNotificationChannel",
        "Requires SnsTopicArn, SnsRoleName; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: Designates the IAM role and Amazon Simple Notification Service (SNS) topic that Firewall Manager uses to record SNS logs.",
    ),
];
