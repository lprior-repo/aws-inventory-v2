use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateMicrovmAuthToken",
            "CreateMicrovmImage",
            "CreateMicrovmShellAuthToken",
            "DeleteMicrovmImage",
            "DeleteMicrovmImageVersion",
            "ResumeMicrovm",
            "RunMicrovm",
            "SuspendMicrovm",
            "TagResource",
            "TerminateMicrovm",
            "UntagResource",
            "UpdateMicrovmImage",
            "UpdateMicrovmImageVersion",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "GetMicrovm",
            "GetMicrovmImage",
            "GetMicrovmImageBuild",
            "GetMicrovmImageVersion",
            "ListMicrovmImageBuilds",
            "ListMicrovmImageVersions",
            "ListTags",
        ],
        "Image builds and versions require image identity/version context; microvm and customer-image summaries are the authorized resources.",
    ),
    Group::deny(
        &[
            "ListManagedMicrovmImageVersions",
            "ListManagedMicrovmImages",
        ],
        DenyReason::ReferenceData,
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListMicrovms",
        "items",
        Id::Key(&["microvmId"]),
        Some(("nextToken", "nextToken")),
        &["microvmId", "state", "imageArn"],
        None,
    ),
    Resource::regional_inventory(
        "ListMicrovmImages",
        "items",
        Id::Arn("imageArn"),
        Some(("nextToken", "nextToken")),
        &["imageArn", "name", "state"],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("lambda-microvms", GROUPS, RESOURCES)
}
