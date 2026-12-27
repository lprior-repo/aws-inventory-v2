use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateMicrovmAuthToken,
            CreateMicrovmImage,
            CreateMicrovmShellAuthToken,
            DeleteMicrovmImage,
            DeleteMicrovmImageVersion,
            ResumeMicrovm,
            RunMicrovm,
            SuspendMicrovm,
            TagResource,
            TerminateMicrovm,
            UntagResource,
            UpdateMicrovmImage,
            UpdateMicrovmImageVersion
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        ops![
            GetMicrovm,
            GetMicrovmImage,
            GetMicrovmImageBuild,
            GetMicrovmImageVersion,
            ListMicrovmImageBuilds,
            ListMicrovmImageVersions,
            ListTags
        ],
        "Image builds and versions require image identity/version context; microvm and customer-image summaries are the authorized resources.",
    ),
    Group::deny(
        ops![ListManagedMicrovmImageVersions, ListManagedMicrovmImages],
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

define_overlay!("lambda-microvms", GROUPS, RESOURCES);
