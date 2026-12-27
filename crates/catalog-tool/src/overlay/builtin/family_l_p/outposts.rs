use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CancelCapacityTask,
            CancelOrder,
            CreateOrder,
            CreateOutpost,
            CreatePrivateConnectivityConfig,
            CreateQuote,
            CreateRenewal,
            CreateSite,
            DeleteOutpost,
            DeleteQuote,
            DeleteSite,
            StartCapacityTask,
            StartConnection,
            StartOutpostDecommission,
            TagResource,
            UntagResource,
            UpdateOutpost,
            UpdateQuote,
            UpdateSite,
            UpdateSiteAddress,
            UpdateSiteRackPhysicalProperties
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetCapacityTask], "CapacityTaskId, OutpostIdentifier"),
    Group::context(ops![GetCatalogItem], "CatalogItemId"),
    Group::context(ops![GetConnection], "ConnectionId"),
    Group::context(ops![GetOrder], "OrderId"),
    Group::context(
        ops![GetOutpostInstanceTypes, GetPrivateConnectivityConfig],
        "OutpostId",
    ),
    Group::context(
        ops![
            GetOutpostBillingInformation,
            GetOutpostSupportedInstanceTypes,
            GetRenewalPricing,
            ListAssetInstances,
            ListAssets
        ],
        "OutpostIdentifier",
    ),
    Group::context(ops![GetQuote], "QuoteIdentifier"),
    Group::context(ops![GetSiteAddress], "SiteId, AddressType"),
    Group::context(
        ops![ListBlockingInstancesForCapacityTask],
        "OutpostIdentifier, CapacityTaskId",
    ),
    Group::summary(ops![
        ListCapacityTasks,
        ListCatalogItems,
        ListOrderableInstanceTypes,
        ListOrders,
        ListQuotes
    ]),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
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

define_overlay!("outposts", GROUPS, RESOURCES);
