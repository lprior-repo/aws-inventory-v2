use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            ConfigureLogs,
            CreateAsset,
            CreatePackagingConfiguration,
            CreatePackagingGroup,
            DeleteAsset,
            DeletePackagingConfiguration,
            DeletePackagingGroup,
            TagResource,
            UntagResource,
            UpdatePackagingGroup
        ],
        DenyReason::Mutating,
    ),
    Group::context(
        ops![
            DescribeAsset,
            DescribePackagingConfiguration,
            DescribePackagingGroup
        ],
        "Id",
    ),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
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

define_overlay!("mediapackage-vod", GROUPS, RESOURCES);
