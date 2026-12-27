use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "oam", &[
    inventory!(Region "ListLinks", "Items", Id::Arn("Arn"), Next, &["Arn", "Id", "SinkArn"]),
    inventory!(Region "ListSinks", "Items", Id::Arn("Arn"), Next, &["Arn", "Id", "Name"]),
];
    deny(DenyReason::Mutating) => [
        CreateLink, CreateSink, DeleteLink, DeleteSink, PutSinkPolicy, TagResource, UntagResource,
        UpdateLink,
    ],
    context("Identifier") => [GetLink, GetSink],
    context("SinkIdentifier") => [GetSinkPolicy, ListAttachedLinks],
    context("ResourceArn") => [ListTagsForResource],
}
