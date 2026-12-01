use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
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
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &[
            "DescribeAsset",
            "DescribePackagingConfiguration",
            "DescribePackagingGroup",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (Id); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListTagsForResource"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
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
