use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "pipes", &[
    inventory!(Region "ListPipes", "Pipes", Id::Arn("Arn"), Next,
    &["Arn", "Name", "DesiredState", "CurrentState"]),
];
    deny(DenyReason::Mutating) => [
        CreatePipe, DeletePipe, StartPipe, StopPipe, TagResource, UntagResource, UpdatePipe,
    ],
    context("Name") => [DescribePipe],
    context("resourceArn") => [ListTagsForResource],
}
