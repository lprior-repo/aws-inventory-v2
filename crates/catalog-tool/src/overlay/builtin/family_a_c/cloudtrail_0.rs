use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeQuery",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is QueryId, QueryString, QueryStatus, QueryStatistics, ErrorMessage, DeliveryS3Uri, DeliveryStatus, Prompt, EventDataStoreOwnerAccountId; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: CloudTrail Lake will no longer be open to new customers starting May 31, 2026. If you would like to use CloudTrail Lake, sign up prior to that date. Existing customers can continue to use the service as normal. For more…",
            ),
        ),
        (
            "DescribeTrails",
            OperationOverlay {
                fixed: [(path("includeShadowTrails")?, FixedValue::Boolean(false))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("TrailARN")?],
                ..read(
                    "trailList",
                    Identity::Arn(path("TrailARN")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetChannel",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("Channel")?,
                    Binding::From {
                        operation: name("ListChannels")?,
                        path: path("ChannelArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("ChannelArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("ChannelArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetEventConfiguration",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is TrailARN, EventDataStoreArn, MaxEventSize, ContextKeySelectors, AggregationConfigurations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Retrieves the current event configuration settings for the specified event data store or trail. The response includes maximum event size configuration, the context key selectors configured for the event data store, and any…",
            ),
        ),
        (
            "GetEventDataStore",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("EventDataStore")?,
                    Binding::From {
                        operation: name("ListEventDataStores")?,
                        path: path("EventDataStoreArn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("EventDataStoreArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("EventDataStoreArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetInsightSelectors",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is TrailARN, InsightSelectors, EventDataStoreArn, InsightsDestination; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Describes the settings for the Insights event selectors that you configured for your trail or event data store. GetInsightSelectors shows if CloudTrail Insights logging is enabled and which Insights types are configured with…",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetTrail",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("Name")?,
                    Binding::From {
                        operation: name("DescribeTrails")?,
                        path: path("TrailARN")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("TrailARN")?],
                ..read(
                    "Trail",
                    Identity::Arn(path("TrailARN")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListChannels",
            OperationOverlay {
                queryable: vec![path("ChannelArn")?],
                ..read(
                    "Channels",
                    Identity::Arn(path("ChannelArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListDashboards",
            OperationOverlay {
                queryable: vec![path("DashboardArn")?],
                fixed: [(path("Type")?, FixedValue::String("CUSTOM".to_owned()))]
                    .into_iter()
                    .collect(),
                ..read(
                    "Dashboards",
                    Identity::Arn(path("DashboardArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListEventDataStores",
            OperationOverlay {
                queryable: vec![path("EventDataStoreArn")?],
                ..read(
                    "EventDataStores",
                    Identity::Arn(path("EventDataStoreArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListImports",
            OperationOverlay {
                queryable: vec![path("ImportId")?],
                ..read(
                    "Imports",
                    Identity::Key(vec![path("ImportId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListInsightsMetricData",
            deferred_missing_binding(
                &["EventSource", "EventName", "InsightType"],
                "Returns Insights metrics data for trails that have enabled Insights. The request must include the EventSource , EventName , and InsightType parameters. If the InsightType is set to ApiErrorRateInsight , the request must also…",
            ),
        ),
        (
            "ListPublicKeys",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is PublicKeyList; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns all public keys whose private keys were used to sign the digest files within the specified time range. The public key is needed to validate digest files that were signed with its corresponding private key. CloudTrail uses…",
            ),
        ),
        (
            "ListTrails",
            deferred(
                "ListTrails returns only trail name, ARN, and home Region and can include a multi-Region trail's shadow in every Region. DescribeTrails already enumerates full trail records with includeShadowTrails=false, so it is the nonduplicating regional trail source; keep this alias deferred.",
            ),
        ),
        (
            "LookupEvents",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is Events; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Looks up management events or CloudTrail Insights events that are captured by CloudTrail. You can look up events that occurred in a Region within the last 90 days. LookupEvents returns recent Insights events for trails that…",
            ),
        ),
        (
            "PutEventConfiguration",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is TrailARN, EventDataStoreArn, MaxEventSize, ContextKeySelectors, AggregationConfigurations; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Updates the event configuration settings for the specified event data store or trail. This operation supports updating the maximum event size, adding or modifying context key selectors for event data store, and configuring…",
            ),
        ),
        (
            "PutEventSelectors",
            deferred_missing_binding(
                &["TrailName"],
                "Configures event selectors (also referred to as basic event selectors ) or advanced event selectors for your trail. You can use either AdvancedEventSelectors or EventSelectors , but not both. If you apply AdvancedEventSelectors…",
            ),
        ),
        (
            "PutResourcePolicy",
            deferred_missing_binding(
                &["ResourceArn", "ResourcePolicy"],
                "Attaches a resource-based permission policy to a CloudTrail event data store, dashboard, or channel. For more information about resource-based policies, see CloudTrail resource-based policy examples in the CloudTrail User Guide .",
            ),
        ),
        (
            "RegisterOrganizationDelegatedAdmin",
            deferred_missing_binding(
                &["MemberAccountId"],
                "Registers an organization’s member account as the CloudTrail delegated administrator .",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "StartImport",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ImportId, Destinations, ImportSource, StartEventTime, EndEventTime, ImportStatus, CreatedTimestamp, UpdatedTimestamp; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: CloudTrail Lake will no longer be open to new customers starting May 31, 2026. If you would like to use CloudTrail Lake, sign up prior to that date. Existing customers can continue to use the service as normal. For more…",
            ),
        ),
        (
            "StartQuery",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is QueryId, EventDataStoreOwnerAccountId; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: CloudTrail Lake will no longer be open to new customers starting May 31, 2026. If you would like to use CloudTrail Lake, sign up prior to that date. Existing customers can continue to use the service as normal. For more…",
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
