use super::super::construction::{Input, Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("DescribeIntegrations", "Integrations", "IntegrationArn")
        .marker()
        .tags("Tags"),
    key(
        "DescribeScheduledActions",
        "ScheduledActions",
        &["ScheduledActionName"],
    )
    .marker(),
    key(
        "DescribeSnapshotCopyGrants",
        "SnapshotCopyGrants",
        &["SnapshotCopyGrantName"],
    )
    .marker()
    .tags("Tags"),
    key(
        "DescribeSnapshotSchedules",
        "SnapshotSchedules",
        &["ScheduleIdentifier"],
    )
    .marker()
    .tags("Tags"),
    key("DescribeUsageLimits", "UsageLimits", &["UsageLimitId"])
        .marker()
        .tags("Tags"),
    arn(
        "DescribeInboundIntegrations",
        "InboundIntegrations",
        "IntegrationArn",
    )
    .marker(),
    arn(
        "DescribeQev2IdcApplications",
        "Qev2IdcApplications",
        "Qev2IdcApplicationArn",
    )
    .marker()
    .tags("Tags"),
    arn(
        "DescribeDataSharesForProducer",
        "DataShares",
        "DataShareArn",
    )
    .marker(),
    key(
        "DescribeEndpointAuthorization",
        "EndpointAuthorizationList",
        &["Grantor", "Grantee", "ClusterIdentifier"],
    )
    .marker(),
    key(
        "DescribeReservedNodeExchangeStatus",
        "ReservedNodeExchangeStatusDetails",
        &["ReservedNodeExchangeRequestId"],
    )
    .marker()
    .input(&[Input::Parent(
        "ReservedNodeId",
        "DescribeReservedNodes",
        "ReservedNodeId",
    )]),
];
