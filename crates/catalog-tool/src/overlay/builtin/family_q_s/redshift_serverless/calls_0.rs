use super::super::construction::{Inventory, arn, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListNamespaces", "namespaces", "namespaceArn").lower(),
    arn("ListWorkgroups", "workgroups", "workgroupArn").lower(),
    arn("ListSnapshots", "snapshots", "snapshotArn").lower(),
    arn("ListEndpointAccess", "endpoints", "endpointArn").lower(),
    key(
        "ListScheduledActions",
        "scheduledActions",
        &["namespaceName", "scheduledActionName"],
    )
    .lower(),
    arn("ListUsageLimits", "usageLimits", "usageLimitArn").lower(),
    arn("ListReservations", "reservationsList", "reservationArn").lower(),
    key(
        "ListCustomDomainAssociations",
        "associations",
        &["customDomainName", "workgroupName"],
    )
    .lower(),
    key(
        "ListManagedWorkgroups",
        "managedWorkgroups",
        &["managedWorkgroupId"],
    )
    .lower(),
    key("ListRecoveryPoints", "recoveryPoints", &["recoveryPointId"]).lower(),
];
