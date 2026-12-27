service_decisions! {
    defer {}
    deny {
        Mutating => [
            RegisterNamespace, RejectDataShare, ResetClusterParameterGroup,
            RestoreTableFromClusterSnapshot, RevokeClusterSecurityGroupIngress,
            RevokeEndpointAccess, RevokeSnapshotAccess, UpdatePartnerStatus,
            ModifyAccountAttributes,
        ],
        Secret => [ResizeCluster, RestoreFromClusterSnapshot, ResumeCluster, RotateEncryptionKey],
    }
}
