use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeTrails",
            OperationOverlay {
                fixed: [(path("includeShadowTrails")?, FixedValue::Boolean(false))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("TrailARN")?],
                ..super::regional_arn("trailList", "TrailARN", None)?
            },
        ),
        (
            "GetChannel",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("Channel", "ListChannels", "ChannelArn")?,
                queryable: vec![path("ChannelArn")?],
                ..super::regional_arn("$", "ChannelArn", None)?
            },
        ),
        (
            "GetEventDataStore",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("EventDataStore", "ListEventDataStores", "EventDataStoreArn")?,
                queryable: vec![path("EventDataStoreArn")?],
                ..super::regional_arn("$", "EventDataStoreArn", None)?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetTrail",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("Name", "DescribeTrails", "TrailARN")?,
                queryable: vec![path("TrailARN")?],
                ..super::regional_arn("Trail", "TrailARN", None)?
            },
        ),
        arn_listing("ListChannels", "Channels", "ChannelArn", "NextToken")?,
        (
            "ListDashboards",
            OperationOverlay {
                queryable: vec![path("DashboardArn")?],
                fixed: [(path("Type")?, FixedValue::String("CUSTOM".to_owned()))]
                    .into_iter()
                    .collect(),
                ..super::regional_arn(
                    "Dashboards",
                    "DashboardArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        arn_listing(
            "ListEventDataStores",
            "EventDataStores",
            "EventDataStoreArn",
            "NextToken",
        )?,
        key_listing("ListImports", "Imports", "ImportId", "NextToken")?,
        (
            "ListTrails",
            deferred(
                "ListTrails returns only trail name, ARN, and home Region and can include a multi-Region trail's shadow in every Region. DescribeTrails already enumerates full trail records with includeShadowTrails=false, so it is the nonduplicating regional trail source; keep this alias deferred.",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddTags",
    "CancelQuery",
    "CreateChannel",
    "CreateDashboard",
    "CreateEventDataStore",
    "CreateTrail",
    "DeleteChannel",
    "DeleteDashboard",
    "DeleteEventDataStore",
    "DeleteResourcePolicy",
    "DeleteTrail",
    "DeregisterOrganizationDelegatedAdmin",
    "DisableFederation",
    "EnableFederation",
    "GenerateQuery",
    "GetDashboard",
    "GetEventSelectors",
    "GetImport",
    "GetQueryResults",
    "GetResourcePolicy",
    "GetTrailStatus",
    "ListImportFailures",
    "ListInsightsData",
    "ListQueries",
    "ListTags",
    "PutInsightSelectors",
    "RemoveTags",
    "RestoreEventDataStore",
    "SearchSampleQueries",
    "StartDashboardRefresh",
    "StartEventDataStoreIngestion",
    "StartLogging",
    "StopEventDataStoreIngestion",
    "StopImport",
    "StopLogging",
    "UpdateChannel",
    "UpdateDashboard",
    "UpdateEventDataStore",
    "UpdateTrail",
];

reviewed_deferrals! {
    "DescribeQuery" => Output("QueryId, QueryString, QueryStatus, QueryStatistics, ErrorMessage, DeliveryS3Uri, DeliveryStatus, Prompt, EventDataStoreOwnerAccountId", "CloudTrail Lake will no longer be open to new customers starting May 31, 2026. If you would like to use CloudTrail Lake, sign up prior to that date. Existing customers can continue to use the service as normal. For more…"),
    "GetEventConfiguration" => Output("TrailARN, EventDataStoreArn, MaxEventSize, ContextKeySelectors, AggregationConfigurations", "Retrieves the current event configuration settings for the specified event data store or trail. The response includes maximum event size configuration, the context key selectors configured for the event data store, and any…"),
    "GetInsightSelectors" => Output("TrailARN, InsightSelectors, EventDataStoreArn, InsightsDestination", "Describes the settings for the Insights event selectors that you configured for your trail or event data store. GetInsightSelectors shows if CloudTrail Insights logging is enabled and which Insights types are configured with…"),
    "ListInsightsMetricData" => Requires(&["EventSource", "EventName", "InsightType"], "Returns Insights metrics data for trails that have enabled Insights. The request must include the EventSource , EventName , and InsightType parameters. If the InsightType is set to ApiErrorRateInsight , the request must also…"),
    "ListPublicKeys" => Output("PublicKeyList", "Returns all public keys whose private keys were used to sign the digest files within the specified time range. The public key is needed to validate digest files that were signed with its corresponding private key. CloudTrail uses…"),
    "LookupEvents" => Output("Events", "Looks up management events or CloudTrail Insights events that are captured by CloudTrail. You can look up events that occurred in a Region within the last 90 days. LookupEvents returns recent Insights events for trails that…"),
    "PutEventConfiguration" => Output("TrailARN, EventDataStoreArn, MaxEventSize, ContextKeySelectors, AggregationConfigurations", "Updates the event configuration settings for the specified event data store or trail. This operation supports updating the maximum event size, adding or modifying context key selectors for event data store, and configuring…"),
    "PutEventSelectors" => Requires(&["TrailName"], "Configures event selectors (also referred to as basic event selectors ) or advanced event selectors for your trail. You can use either AdvancedEventSelectors or EventSelectors , but not both. If you apply AdvancedEventSelectors…"),
    "PutResourcePolicy" => Requires(&["ResourceArn", "ResourcePolicy"], "Attaches a resource-based permission policy to a CloudTrail event data store, dashboard, or channel. For more information about resource-based policies, see CloudTrail resource-based policy examples in the CloudTrail User Guide ."),
    "RegisterOrganizationDelegatedAdmin" => Requires(&["MemberAccountId"], "Registers an organization’s member account as the CloudTrail delegated administrator ."),
    "StartImport" => Output("ImportId, Destinations, ImportSource, StartEventTime, EndEventTime, ImportStatus, CreatedTimestamp, UpdatedTimestamp", "CloudTrail Lake will no longer be open to new customers starting May 31, 2026. If you would like to use CloudTrail Lake, sign up prior to that date. Existing customers can continue to use the service as normal. For more…"),
    "StartQuery" => Output("QueryId, EventDataStoreOwnerAccountId", "CloudTrail Lake will no longer be open to new customers starting May 31, 2026. If you would like to use CloudTrail Lake, sign up prior to that date. Existing customers can continue to use the service as normal. For more…"),
}
