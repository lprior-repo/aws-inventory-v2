use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateLink,
            CreateSink,
            DeleteLink,
            DeleteSink,
            PutSinkPolicy,
            TagResource,
            UntagResource,
            UpdateLink
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetLink, GetSink], "Identifier"),
    Group::context(ops![GetSinkPolicy, ListAttachedLinks], "SinkIdentifier"),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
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

define_overlay!("oam", GROUPS, RESOURCES);
