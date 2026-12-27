use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "DescribeClusterSnapshots",
        items: "Snapshots",
        identity: ResourceIdentity::Arn("SnapshotArn"),
        tags: Some("Tags"),
        queryable: &["ClusterIdentifier"],
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeClusterParameterGroups",
        items: "ParameterGroups",
        identity: ResourceIdentity::Key(&["ParameterGroupName"]),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeClusterSecurityGroups",
        items: "ClusterSecurityGroups",
        identity: ResourceIdentity::Key(&["ClusterSecurityGroupName"]),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeClusterSubnetGroups",
        items: "ClusterSubnetGroups",
        identity: ResourceIdentity::Key(&["ClusterSubnetGroupName"]),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeHsmClientCertificates",
        items: "HsmClientCertificates",
        identity: ResourceIdentity::Key(&["HsmClientCertificateIdentifier"]),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeHsmConfigurations",
        items: "HsmConfigurations",
        identity: ResourceIdentity::Key(&["HsmConfigurationIdentifier"]),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeEventSubscriptions",
        items: "EventSubscriptionsList",
        identity: ResourceIdentity::Key(&["CustSubscriptionId"]),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeReservedNodes",
        items: "ReservedNodes",
        identity: ResourceIdentity::Key(&["ReservedNodeId"]),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeEndpointAccess",
        items: "EndpointAccessList",
        identity: ResourceIdentity::Key(&["EndpointName"]),
        ..Inventory::MARKER_REGION
    },
    Inventory {
        operation: "DescribeRedshiftIdcApplications",
        items: "RedshiftIdcApplications",
        identity: ResourceIdentity::Arn("RedshiftIdcApplicationArn"),
        tags: Some("Tags"),
        ..Inventory::MARKER_REGION
    },
];
