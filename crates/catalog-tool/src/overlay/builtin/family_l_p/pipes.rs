use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreatePipe,
            DeletePipe,
            StartPipe,
            StopPipe,
            TagResource,
            UntagResource,
            UpdatePipe
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![DescribePipe], "Name"),
    Group::context(ops![ListTagsForResource], "resourceArn"),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListPipes",
    "Pipes",
    Id::Arn("Arn"),
    Some(("NextToken", "NextToken")),
    &["Arn", "Name", "DesiredState", "CurrentState"],
    None,
)];

define_overlay!("pipes", GROUPS, RESOURCES);
