use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AcceptResourceShareInvitation",
                "AssociateResourceShare",
                "AssociateResourceSharePermission",
                "CreatePermission",
                "CreatePermissionVersion",
                "CreateResourceShare",
                "DeletePermission",
                "DeletePermissionVersion",
                "DeleteResourceShare",
                "DisassociateResourceShare",
                "DisassociateResourceSharePermission",
                "EnableSharingWithAwsOrganization",
                "RejectResourceShareInvitation",
                "ReplacePermissionAssociations",
                "SetDefaultPermissionVersion",
                "TagResource",
                "UntagResource",
                "UpdatePermission",
                "UpdateResourceShare",
            ],
        ),
        (DenyReason::ReferenceData, &["ListResourceTypes"]),
    ],
};
