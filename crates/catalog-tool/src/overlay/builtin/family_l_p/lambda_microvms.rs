use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateMicrovmAuthToken, CreateMicrovmImage, CreateMicrovmShellAuthToken, DeleteMicrovmImage,
        DeleteMicrovmImageVersion, ResumeMicrovm, RunMicrovm, SuspendMicrovm, TagResource,
        TerminateMicrovm, UntagResource, UpdateMicrovmImage, UpdateMicrovmImageVersion,
    ],
    defer("Image builds and versions require image identity/version context; microvm and customer-image summaries are the authorized resources.") => [
        GetMicrovm, GetMicrovmImage, GetMicrovmImageBuild, GetMicrovmImageVersion,
        ListMicrovmImageBuilds, ListMicrovmImageVersions, ListTags,
    ],
    deny(DenyReason::ReferenceData) => [ListManagedMicrovmImageVersions, ListManagedMicrovmImages],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListMicrovms", "items", Id::Key(&["microvmId"]), LowerNext,
        &["microvmId", "state", "imageArn"]),
    inventory!(Region "ListMicrovmImages", "items", Id::Arn("imageArn"), LowerNext,
        &["imageArn", "name", "state"]),
];

define_overlay!("lambda-microvms", GROUPS, RESOURCES);
