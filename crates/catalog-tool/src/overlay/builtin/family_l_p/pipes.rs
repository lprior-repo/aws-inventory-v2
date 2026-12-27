use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreatePipe, DeletePipe, StartPipe, StopPipe, TagResource, UntagResource, UpdatePipe,
    ],
    context("Name") => [DescribePipe],
    context("resourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListPipes", "Pipes", Id::Arn("Arn"), Next,
    &["Arn", "Name", "DesiredState", "CurrentState"]),
];

define_overlay!("pipes", GROUPS, RESOURCES);
