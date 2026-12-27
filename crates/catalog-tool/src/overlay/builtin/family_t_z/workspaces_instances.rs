use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "workspaces-instances",
        super::rows::compiled(super::workspaces_instances_plans_1::ROWS)?,
        &[
            (
                "AssociateVolume CreateVolume CreateWorkspaceInstance DeleteVolume DeleteWorkspaceInstance DisassociateVolume ModifyVolume TagResource UntagResource",
                Policy::Mutating,
            ),
            ("ListInstanceTypes ListRegions", Policy::ReferenceData),
            ("ListTagsForResource", Policy::TagOnly),
        ],
    )
}
