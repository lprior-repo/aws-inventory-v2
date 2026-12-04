use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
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
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &[
            "GetMicrovm",
            "GetMicrovmImage",
            "GetMicrovmImageBuild",
            "GetMicrovmImageVersion",
            "ListMicrovmImageBuilds",
            "ListMicrovmImageVersions",
            "ListTags",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Image builds and versions require image identity/version context; microvm and customer-image summaries are the authorized resources.",
        ),
    },
    Group {
        operations: &[
            "ListManagedMicrovmImageVersions",
            "ListManagedMicrovmImages",
        ],
        class: OverlayClass::Deny(DenyReason::ReferenceData),
        reason: None,
    },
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
