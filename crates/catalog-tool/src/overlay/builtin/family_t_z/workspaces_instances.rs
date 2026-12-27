use super::{Policy, reviewed, workspaces_instances_plans_1};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "workspaces-instances",
        workspaces_instances_plans_1::plans()?,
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
