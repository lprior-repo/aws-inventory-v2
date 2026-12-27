use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListNamespaces",
        items: "namespaces",
        identity: ResourceIdentity::Arn("namespaceArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListWorkgroups",
        items: "workgroups",
        identity: ResourceIdentity::Arn("workgroupArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListSnapshots",
        items: "snapshots",
        identity: ResourceIdentity::Arn("snapshotArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListEndpointAccess",
        items: "endpoints",
        identity: ResourceIdentity::Arn("endpointArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListScheduledActions",
        items: "scheduledActions",
        identity: ResourceIdentity::Key(&["namespaceName", "scheduledActionName"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListUsageLimits",
        items: "usageLimits",
        identity: ResourceIdentity::Arn("usageLimitArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListReservations",
        items: "reservationsList",
        identity: ResourceIdentity::Arn("reservationArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListCustomDomainAssociations",
        items: "associations",
        identity: ResourceIdentity::Key(&["customDomainName", "workgroupName"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListManagedWorkgroups",
        items: "managedWorkgroups",
        identity: ResourceIdentity::Key(&["managedWorkgroupId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListRecoveryPoints",
        items: "recoveryPoints",
        identity: ResourceIdentity::Key(&["recoveryPointId"]),
        ..Inventory::LOWER_NEXT_REGION
    },
];
