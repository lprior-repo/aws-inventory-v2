use super::support::{corr, entries, karn, kkey, op, page, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "fms",
        entries(&[
            op(
                "ListPolicies",
                "PolicyList",
                karn("PolicyArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&[
                "PolicyArn",
                "PolicyId",
                "PolicyName",
                "ResourceType",
                "SecurityServiceType",
                "PolicyStatus",
            ]),
            op(
                "ListResourceSets",
                "ResourceSets",
                kkey(&["Id"]),
                tok2("NextToken", "NextToken"),
            )
            .query(&["Id", "Name", "ResourceSetStatus"]),
            op(
                "ListAppsLists",
                "AppsLists",
                karn("ListArn"),
                tok2("NextToken", "NextToken"),
            )
            .integer("MaxResults", 100)
            .query(&["ListArn", "ListId", "ListName"]),
            op(
                "ListProtocolsLists",
                "ProtocolsLists",
                karn("ListArn"),
                tok2("NextToken", "NextToken"),
            )
            .integer("MaxResults", 100)
            .query(&["ListArn", "ListId", "ListName"]),
            op(
                "GetNotificationChannel",
                "$",
                kkey(&["SnsTopicArn"]),
                page(),
            )
            .query(&["SnsTopicArn", "SnsRoleName"]),
            op(
                "ListResourceSetResources",
                "Items",
                corr(&["Identifier"], &["URI"]),
                tok2("NextToken", "NextToken"),
            )
            .bind(&[("Identifier", "ListResourceSets", "Id")])
            .query(&["URI", "AccountId"]),
        ])?,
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
