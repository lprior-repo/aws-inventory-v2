use super::policy::{Group, Id, Resource, compile};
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
    Group::context(&["GetCapacityTask"], "CapacityTaskId, OutpostIdentifier"),
    Group::context(&["GetCatalogItem"], "CatalogItemId"),
    Group::context(&["GetConnection"], "ConnectionId"),
    Group::context(&["GetOrder"], "OrderId"),
    Group::context(
        &["GetOutpostInstanceTypes", "GetPrivateConnectivityConfig"],
        "OutpostId",
    ),
    Group::context(
        &[
            "GetOutpostBillingInformation",
            "GetOutpostSupportedInstanceTypes",
            "GetRenewalPricing",
            "ListAssetInstances",
            "ListAssets",
        ],
        "OutpostIdentifier",
    ),
    Group::context(&["GetQuote"], "QuoteIdentifier"),
    Group::context(&["GetSiteAddress"], "SiteId, AddressType"),
    Group::context(
        &["ListBlockingInstancesForCapacityTask"],
        "OutpostIdentifier, CapacityTaskId",
    ),
    Group::summary(&[
        "ListCapacityTasks",
        "ListCatalogItems",
        "ListOrderableInstanceTypes",
        "ListOrders",
        "ListQuotes",
    ]),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListOutposts",
        "Outposts",
        Id::Arn("OutpostArn"),
        Some(("NextToken", "NextToken")),
        &[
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
        Some("Tags"),
    ),
    Resource::regional_inventory(
        "ListSites",
        "Sites",
        Id::Arn("SiteArn"),
        Some(("NextToken", "NextToken")),
        &[
            "SiteArn",
            "SiteId",
            "AccountId",
            "Name",
            "OperatingAddressStateOrRegion",
        ],
        Some("Tags"),
    ),
    Resource {
        bindings: &[("OutpostId", "ListOutposts", "OutpostId")],
        ..Resource::regional_inventory(
            "GetOutpost",
            "Outpost",
            Id::Arn("OutpostArn"),
            None,
            &[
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
            Some("Tags"),
        )
    },
    Resource {
        bindings: &[("SiteId", "ListSites", "SiteId")],
        ..Resource::regional_inventory(
            "GetSite",
            "Site",
            Id::Arn("SiteArn"),
            None,
            &[
                "SiteArn",
                "SiteId",
                "AccountId",
                "Name",
                "OperatingAddressStateOrRegion",
            ],
            Some("Tags"),
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("outposts", GROUPS, RESOURCES)
}
