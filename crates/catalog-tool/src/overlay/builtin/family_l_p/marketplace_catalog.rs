use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        BatchDescribeEntities, CancelChangeSet, DeleteResourcePolicy, PutResourcePolicy,
        StartAssessment, StartChangeSet, TagResource, UntagResource,
    ],
    defer("Entity enumeration requires explicit EntityType dispatch across product, offer and authorization variants; a single fixed type would silently omit entity families.") => [
        DescribeAssessment, DescribeChangeSet, DescribeEntity, GetResourcePolicy, ListAssessments,
        ListChangeSets, ListEntities, ListTagsForResource,
    ],
};

define_overlay!("marketplace-catalog", GROUPS, &[]);
