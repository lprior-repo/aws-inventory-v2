use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreatePipe",
            "DeletePipe",
            "StartPipe",
            "StopPipe",
            "TagResource",
            "UntagResource",
            "UpdatePipe",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["DescribePipe"], "Name"),
    Group::context(&["ListTagsForResource"], "resourceArn"),
];

const RESOURCES: &[Resource] = &[Resource::regional_inventory(
    "ListPipes",
    "Pipes",
    Id::Arn("Arn"),
    Some(("NextToken", "NextToken")),
    &["Arn", "Name", "DesiredState", "CurrentState"],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("pipes", GROUPS, RESOURCES)
}
