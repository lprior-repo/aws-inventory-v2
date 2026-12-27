use super::super::construction::{Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListResponsePlans", "responsePlanSummaries", "arn").lower(),
    arn("ListReplicationSets", "replicationSetArns", "$").lower(),
    arn("ListIncidentRecords", "incidentRecordSummaries", "arn").lower(),
];
