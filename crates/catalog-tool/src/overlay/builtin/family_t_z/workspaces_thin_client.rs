use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "workspaces-thin-client",
        super::rows::compiled(super::workspaces_thin_client_plans_1::ROWS)?,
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
