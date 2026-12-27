use super::support::{
    corr, inventory_rows, karn, kkey, next_token, page, reviewed_with_model_deferrals,
};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "fms",
        inventory_rows! {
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
        }?,
        &[super::s_fms_decisions_0::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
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
