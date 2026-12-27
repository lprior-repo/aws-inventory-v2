use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateAddonInstance, CreateAddonSubscription, CreateAddressList, CreateAddressListImportJob,
        CreateArchive, CreateIngressPoint, CreateRelay, CreateRuleSet, CreateTrafficPolicy,
        DeleteAddonInstance, DeleteAddonSubscription, DeleteAddressList, DeleteArchive,
        DeleteIngressPoint, DeleteRelay, DeleteRuleSet, DeleteTrafficPolicy,
        DeregisterMemberFromAddressList, RegisterMemberToAddressList, StartAddressListImportJob,
        StartArchiveExport, StartArchiveSearch, StopAddressListImportJob, StopArchiveExport,
        StopArchiveSearch, TagResource, UntagResource, UpdateArchive, UpdateIngressPoint,
        UpdateRelay, UpdateRuleSet, UpdateTrafficPolicy,
    ],
    context("AddonInstanceId") => [GetAddonInstance],
    context("AddonSubscriptionId") => [GetAddonSubscription],
    context("AddressListId") => [GetAddressList, ListAddressListImportJobs],
    context("JobId") => [GetAddressListImportJob],
    context("ArchiveId") => [GetArchive, ListArchiveExports, ListArchiveSearches],
    context("ExportId") => [GetArchiveExport],
    deny(DenyReason::Content) => [
        GetArchiveMessage, GetArchiveMessageContent, GetArchiveSearchResults,
        ListMembersOfAddressList,
    ],
    context("SearchId") => [GetArchiveSearch],
    deny(DenyReason::Secret) => [GetIngressPoint, GetRelay],
    context("AddressListId, Address") => [GetMemberOfAddressList],
    context("RuleSetId") => [GetRuleSet],
    context("TrafficPolicyId") => [GetTrafficPolicy],
    context("ResourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListAddonInstances", "AddonInstances", Id::Arn("AddonInstanceArn"), Next,
        &["AddonInstanceArn", "AddonInstanceId", "AddonSubscriptionId", "AddonName"]),
    inventory!(Region "ListAddonSubscriptions", "AddonSubscriptions", Id::Arn("AddonSubscriptionArn"), Next,
        &["AddonSubscriptionArn", "AddonSubscriptionId", "AddonName"]),
    inventory!(Region "ListAddressLists", "AddressLists", Id::Arn("AddressListArn"), Next,
        &["AddressListArn", "AddressListId", "AddressListName"]),
    inventory!(Region "ListArchives", "Archives", Id::Key(&["ArchiveId"]), Next,
        &["ArchiveId", "ArchiveName", "ArchiveState"]),
    inventory!(Region "ListIngressPoints", "IngressPoints", Id::Key(&["IngressPointId"]), Next,
        &["IngressPointId", "IngressPointName", "Status", "Type"]),
    inventory!(Region "ListRelays", "Relays", Id::Key(&["RelayId"]), Next,
        &["RelayId", "RelayName"]),
    inventory!(Region "ListRuleSets", "RuleSets", Id::Key(&["RuleSetId"]), Next,
        &["RuleSetId", "RuleSetName"]),
    inventory!(Region "ListTrafficPolicies", "TrafficPolicies", Id::Key(&["TrafficPolicyId"]), Next,
        &["TrafficPolicyId", "TrafficPolicyName"]),
];

define_overlay!("mailmanager", GROUPS, RESOURCES);
