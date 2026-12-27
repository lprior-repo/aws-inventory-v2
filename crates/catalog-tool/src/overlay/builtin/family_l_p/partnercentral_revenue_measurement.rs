use super::policy::{Group, Id, Input, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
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
};

const RESOURCES: &[Resource] = &[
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

define_overlay!("partnercentral-revenue-measurement", GROUPS, RESOURCES);
