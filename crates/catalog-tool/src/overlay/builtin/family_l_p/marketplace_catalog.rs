use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            BatchDescribeEntities,
            CancelChangeSet,
            DeleteResourcePolicy,
            PutResourcePolicy,
            StartAssessment,
            StartChangeSet,
            TagResource,
            UntagResource
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        ops![
            DescribeAssessment,
            DescribeChangeSet,
            DescribeEntity,
            GetResourcePolicy,
            ListAssessments,
            ListChangeSets,
            ListEntities,
            ListTagsForResource
        ],
        "Entity enumeration requires explicit EntityType dispatch across product, offer and authorization variants; a single fixed type would silently omit entity families.",
    ),
];

define_overlay!("marketplace-catalog", GROUPS, &[]);
