use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "ConfigureLogs",
            "CreateAsset",
            "CreatePackagingConfiguration",
            "CreatePackagingGroup",
            "DeleteAsset",
            "DeletePackagingConfiguration",
            "DeletePackagingGroup",
            "TagResource",
            "UntagResource",
            "UpdatePackagingGroup",
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        &[
            "DescribeAsset",
            "DescribePackagingConfiguration",
            "DescribePackagingGroup",
        ],
        "Id",
    ),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListAssets",
        "Assets",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Id", "PackagingGroupId", "ResourceId", "SourceArn"],
        Some("Tags"),
    ),
    Resource::regional_inventory(
        "ListPackagingConfigurations",
        "PackagingConfigurations",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Id", "PackagingGroupId"],
        Some("Tags"),
    ),
    Resource::regional_inventory(
        "ListPackagingGroups",
        "PackagingGroups",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "DomainName", "Id"],
        Some("Tags"),
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mediapackage-vod", GROUPS, RESOURCES)
}
