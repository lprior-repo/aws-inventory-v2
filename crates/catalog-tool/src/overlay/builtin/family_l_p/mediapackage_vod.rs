use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "mediapackage-vod", &[
    inventory!(Region "ListAssets", "Assets", Id::Arn("Arn"), Next,
        &["Arn", "Id", "PackagingGroupId", "ResourceId", "SourceArn"], tags: "Tags"),
    inventory!(Region "ListPackagingConfigurations", "PackagingConfigurations", Id::Arn("Arn"), Next,
        &["Arn", "Id", "PackagingGroupId"], tags: "Tags"),
    inventory!(Region "ListPackagingGroups", "PackagingGroups", Id::Arn("Arn"), Next,
        &["Arn", "DomainName", "Id"], tags: "Tags"),
];
    deny(DenyReason::Mutating) => [
        ConfigureLogs, CreateAsset, CreatePackagingConfiguration, CreatePackagingGroup, DeleteAsset,
        DeletePackagingConfiguration, DeletePackagingGroup, TagResource, UntagResource,
        UpdatePackagingGroup,
    ],
    context("Id") => [DescribeAsset, DescribePackagingConfiguration, DescribePackagingGroup],
    context("ResourceArn") => [ListTagsForResource],
}
