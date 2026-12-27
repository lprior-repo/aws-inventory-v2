use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        arn_listing("ListManagedResources", "items", "arn", "nextToken")?,
        key_listing("ListZonalShifts", "items", "zonalShiftId", "nextToken")?,
    ])
}

reviewed_deferrals! {
    "CancelPracticeRun" => Requires(&["zonalShiftId"], "Cancel an in-progress practice run zonal shift in Amazon Application Recovery Controller."),
    "CancelZonalShift" => Requires(&["zonalShiftId"], "Cancel a zonal shift in Amazon Application Recovery Controller. To cancel the zonal shift, specify the zonal shift ID. A zonal shift can be one that you've started for a resource in your Amazon Web Services account in an Amazon…"),
    "CreatePracticeRunConfiguration" => Requires(&["resourceIdentifier", "outcomeAlarms"], "A practice run configuration for zonal autoshift is required when you enable zonal autoshift. A practice run configuration includes specifications for blocked dates and blocked time windows, and for Amazon CloudWatch alarms that…"),
    "DeletePracticeRunConfiguration" => Requires(&["resourceIdentifier"], "Deletes the practice run configuration for a resource. Before you can delete a practice run configuration for a resource., you must disable zonal autoshift for the resource. Practice runs must be configured for zonal autoshift to…"),
    "GetAutoshiftObserverNotificationStatus" => Output("status", "Returns the status of the autoshift observer notification. Autoshift observer notifications notify you through Amazon EventBridge when there is an autoshift event for zonal autoshift. The status can be ENABLED or DISABLED . When…"),
    "GetManagedResource" => Requires(&["resourceIdentifier"], "Get information about a resource that's been registered for zonal shifts with Amazon Application Recovery Controller in this Amazon Web Services Region. Resources that are registered for zonal shifts are managed resources in ARC.…"),
    "ListAutoshifts" => Output("items", "Returns the autoshifts for an Amazon Web Services Region. By default, the call returns only ACTIVE autoshifts. Optionally, you can specify the status parameter to return COMPLETED autoshifts."),
    "StartPracticeRun" => Requires(&["resourceIdentifier", "awayFrom", "comment"], "Start an on-demand practice run zonal shift in Amazon Application Recovery Controller. With zonal autoshift enabled, you can start an on-demand practice run to verify preparedness at any time. Amazon Web Services also runs…"),
    "StartZonalShift" => Requires(&["resourceIdentifier", "awayFrom", "expiresIn", "comment"], "You start a zonal shift to temporarily move load balancer traffic away from an Availability Zone in an Amazon Web Services Region, to help your application recover immediately, for example, from a developer's bad code deployment…"),
    "UpdateAutoshiftObserverNotificationStatus" => Requires(&["status"], "Update the status of autoshift observer notification. Autoshift observer notification enables you to be notified, through Amazon EventBridge, when there is an autoshift event for zonal autoshift. If the status is ENABLED , ARC…"),
    "UpdatePracticeRunConfiguration" => Requires(&["resourceIdentifier"], "Update a practice run configuration to change one or more of the following: add, change, or remove the blocking alarm; change the outcome alarm; or add, change, or remove blocking dates or time windows."),
    "UpdateZonalAutoshiftConfiguration" => Requires(&["resourceIdentifier", "zonalAutoshiftStatus"], "The zonal autoshift configuration for a resource includes the practice run configuration and the status for running autoshifts, zonal autoshift status. When a resource has a practice run configuration, ARC starts weekly zonal…"),
    "UpdateZonalShift" => Requires(&["zonalShiftId"], "Update an active zonal shift in Amazon Application Recovery Controller in your Amazon Web Services account. You can update a zonal shift to set a new expiration, or edit or replace the comment for the zonal shift."),
}
