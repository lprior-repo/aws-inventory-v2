use super::policy;

reviewed_service! {
    "internetmonitor", vec![
        regional!(ListMonitors => "Monitors", arn("MonitorArn"), policy::NEXT)?,
        (
            "GetMonitor",
            policy::tagged_bound_listing(
                "$",
                policy::arn("MonitorArn")?,
                None,
                ("MonitorName", "ListMonitors", "MonitorName"),
                "Tags",
                &["MonitorArn"],
            )?,
        ),
    ];
    defer "Monitor metadata is approved with a name-bound detail call. Query-result data is denied; health/internet events and query lifecycle are not approved resource discovery. ListHealthEvents requires MonitorName from callable ListMonitors but returns health-event records, not owned resources. ListInternetEvents returns internet-event records, not owned resources." => [
        GetHealthEvent GetInternetEvent GetQueryStatus ListHealthEvents ListInternetEvents
        ListTagsForResource
    ];
    Mutating => [
        CreateMonitor DeleteMonitor StartQuery StopQuery TagResource UntagResource UpdateMonitor
    ];
    Content => [GetQueryResults];
}
