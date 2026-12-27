use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateAddonInstance,
            CreateAddonSubscription,
            CreateAddressList,
            CreateAddressListImportJob,
            CreateArchive,
            CreateIngressPoint,
            CreateRelay,
            CreateRuleSet,
            CreateTrafficPolicy,
            DeleteAddonInstance,
            DeleteAddonSubscription,
            DeleteAddressList,
            DeleteArchive,
            DeleteIngressPoint,
            DeleteRelay,
            DeleteRuleSet,
            DeleteTrafficPolicy,
            DeregisterMemberFromAddressList,
            RegisterMemberToAddressList,
            StartAddressListImportJob,
            StartArchiveExport,
            StartArchiveSearch,
            StopAddressListImportJob,
            StopArchiveExport,
            StopArchiveSearch,
            TagResource,
            UntagResource,
            UpdateArchive,
            UpdateIngressPoint,
            UpdateRelay,
            UpdateRuleSet,
            UpdateTrafficPolicy
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetAddonInstance], "AddonInstanceId"),
    Group::context(ops![GetAddonSubscription], "AddonSubscriptionId"),
    Group::context(
        ops![GetAddressList, ListAddressListImportJobs],
        "AddressListId",
    ),
    Group::context(ops![GetAddressListImportJob], "JobId"),
    Group::context(
        ops![GetArchive, ListArchiveExports, ListArchiveSearches],
        "ArchiveId",
    ),
    Group::context(ops![GetArchiveExport], "ExportId"),
    Group::deny(
        ops![
            GetArchiveMessage,
            GetArchiveMessageContent,
            GetArchiveSearchResults,
            ListMembersOfAddressList
        ],
        DenyReason::Content,
    ),
    Group::context(ops![GetArchiveSearch], "SearchId"),
    Group::deny(ops![GetIngressPoint, GetRelay], DenyReason::Secret),
    Group::context(ops![GetMemberOfAddressList], "AddressListId, Address"),
    Group::context(ops![GetRuleSet], "RuleSetId"),
    Group::context(ops![GetTrafficPolicy], "TrafficPolicyId"),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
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

define_overlay!("mailmanager", GROUPS, RESOURCES);
