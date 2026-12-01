use super::support::{
    arn, bound, correlated, fixed_integer, inventory, key, queried, reviewed_with_model_deferrals,
    token,
};
use crate::overlay::Paginator;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "fms",
        vec![
            queried(
                inventory(
                    "ListPolicies",
                    "PolicyList",
                    arn("PolicyArn")?,
                    token("NextToken", "NextToken")?,
                )?,
                &[
                    "PolicyArn",
                    "PolicyId",
                    "PolicyName",
                    "ResourceType",
                    "SecurityServiceType",
                    "PolicyStatus",
                ],
            )?,
            queried(
                inventory(
                    "ListResourceSets",
                    "ResourceSets",
                    key(&["Id"])?,
                    token("NextToken", "NextToken")?,
                )?,
                &["Id", "Name", "ResourceSetStatus"],
            )?,
            queried(
                fixed_integer(
                    inventory(
                        "ListAppsLists",
                        "AppsLists",
                        arn("ListArn")?,
                        token("NextToken", "NextToken")?,
                    )?,
                    "MaxResults",
                    100,
                )?,
                &["ListArn", "ListId", "ListName"],
            )?,
            queried(
                fixed_integer(
                    inventory(
                        "ListProtocolsLists",
                        "ProtocolsLists",
                        arn("ListArn")?,
                        token("NextToken", "NextToken")?,
                    )?,
                    "MaxResults",
                    100,
                )?,
                &["ListArn", "ListId", "ListName"],
            )?,
            queried(
                inventory(
                    "GetNotificationChannel",
                    "$",
                    key(&["SnsTopicArn"])?,
                    Paginator::None,
                )?,
                &["SnsTopicArn", "SnsRoleName"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListResourceSetResources",
                        "Items",
                        correlated(&["Identifier"], &["URI"])?,
                        token("NextToken", "NextToken")?,
                    )?,
                    &[("Identifier", "ListResourceSets", "Id")],
                )?,
                &["URI", "AccountId"],
            )?,
        ],
        &[super::s_fms_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateAdminAccount",
    "AssociateThirdPartyFirewall",
    "BatchAssociateResource",
    "BatchDisassociateResource",
    "DeleteAppsList",
    "DeletePolicy",
    "DeleteProtocolsList",
    "DeleteResourceSet",
    "DisassociateThirdPartyFirewall",
    "GetAdminScope",
    "GetAppsList",
    "GetComplianceDetail",
    "GetPolicy",
    "GetProtectionStatus",
    "GetProtocolsList",
    "GetResourceSet",
    "GetThirdPartyFirewallAssociationStatus",
    "GetViolationDetails",
    "ListComplianceStatus",
    "ListDiscoveredResources",
    "ListTagsForResource",
    "ListThirdPartyFirewallFirewallPolicies",
    "PutAdminAccount",
    "PutAppsList",
    "PutNotificationChannel",
    "PutPolicy",
    "PutProtocolsList",
    "PutResourceSet",
    "TagResource",
    "UntagResource",
];
