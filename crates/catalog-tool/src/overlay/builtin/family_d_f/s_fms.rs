use super::support::{corr, inventory_rows, karn, kkey, page, reviewed_with_model_deferrals, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "fms",
        inventory_rows! {
            "ListPolicies" => listed("PolicyList", karn("PolicyArn"), tok2("NextToken", "NextToken"),
                &["PolicyArn", "PolicyId", "PolicyName", "ResourceType", "SecurityServiceType", "PolicyStatus"]),
            "ListResourceSets" => listed("ResourceSets", kkey(&["Id"]), tok2("NextToken", "NextToken"),
                &["Id", "Name", "ResourceSetStatus"]),
            "ListAppsLists" => listed("AppsLists", karn("ListArn"), tok2("NextToken", "NextToken"),
                &["ListArn", "ListId", "ListName"]).integer("MaxResults", 100),
            "ListProtocolsLists" => listed("ProtocolsLists", karn("ListArn"), tok2("NextToken", "NextToken"),
                &["ListArn", "ListId", "ListName"]).integer("MaxResults", 100),
            "GetNotificationChannel" => listed("$", kkey(&["SnsTopicArn"]), page(),
                &["SnsTopicArn", "SnsRoleName"]),
            "ListResourceSetResources" => bound("Items", corr(&["Identifier"], &["URI"]),
                tok2("NextToken", "NextToken"), &[("Identifier", "ListResourceSets", "Id")],
                &["URI", "AccountId"]),
        }?,
        &[super::s_fms_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
super::super::lowering::model_deferrals! { pub(super),
    AssociateAdminAccount, AssociateThirdPartyFirewall, BatchAssociateResource,
    BatchDisassociateResource, DeleteAppsList, DeletePolicy, DeleteProtocolsList, DeleteResourceSet,
    DisassociateThirdPartyFirewall, GetAdminScope, GetAppsList, GetComplianceDetail, GetPolicy,
    GetProtectionStatus, GetProtocolsList, GetResourceSet, GetThirdPartyFirewallAssociationStatus,
    GetViolationDetails, ListComplianceStatus, ListDiscoveredResources, ListTagsForResource,
    ListThirdPartyFirewallFirewallPolicies, PutAdminAccount, PutAppsList, PutNotificationChannel,
    PutPolicy, PutProtocolsList, PutResourceSet, TagResource, UntagResource,
}
