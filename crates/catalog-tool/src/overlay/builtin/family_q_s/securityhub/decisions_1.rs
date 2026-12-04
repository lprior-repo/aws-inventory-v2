use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetAdministratorAccount",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Administrator. Pinned request/ownership contract: Provides the details for the Security Hub CSPM administrator account for the current member account. Can be used by both member accounts that are managed using Organizations and accounts that were invited manually.",
        ),
        (
            "GetInvitationsCount",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members InvitationsCount. Pinned request/ownership contract: We recommend using Organizations instead of Security Hub CSPM invitations to manage your member accounts. For information, see Managing Security Hub CSPM administrator and member accounts with Organizations in the Security Hub CSPM User Guide . Returns the count of all Security Hub CSPM membership invitations that were sent to the calling member account, not including the currently accepted invitation.",
        ),
        (
            "GetMasterAccount",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Master. Pinned request/ownership contract: This method is deprecated. Instead, use GetAdministratorAccount . The Security Hub CSPM console continues to use GetMasterAccount . It will eventually change to use GetAdministratorAccount . Any IAM policies that specifically control access to this function must continue to use GetMasterAccount . You should also add GetAdministratorAccount to your policies to ensure that the correct permissions are in place after the console begins to use GetAdmi",
        ),
        (
            "ListConfigurationPolicyAssociations",
            "ConfigurationPolicyAssociationSummary has no required members (ConfigurationPolicyId, TargetId, TargetType all optional), so no total item identity exists.",
        ),
        (
            "ListStandardsControlAssociations",
            "SecurityControlId is required but binds to ListSecurityControlDefinitions, which is denied as ReferenceData; no callable owned parent exists for the control id.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Returns a list of tags associated with a resource.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "EnableSecurityHubV2",
                "RegisterConnectorV2",
                "StartConfigurationPolicyAssociation",
                "StartConfigurationPolicyDisassociation",
                "StartExportJobV2",
                "TagResource",
                "UntagResource",
                "UpdateActionTarget",
                "UpdateAggregatorV2",
                "UpdateAutomationRuleV2",
                "UpdateConfigurationPolicy",
                "UpdateConnector",
                "UpdateConnectorV2",
                "UpdateFindingAggregator",
                "UpdateFindings",
                "UpdateInsight",
                "UpdateOrganizationConfiguration",
                "UpdateSecurityControl",
                "UpdateSecurityHubConfiguration",
                "UpdateStandardsControl",
            ],
        ),
        (
            DenyReason::Content,
            &[
                "GetFindingHistory",
                "GetFindingStatisticsV2",
                "GetFindingsV2",
                "GetRemediationsV2",
                "GetResourcesV2",
                "GetSoftwareV2",
            ],
        ),
        (DenyReason::Secret, &["GetFindings"]),
        (
            DenyReason::ReferenceData,
            &["ListSecurityControlDefinitions"],
        ),
    ],
};
