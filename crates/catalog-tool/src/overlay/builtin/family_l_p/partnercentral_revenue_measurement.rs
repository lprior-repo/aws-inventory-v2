use super::policy::{Group, Id, Input, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateMarketplaceRevenueShare",
            "CreateMarketplaceRevenueShareAllocation",
            "CreateRevenueAttribution",
            "UpdateMarketplaceRevenueShare",
            "StartRevenueAttributionAllocationsTask",
            "TagResource",
            "UntagResource",
            "UpdateMarketplaceRevenueShareAllocation",
            "UpdateRevenueAttribution",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &[
            "GetMarketplaceRevenueShare",
            "ListMarketplaceRevenueShareAllocations",
        ],
        "Catalog, ProductId",
    ),
    Group::context(
        &["GetMarketplaceRevenueShareAllocation"],
        "Catalog, ProductId, MarketplaceRevenueShareAllocationId",
    ),
    Group::context(&["GetRevenueAttribution"], "Catalog, Identifier"),
    Group::context(
        &["GetRevenueAttributionAllocation"],
        "Catalog, RevenueAttributionIdentifier, RevenueAttributionAllocationId",
    ),
    Group::context(
        &[
            "GetRevenueAttributionAllocationsTask",
            "ListRevenueAttributionAllocations",
        ],
        "Catalog, RevenueAttributionIdentifier",
    ),
    Group::context(&["ListTagsForResource"], "resourceArn"),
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("partnercentral-revenue-measurement", GROUPS, RESOURCES)
}
