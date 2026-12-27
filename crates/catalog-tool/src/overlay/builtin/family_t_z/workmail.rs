use super::{Policy, reviewed, workmail_plans_1};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "workmail",
        vec![
            (
                "DescribeOrganization",
                workmail_plans_1::describe_organization()?,
            ),
            ("ListOrganizations", workmail_plans_1::list_organizations()?),
        ],
        &[
            (
                "AssociateDelegateToResource AssociateMemberToGroup CancelMailboxExportJob CreateAlias CreateAvailabilityConfiguration CreateGroup CreateIdentityCenterApplication CreateImpersonationRole CreateMobileDeviceAccessRule CreateOrganization CreateResource CreateUser DeleteAccessControlRule DeleteAlias DeleteAvailabilityConfiguration DeleteEmailMonitoringConfiguration DeleteGroup DeleteIdentityCenterApplication DeleteIdentityProviderConfiguration DeleteImpersonationRole DeleteMailboxPermissions DeleteMobileDeviceAccessOverride DeleteMobileDeviceAccessRule DeleteOrganization DeletePersonalAccessToken DeleteResource DeleteRetentionPolicy DeleteUser DeregisterFromWorkMail DeregisterMailDomain DisassociateDelegateFromResource DisassociateMemberFromGroup PutAccessControlRule PutEmailMonitoringConfiguration PutIdentityProviderConfiguration PutInboundDmarcSettings PutMailboxPermissions PutMobileDeviceAccessOverride PutRetentionPolicy RegisterMailDomain RegisterToWorkMail ResetPassword StartMailboxExportJob TagResource UntagResource UpdateAvailabilityConfiguration UpdateDefaultMailDomain UpdateGroup UpdateImpersonationRole UpdateMailboxQuota UpdateMobileDeviceAccessRule UpdatePrimaryEmailAddress UpdateResource UpdateUser",
                Policy::Mutating,
            ),
            (
                "AssumeImpersonationRole GetImpersonationRole",
                Policy::Missing("OrganizationId, ImpersonationRoleId"),
            ),
            (
                "DescribeEmailMonitoringConfiguration DescribeIdentityProviderConfiguration DescribeInboundDmarcSettings GetDefaultRetentionPolicy GetMobileDeviceAccessEffect ListAccessControlRules ListAvailabilityConfigurations ListGroups ListImpersonationRoles ListMailboxExportJobs ListMailDomains ListMobileDeviceAccessOverrides ListMobileDeviceAccessRules ListPersonalAccessTokens ListResources ListUsers TestAvailabilityConfiguration",
                Policy::Missing("OrganizationId"),
            ),
            ("DescribeEntity", Policy::Missing("OrganizationId, Email")),
            (
                "DescribeGroup ListGroupMembers",
                Policy::Missing("OrganizationId, GroupId"),
            ),
            (
                "DescribeMailboxExportJob",
                Policy::Missing("JobId, OrganizationId"),
            ),
            (
                "DescribeResource ListResourceDelegates",
                Policy::Missing("OrganizationId, ResourceId"),
            ),
            (
                "DescribeUser GetMailboxDetails",
                Policy::Missing("OrganizationId, UserId"),
            ),
            (
                "GetAccessControlEffect",
                Policy::Missing("OrganizationId, IpAddress, Action"),
            ),
            (
                "GetImpersonationRoleEffect",
                Policy::Missing("OrganizationId, ImpersonationRoleId, TargetUser"),
            ),
            (
                "GetMailDomain",
                Policy::Missing("OrganizationId, DomainName"),
            ),
            (
                "GetMobileDeviceAccessOverride",
                Policy::Missing("OrganizationId, UserId, DeviceId"),
            ),
            (
                "GetPersonalAccessTokenMetadata",
                Policy::Missing("OrganizationId, PersonalAccessTokenId"),
            ),
            (
                "ListAliases ListGroupsForEntity ListMailboxPermissions",
                Policy::Missing("OrganizationId, EntityId"),
            ),
            ("ListTagsForResource", Policy::TagOnly),
        ],
    )
}
