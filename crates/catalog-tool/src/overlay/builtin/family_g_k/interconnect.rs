use super::policy;

reviewed_service! {
    "interconnect", vec![regional!(ListConnections => "connections", arn("arn"), policy::NEXT_LOWER)?];
    defer "Connection summaries expose resource metadata, not activation keys. Partner environment/attach-point reference discovery and proposal-by-activation-key reads are not approved. ListAttachPoints requires environmentId from deferred ListEnvironments; attach points are provider reference data rather than owned inventory. ListEnvironments enumerates partner/provider reference data rather than resources owned by this account." => [
        DescribeConnectionProposal GetConnection GetEnvironment ListAttachPoints ListEnvironments
        ListTagsForResource
    ];
    Mutating => [
        AcceptConnectionProposal CreateConnection DeleteConnection TagResource UntagResource
        UpdateConnection
    ];
}
