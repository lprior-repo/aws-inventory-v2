use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateLink",
            "CreateSink",
            "DeleteLink",
            "DeleteSink",
            "PutSinkPolicy",
            "TagResource",
            "UntagResource",
            "UpdateLink",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetLink", "GetSink"], "Identifier"),
    Group::context(&["GetSinkPolicy", "ListAttachedLinks"], "SinkIdentifier"),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListLinks",
        "Items",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Id", "SinkArn"],
        None,
    ),
    Resource::regional_inventory(
        "ListSinks",
        "Items",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Id", "Name"],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("oam", GROUPS, RESOURCES)
}
