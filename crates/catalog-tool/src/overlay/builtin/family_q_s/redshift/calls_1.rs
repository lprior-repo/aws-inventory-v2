use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "DescribeIntegrations",
        items: "Integrations",
        identity: ResourceIdentity::Arn("IntegrationArn"),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeScheduledActions",
        items: "ScheduledActions",
        identity: ResourceIdentity::Key(&["ScheduledActionName"]),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeSnapshotCopyGrants",
        items: "SnapshotCopyGrants",
        identity: ResourceIdentity::Key(&["SnapshotCopyGrantName"]),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeSnapshotSchedules",
        items: "SnapshotSchedules",
        identity: ResourceIdentity::Key(&["ScheduleIdentifier"]),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeUsageLimits",
        items: "UsageLimits",
        identity: ResourceIdentity::Key(&["UsageLimitId"]),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeInboundIntegrations",
        items: "InboundIntegrations",
        identity: ResourceIdentity::Arn("IntegrationArn"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeQev2IdcApplications",
        items: "Qev2IdcApplications",
        identity: ResourceIdentity::Arn("Qev2IdcApplicationArn"),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeDataSharesForProducer",
        items: "DataShares",
        identity: ResourceIdentity::Arn("DataShareArn"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeEndpointAuthorization",
        items: "EndpointAuthorizationList",
        identity: ResourceIdentity::Key(&["Grantor", "Grantee", "ClusterIdentifier"]),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeReservedNodeExchangeStatus",
        items: "ReservedNodeExchangeStatusDetails",
        identity: ResourceIdentity::Key(&["ReservedNodeExchangeRequestId"]),
        input: &[Input::Parent(
            "ReservedNodeId",
            "DescribeReservedNodes",
            "ReservedNodeId",
        )],
        ..Inventory::MARKER_REGION
    },
];
