service_decisions! {
    defer {}
    deny {
        Mutating => [
            AcceptResourceShareInvitation, AssociateResourceShare, AssociateResourceSharePermission,
            CreatePermission, CreatePermissionVersion, CreateResourceShare, DeletePermission,
            DeletePermissionVersion, DeleteResourceShare, DisassociateResourceShare,
            DisassociateResourceSharePermission, EnableSharingWithAwsOrganization,
            RejectResourceShareInvitation, ReplacePermissionAssociations,
            SetDefaultPermissionVersion, TagResource, UntagResource, UpdatePermission,
            UpdateResourceShare,
        ],
        ReferenceData => [ListResourceTypes],
    }
}
