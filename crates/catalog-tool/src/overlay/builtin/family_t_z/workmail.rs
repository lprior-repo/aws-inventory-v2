use super::rows::{BindingSpec, NEXT, Row};

const ROWS: &[Row] = plans! {
    DescribeOrganization => "$", Key(&["OrganizationId"]),
        &[
            "OrganizationId", "Alias", "State", "DirectoryId", "DirectoryType", "DefaultMailDomain",
            "ErrorMessage", "ARN", "MigrationAdmin", "InteroperabilityEnabled",
        ], bindings: &[BindingSpec::same("OrganizationId", "ListOrganizations")];
    ListOrganizations => "OrganizationSummaries", Key(&["OrganizationId"]),
        &["OrganizationId", "Alias", "DefaultMailDomain", "ErrorMessage", "State"], tokens: NEXT,
        page_size: Some(100);
};

reviewed_service! {
    "workmail", ROWS;
    Mutating => "AssociateDelegateToResource AssociateMemberToGroup CancelMailboxExportJob CreateAlias CreateAvailabilityConfiguration CreateGroup CreateIdentityCenterApplication CreateImpersonationRole CreateMobileDeviceAccessRule CreateOrganization CreateResource CreateUser DeleteAccessControlRule DeleteAlias DeleteAvailabilityConfiguration DeleteEmailMonitoringConfiguration DeleteGroup DeleteIdentityCenterApplication DeleteIdentityProviderConfiguration DeleteImpersonationRole DeleteMailboxPermissions DeleteMobileDeviceAccessOverride DeleteMobileDeviceAccessRule DeleteOrganization DeletePersonalAccessToken DeleteResource DeleteRetentionPolicy DeleteUser DeregisterFromWorkMail DeregisterMailDomain DisassociateDelegateFromResource DisassociateMemberFromGroup PutAccessControlRule PutEmailMonitoringConfiguration PutIdentityProviderConfiguration PutInboundDmarcSettings PutMailboxPermissions PutMobileDeviceAccessOverride PutRetentionPolicy RegisterMailDomain RegisterToWorkMail ResetPassword StartMailboxExportJob TagResource UntagResource UpdateAvailabilityConfiguration UpdateDefaultMailDomain UpdateGroup UpdateImpersonationRole UpdateMailboxQuota UpdateMobileDeviceAccessRule UpdatePrimaryEmailAddress UpdateResource UpdateUser";
    Missing("OrganizationId, ImpersonationRoleId") => "AssumeImpersonationRole GetImpersonationRole";
    Missing("OrganizationId") => "DescribeEmailMonitoringConfiguration DescribeIdentityProviderConfiguration DescribeInboundDmarcSettings GetDefaultRetentionPolicy GetMobileDeviceAccessEffect ListAccessControlRules ListAvailabilityConfigurations ListGroups ListImpersonationRoles ListMailboxExportJobs ListMailDomains ListMobileDeviceAccessOverrides ListMobileDeviceAccessRules ListPersonalAccessTokens ListResources ListUsers TestAvailabilityConfiguration";
    Missing("OrganizationId, Email") => "DescribeEntity";
    Missing("OrganizationId, GroupId") => "DescribeGroup ListGroupMembers";
    Missing("JobId, OrganizationId") => "DescribeMailboxExportJob";
    Missing("OrganizationId, ResourceId") => "DescribeResource ListResourceDelegates";
    Missing("OrganizationId, UserId") => "DescribeUser GetMailboxDetails";
    Missing("OrganizationId, IpAddress, Action") => "GetAccessControlEffect";
    Missing("OrganizationId, ImpersonationRoleId, TargetUser") => "GetImpersonationRoleEffect";
    Missing("OrganizationId, DomainName") => "GetMailDomain";
    Missing("OrganizationId, UserId, DeviceId") => "GetMobileDeviceAccessOverride";
    Missing("OrganizationId, PersonalAccessTokenId") => "GetPersonalAccessTokenMetadata";
    Missing("OrganizationId, EntityId") => "ListAliases ListGroupsForEntity ListMailboxPermissions";
    TagOnly => "ListTagsForResource";
}
