use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateLink, CreateSink, DeleteLink, DeleteSink, PutSinkPolicy, TagResource, UntagResource,
        UpdateLink,
    ],
    context("Identifier") => [GetLink, GetSink],
    context("SinkIdentifier") => [GetSinkPolicy, ListAttachedLinks],
    context("ResourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListLinks", "Items", Id::Arn("Arn"), Next, &["Arn", "Id", "SinkArn"]),
    inventory!(Region "ListSinks", "Items", Id::Arn("Arn"), Next, &["Arn", "Id", "Name"]),
];

define_overlay!("oam", GROUPS, RESOURCES);
