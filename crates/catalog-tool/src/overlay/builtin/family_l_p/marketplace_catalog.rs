use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
            "BatchDescribeEntities",
            "CancelChangeSet",
            "DeleteResourcePolicy",
            "PutResourcePolicy",
            "StartAssessment",
            "StartChangeSet",
            "TagResource",
            "UntagResource",
        ],
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &[
            "DescribeAssessment",
            "DescribeChangeSet",
            "DescribeEntity",
            "GetResourcePolicy",
            "ListAssessments",
            "ListChangeSets",
            "ListEntities",
            "ListTagsForResource",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Entity enumeration requires explicit EntityType dispatch across product, offer and authorization variants; a single fixed type would silently omit entity families.",
        ),
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("marketplace-catalog", GROUPS, &[])
}
