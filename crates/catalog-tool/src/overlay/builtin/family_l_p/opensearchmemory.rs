use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    defer("Output contains secret-bearing memory or event content; no reviewed inventory projection is approved.") => [
        BatchGetEvent, GetEvent, GetMemory, GetSpace, SearchEvents, SearchMemories,
    ],
    defer("No ARN member or modeled identifiers provide a reviewed inventory identity.") => [
        ListEvents, ListMemories, ListTagsForResource,
    ],
    deny(DenyReason::Mutating) => [
        CreateEvent, CreateMemory, CreateSpace, DeleteEvent, DeleteMemory, DeleteSpace, TagResource,
        UntagResource, UpdateMemory, UpdateSpace,
    ],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListSpaces", "spaces", Id::Arn("arn"), LowerNext,
    &["spaceId", "name", "status", "createdAt"]),
];

define_overlay!("opensearchmemory", GROUPS, RESOURCES);
