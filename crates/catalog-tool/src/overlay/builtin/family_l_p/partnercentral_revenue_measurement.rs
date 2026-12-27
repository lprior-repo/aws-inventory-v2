use super::policy::{Id, Input, Resource};
use crate::classes::DenyReason;

define_overlay! { "partnercentral-revenue-measurement", &[
    Resource {
        fixed: &[Input::String("Catalog", "AWS")],
        ..inventory!(Account "ListRevenueAttributions", "RevenueAttributionSummaries", Id::Arn("Arn"), Next,
            &["Arn", "Id", "Name"])
    },
    Resource {
        fixed: &[Input::String("Catalog", "AWS")],
        ..inventory!(Account "ListMarketplaceRevenueShares", "MarketplaceRevenueShareSummaries", Id::Arn("Arn"), Next,
            &["Id", "Catalog", "CreatedDate", "LastModifiedDate"])
    },
];
    deny(DenyReason::Mutating) => [
        CreateMarketplaceRevenueShare, CreateMarketplaceRevenueShareAllocation,
        CreateRevenueAttribution, UpdateMarketplaceRevenueShare,
        StartRevenueAttributionAllocationsTask, TagResource, UntagResource,
        UpdateMarketplaceRevenueShareAllocation, UpdateRevenueAttribution,
    ],
    context("Catalog, ProductId") => [
        GetMarketplaceRevenueShare, ListMarketplaceRevenueShareAllocations,
    ],
    context("Catalog, ProductId, MarketplaceRevenueShareAllocationId") => [
        GetMarketplaceRevenueShareAllocation,
    ],
    context("Catalog, Identifier") => [GetRevenueAttribution],
    context("Catalog, RevenueAttributionIdentifier, RevenueAttributionAllocationId") => [
        GetRevenueAttributionAllocation,
    ],
    context("Catalog, RevenueAttributionIdentifier") => [
        GetRevenueAttributionAllocationsTask, ListRevenueAttributionAllocations,
    ],
    context("resourceArn") => [ListTagsForResource],
}
