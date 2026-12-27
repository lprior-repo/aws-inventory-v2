use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "opensearchmemory", &[
    inventory!(Region "ListSpaces", "spaces", Id::Arn("arn"), LowerNext,
    &["spaceId", "name", "status", "createdAt"]),
];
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
}
