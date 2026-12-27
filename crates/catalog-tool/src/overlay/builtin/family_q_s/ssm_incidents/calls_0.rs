use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListResponsePlans",
        items: "responsePlanSummaries",
        identity: ResourceIdentity::Arn("arn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListReplicationSets",
        items: "replicationSetArns",
        identity: ResourceIdentity::Arn("$"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListIncidentRecords",
        items: "incidentRecordSummaries",
        identity: ResourceIdentity::Arn("arn"),
        ..Inventory::LOWER_NEXT_REGION
    },
];
