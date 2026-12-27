use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::defer(
        &[
            "BatchGetEvent",
            "GetEvent",
            "GetMemory",
            "GetSpace",
            "SearchEvents",
            "SearchMemories",
        ],
        "Output contains secret-bearing memory or event content; no reviewed inventory projection is approved.",
    ),
    Group::defer(
        &["ListEvents", "ListMemories", "ListTagsForResource"],
        "No ARN member or modeled identifiers provide a reviewed inventory identity.",
    ),
    Group::deny(
        &[
            "CreateEvent",
            "CreateMemory",
            "CreateSpace",
            "DeleteEvent",
            "DeleteMemory",
            "DeleteSpace",
            "TagResource",
            "UntagResource",
            "UpdateMemory",
            "UpdateSpace",
        ],
        DenyReason::Mutating,
    ),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListSpaces",
    "spaces",
    Id::Arn("arn"),
    Some(("nextToken", "nextToken")),
    &["spaceId", "name", "status", "createdAt"],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("opensearchmemory", GROUPS, RESOURCES)
}
