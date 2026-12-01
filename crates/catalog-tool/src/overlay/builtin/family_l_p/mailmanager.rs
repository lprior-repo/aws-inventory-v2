use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateAddonInstance",
            "CreateAddonSubscription",
            "CreateAddressList",
            "CreateAddressListImportJob",
            "CreateArchive",
            "CreateIngressPoint",
            "CreateRelay",
            "CreateRuleSet",
            "CreateTrafficPolicy",
            "DeleteAddonInstance",
            "DeleteAddonSubscription",
            "DeleteAddressList",
            "DeleteArchive",
            "DeleteIngressPoint",
            "DeleteRelay",
            "DeleteRuleSet",
            "DeleteTrafficPolicy",
            "DeregisterMemberFromAddressList",
            "RegisterMemberToAddressList",
            "StartAddressListImportJob",
            "StartArchiveExport",
            "StartArchiveSearch",
            "StopAddressListImportJob",
            "StopArchiveExport",
            "StopArchiveSearch",
            "TagResource",
            "UntagResource",
            "UpdateArchive",
            "UpdateIngressPoint",
            "UpdateRelay",
            "UpdateRuleSet",
            "UpdateTrafficPolicy",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &["GetAddonInstance"],
        "Expansion requires request context (AddonInstanceId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetAddonSubscription"],
        "Expansion requires request context (AddonSubscriptionId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetAddressList", "ListAddressListImportJobs"],
        "Expansion requires request context (AddressListId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetAddressListImportJob"],
        "Expansion requires request context (JobId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetArchive", "ListArchiveExports", "ListArchiveSearches"],
        "Expansion requires request context (ArchiveId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetArchiveExport"],
        "Expansion requires request context (ExportId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::deny(
        &[
            "GetArchiveMessage",
            "GetArchiveMessageContent",
            "GetArchiveSearchResults",
            "ListMembersOfAddressList",
        ],
        DenyReason::Content,
    ),
    Group::defer(
        &["GetArchiveSearch"],
        "Expansion requires request context (SearchId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::deny(&["GetIngressPoint", "GetRelay"], DenyReason::Secret),
    Group::defer(
        &["GetMemberOfAddressList"],
        "Expansion requires request context (AddressListId, Address); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetRuleSet"],
        "Expansion requires request context (RuleSetId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetTrafficPolicy"],
        "Expansion requires request context (TrafficPolicyId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListAddonInstances",
        "AddonInstances",
        Id::Arn("AddonInstanceArn"),
        Some(("NextToken", "NextToken")),
        &[
            "AddonInstanceArn",
            "AddonInstanceId",
            "AddonSubscriptionId",
            "AddonName",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListAddonSubscriptions",
        "AddonSubscriptions",
        Id::Arn("AddonSubscriptionArn"),
        Some(("NextToken", "NextToken")),
        &["AddonSubscriptionArn", "AddonSubscriptionId", "AddonName"],
        None,
    ),
    Resource::regional_inventory(
        "ListAddressLists",
        "AddressLists",
        Id::Arn("AddressListArn"),
        Some(("NextToken", "NextToken")),
        &["AddressListArn", "AddressListId", "AddressListName"],
        None,
    ),
    Resource::regional_inventory(
        "ListArchives",
        "Archives",
        Id::Key(&["ArchiveId"]),
        Some(("NextToken", "NextToken")),
        &["ArchiveId", "ArchiveName", "ArchiveState"],
        None,
    ),
    Resource::regional_inventory(
        "ListIngressPoints",
        "IngressPoints",
        Id::Key(&["IngressPointId"]),
        Some(("NextToken", "NextToken")),
        &["IngressPointId", "IngressPointName", "Status", "Type"],
        None,
    ),
    Resource::regional_inventory(
        "ListRelays",
        "Relays",
        Id::Key(&["RelayId"]),
        Some(("NextToken", "NextToken")),
        &["RelayId", "RelayName"],
        None,
    ),
    Resource::regional_inventory(
        "ListRuleSets",
        "RuleSets",
        Id::Key(&["RuleSetId"]),
        Some(("NextToken", "NextToken")),
        &["RuleSetId", "RuleSetName"],
        None,
    ),
    Resource::regional_inventory(
        "ListTrafficPolicies",
        "TrafficPolicies",
        Id::Key(&["TrafficPolicyId"]),
        Some(("NextToken", "NextToken")),
        &["TrafficPolicyId", "TrafficPolicyName"],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mailmanager", GROUPS, RESOURCES)
}
