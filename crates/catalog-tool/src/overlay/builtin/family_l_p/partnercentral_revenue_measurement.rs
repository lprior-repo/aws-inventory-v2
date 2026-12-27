use super::policy::{Group, Id, Input, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateMarketplaceRevenueShare,
            CreateMarketplaceRevenueShareAllocation,
            CreateRevenueAttribution,
            UpdateMarketplaceRevenueShare,
            StartRevenueAttributionAllocationsTask,
            TagResource,
            UntagResource,
            UpdateMarketplaceRevenueShareAllocation,
            UpdateRevenueAttribution
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![
            GetMarketplaceRevenueShare,
            ListMarketplaceRevenueShareAllocations
        ],
        "Catalog, ProductId",
    ),
    Group::context(
        ops![GetMarketplaceRevenueShareAllocation],
        "Catalog, ProductId, MarketplaceRevenueShareAllocationId",
    ),
    Group::context(ops![GetRevenueAttribution], "Catalog, Identifier"),
    Group::context(
        ops![GetRevenueAttributionAllocation],
        "Catalog, RevenueAttributionIdentifier, RevenueAttributionAllocationId",
    ),
    Group::context(
        ops![
            GetRevenueAttributionAllocationsTask,
            ListRevenueAttributionAllocations
        ],
        "Catalog, RevenueAttributionIdentifier",
    ),
    Group::context(ops![ListTagsForResource], "resourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource {
        fixed: &[Input::String("Catalog", "AWS")],
        ..Resource::account_inventory(
            "ListRevenueAttributions",
            "RevenueAttributionSummaries",
            Id::Arn("Arn"),
            Some(("NextToken", "NextToken")),
            &["Arn", "Id", "Name"],
            None,
        )
    },
    Resource {
        fixed: &[Input::String("Catalog", "AWS")],
        ..Resource::account_inventory(
            "ListMarketplaceRevenueShares",
            "MarketplaceRevenueShareSummaries",
            Id::Arn("Arn"),
            Some(("NextToken", "NextToken")),
            &["Id", "Catalog", "CreatedDate", "LastModifiedDate"],
            None,
        )
    },
];

define_overlay!("partnercentral-revenue-measurement", GROUPS, RESOURCES);
