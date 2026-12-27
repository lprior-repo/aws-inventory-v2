use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "BatchDescribeEntities",
            "CancelChangeSet",
            "DeleteResourcePolicy",
            "PutResourcePolicy",
            "StartAssessment",
            "StartChangeSet",
            "TagResource",
            "UntagResource",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "DescribeAssessment",
            "DescribeChangeSet",
            "DescribeEntity",
            "GetResourcePolicy",
            "ListAssessments",
            "ListChangeSets",
            "ListEntities",
            "ListTagsForResource",
        ],
        "Entity enumeration requires explicit EntityType dispatch across product, offer and authorization variants; a single fixed type would silently omit entity families.",
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("marketplace-catalog", GROUPS, &[])
}
