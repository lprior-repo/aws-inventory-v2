service_decisions! {
    defer {
        DescribeTableRestoreStatus => "Required selectors ClusterIdentifier or TableRestoreRequestId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling. Pinned purpose: Gets the status of a table restore request.",
        DescribeAccountAttributes => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AccountAttributes. Pinned request/ownership contract: Returns a list of attributes attached to an account",
    }
    deny {
        Mutating => [
            AcceptReservedNodeExchange, AddPartner, AssociateDataShareConsumer,
            AuthorizeClusterSecurityGroupIngress, BatchDeleteClusterSnapshots,
            BatchModifyClusterSnapshots, CancelResize, CopyClusterSnapshot,
            CreateAuthenticationProfile, CreateClusterParameterGroup, CreateClusterSecurityGroup,
            CreateClusterSnapshot, CreateClusterSubnetGroup, CreateCustomDomainAssociation,
            CreateEndpointAccess, CreateEventSubscription, CreateHsmClientCertificate,
            CreateHsmConfiguration, CreateIntegration, CreateQev2IdcApplication,
            CreateRedshiftIdcApplication, CreateScheduledAction, CreateSnapshotCopyGrant,
            CreateSnapshotSchedule, CreateTags, CreateUsageLimit, DeleteAuthenticationProfile,
            DeleteClusterParameterGroup, DeleteClusterSecurityGroup, DeleteClusterSnapshot,
            DeleteClusterSubnetGroup, DeleteCustomDomainAssociation, DeleteEndpointAccess,
            DeleteEventSubscription, DeleteHsmClientCertificate, DeleteHsmConfiguration,
            DeleteIntegration, DeletePartner, DeleteQev2IdcApplication,
            DeleteRedshiftIdcApplication, DeleteResourcePolicy, DeleteScheduledAction,
            DeleteSnapshotCopyGrant, DeleteSnapshotSchedule, DeleteTags, DeleteUsageLimit,
            DeregisterNamespace,
        ],
        Secret => [CreateCluster, DeleteCluster, DescribeAuthenticationProfiles],
    }
}
