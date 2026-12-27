use super::{Policy, reviewed, workspaces_thin_client_plans_1};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "workspaces-thin-client",
        workspaces_thin_client_plans_1::plans()?,
        &[
            (
                "CreateEnvironment DeleteDevice DeleteEnvironment DeregisterDevice TagResource UntagResource UpdateDevice UpdateEnvironment UpdateSoftwareSet",
                Policy::Mutating,
            ),
            ("GetSoftwareSet ListSoftwareSets", Policy::ReferenceData),
            ("ListTagsForResource", Policy::TagOnly),
        ],
    )
}
