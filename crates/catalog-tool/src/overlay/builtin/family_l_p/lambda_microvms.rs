use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "lambda-microvms", &[
    inventory!(Region "ListMicrovms", "items", Id::Key(&["microvmId"]), LowerNext,
        &["microvmId", "state", "imageArn"]),
    inventory!(Region "ListMicrovmImages", "items", Id::Arn("imageArn"), LowerNext,
        &["imageArn", "name", "state"]),
];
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
}
