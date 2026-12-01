use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
            "BatchGetEvent",
            "GetEvent",
            "GetMemory",
            "GetSpace",
            "SearchEvents",
            "SearchMemories",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Output contains secret-bearing memory or event content; no reviewed inventory projection is approved.",
        ),
    },
    Group {
        operations: &["ListEvents", "ListMemories", "ListTagsForResource"],
        class: OverlayClass::Defer,
        reason: Some("No ARN member or modeled identifiers provide a reviewed inventory identity."),
    },
    Group {
        operations: &[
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
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
];

const RESOURCES: &[Resource] = &[Resource {
    operation: "ListSpaces",
    items: "spaces",
    id: Id::Arn("arn"),
    scope: Scope::Region,
    tokens: Some(("nextToken", "nextToken")),
    query: &["spaceId", "name", "status", "createdAt"],
    tags: None,
    bindings: &[],
    fixed: &[],
}];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("opensearchmemory", GROUPS, RESOURCES)
}
