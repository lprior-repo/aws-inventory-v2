use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        ConfigureLogs, CreateAsset, CreatePackagingConfiguration, CreatePackagingGroup, DeleteAsset,
        DeletePackagingConfiguration, DeletePackagingGroup, TagResource, UntagResource,
        UpdatePackagingGroup,
    ],
    context("Id") => [DescribeAsset, DescribePackagingConfiguration, DescribePackagingGroup],
    context("ResourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListAssets", "Assets", Id::Arn("Arn"), Next,
        &["Arn", "Id", "PackagingGroupId", "ResourceId", "SourceArn"], tags: "Tags"),
    inventory!(Region "ListPackagingConfigurations", "PackagingConfigurations", Id::Arn("Arn"), Next,
        &["Arn", "Id", "PackagingGroupId"], tags: "Tags"),
    inventory!(Region "ListPackagingGroups", "PackagingGroups", Id::Arn("Arn"), Next,
        &["Arn", "DomainName", "Id"], tags: "Tags"),
];

define_overlay!("mediapackage-vod", GROUPS, RESOURCES);
