use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CancelCapacityTask",
            "CancelOrder",
            "CreateOrder",
            "CreateOutpost",
            "CreatePrivateConnectivityConfig",
            "CreateQuote",
            "CreateRenewal",
            "CreateSite",
            "DeleteOutpost",
            "DeleteQuote",
            "DeleteSite",
            "StartCapacityTask",
            "StartConnection",
            "StartOutpostDecommission",
            "TagResource",
            "UntagResource",
            "UpdateOutpost",
            "UpdateQuote",
            "UpdateSite",
            "UpdateSiteAddress",
            "UpdateSiteRackPhysicalProperties",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &["GetCapacityTask"],
        "Expansion requires request context (CapacityTaskId, OutpostIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetCatalogItem"],
        "Expansion requires request context (CatalogItemId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetConnection"],
        "Expansion requires request context (ConnectionId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetOrder"],
        "Expansion requires request context (OrderId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetOutpostInstanceTypes", "GetPrivateConnectivityConfig"],
        "Expansion requires request context (OutpostId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "GetOutpostBillingInformation",
            "GetOutpostSupportedInstanceTypes",
            "GetRenewalPricing",
            "ListAssetInstances",
            "ListAssets",
        ],
        "Expansion requires request context (OutpostIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetQuote"],
        "Expansion requires request context (QuoteIdentifier); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetSiteAddress"],
        "Expansion requires request context (SiteId, AddressType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListBlockingInstancesForCapacityTask"],
        "Expansion requires request context (OutpostIdentifier, CapacityTaskId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "ListCapacityTasks",
            "ListCatalogItems",
            "ListOrderableInstanceTypes",
            "ListOrders",
            "ListQuotes",
        ],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource {
        operation: "ListOutposts",
        items: "Outposts",
        id: Id::Arn("OutpostArn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &[
            "OutpostArn",
            "OutpostId",
            "OwnerId",
            "SiteId",
            "Name",
            "LifeCycleStatus",
            "AvailabilityZoneId",
            "SiteArn",
            "SupportedHardwareType",
            "RackScalingType",
        ],
        tags: Some("Tags"),
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListSites",
        items: "Sites",
        id: Id::Arn("SiteArn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &[
            "SiteArn",
            "SiteId",
            "AccountId",
            "Name",
            "OperatingAddressStateOrRegion",
        ],
        tags: Some("Tags"),
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "GetOutpost",
        items: "Outpost",
        id: Id::Arn("OutpostArn"),
        scope: Scope::Region,
        tokens: None,
        query: &[
            "OutpostArn",
            "OutpostId",
            "OwnerId",
            "SiteId",
            "Name",
            "LifeCycleStatus",
            "AvailabilityZoneId",
            "SiteArn",
            "SupportedHardwareType",
            "RackScalingType",
        ],
        tags: Some("Tags"),
        bindings: &[("OutpostId", "ListOutposts", "OutpostId")],
        fixed: &[],
    },
    Resource {
        operation: "GetSite",
        items: "Site",
        id: Id::Arn("SiteArn"),
        scope: Scope::Region,
        tokens: None,
        query: &[
            "SiteArn",
            "SiteId",
            "AccountId",
            "Name",
            "OperatingAddressStateOrRegion",
        ],
        tags: Some("Tags"),
        bindings: &[("SiteId", "ListSites", "SiteId")],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("outposts", GROUPS, RESOURCES)
}
