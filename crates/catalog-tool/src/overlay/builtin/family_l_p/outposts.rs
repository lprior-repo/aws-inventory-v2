use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CancelCapacityTask, CancelOrder, CreateOrder, CreateOutpost,
        CreatePrivateConnectivityConfig, CreateQuote, CreateRenewal, CreateSite, DeleteOutpost,
        DeleteQuote, DeleteSite, StartCapacityTask, StartConnection, StartOutpostDecommission,
        TagResource, UntagResource, UpdateOutpost, UpdateQuote, UpdateSite, UpdateSiteAddress,
        UpdateSiteRackPhysicalProperties,
    ],
    context("CapacityTaskId, OutpostIdentifier") => [GetCapacityTask],
    context("CatalogItemId") => [GetCatalogItem],
    context("ConnectionId") => [GetConnection],
    context("OrderId") => [GetOrder],
    context("OutpostId") => [GetOutpostInstanceTypes, GetPrivateConnectivityConfig],
    context("OutpostIdentifier") => [
        GetOutpostBillingInformation, GetOutpostSupportedInstanceTypes, GetRenewalPricing,
        ListAssetInstances, ListAssets,
    ],
    context("QuoteIdentifier") => [GetQuote],
    context("SiteId, AddressType") => [GetSiteAddress],
    context("OutpostIdentifier, CapacityTaskId") => [ListBlockingInstancesForCapacityTask],
    summary => [ListCapacityTasks, ListCatalogItems, ListOrderableInstanceTypes, ListOrders, ListQuotes],
    context("ResourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListOutposts", "Outposts", Id::Arn("OutpostArn"), Next,
        &[
            "OutpostArn", "OutpostId", "OwnerId", "SiteId", "Name", "LifeCycleStatus",
            "AvailabilityZoneId", "SiteArn", "SupportedHardwareType", "RackScalingType",
        ], tags: "Tags"),
    inventory!(Region "ListSites", "Sites", Id::Arn("SiteArn"), Next,
        &["SiteArn", "SiteId", "AccountId", "Name", "OperatingAddressStateOrRegion"], tags: "Tags"),
    Resource {
        bindings: &[("OutpostId", "ListOutposts", "OutpostId")],
        ..inventory!(Region "GetOutpost", "Outpost", Id::Arn("OutpostArn"), None,
            &[
                "OutpostArn", "OutpostId", "OwnerId", "SiteId", "Name", "LifeCycleStatus",
                "AvailabilityZoneId", "SiteArn", "SupportedHardwareType", "RackScalingType",
            ], tags: "Tags")
    },
    Resource {
        bindings: &[("SiteId", "ListSites", "SiteId")],
        ..inventory!(Region "GetSite", "Site", Id::Arn("SiteArn"), None,
            &["SiteArn", "SiteId", "AccountId", "Name", "OperatingAddressStateOrRegion"], tags: "Tags")
    },
];

define_overlay!("outposts", GROUPS, RESOURCES);
