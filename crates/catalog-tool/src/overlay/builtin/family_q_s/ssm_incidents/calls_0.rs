use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListResponsePlans",
        "responsePlanSummaries",
        "arn",
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::arn(
        "ListReplicationSets",
        "replicationSetArns",
        "$",
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::arn(
        "ListIncidentRecords",
        "incidentRecordSummaries",
        "arn",
        Inventory::LOWER_NEXT_REGION,
    ),
];
