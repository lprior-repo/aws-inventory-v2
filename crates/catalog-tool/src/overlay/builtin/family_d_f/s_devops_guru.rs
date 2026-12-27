use super::support::{Review, inventory_rows, kkey, next_token};

service_policy! {
    "devops-guru", inventory_rows! {
        "ListNotificationChannels" => listed("Channels", kkey(&["Id"]), next_token(),
            &["Id"]),
    }?;
    defer {
        DescribeAccountHealth => Review::Summary("Returns the number of open reactive insights, the number of open proactive insights, and the number of metrics analyzed in your Amazon Web Services account."),
        DescribeEventSourcesConfig => Review::Summary("Returns the integration status of services that are integrated with DevOps Guru as Consumer via EventBridge."),
        DescribeFeedback => Review::Summary("Returns the most recent feedback submitted in the current Amazon Web Services account and Region."),
        DescribeOrganizationHealth => Review::Summary("Returns active insights, predictive insights, and resource hours analyzed in last hour."),
        DescribeServiceIntegration => Review::Summary("Returns the integration status of services that are integrated with DevOps Guru."),
        GetCostEstimation => Review::Summary("Returns an estimate of the monthly cost for DevOps Guru to analyze your Amazon Web Services resources."),
        ListMonitoredResources => Review::Summary("Returns the list of all log groups that are being monitored and tagged by DevOps Guru."),
        PutFeedback => Review::Summary("Collects customer feedback about the specified insight."),
        UpdateEventSourcesConfig => Review::Summary("Enables or disables integration with a service that can be integrated with DevOps Guru."),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    AddNotificationChannel, DeleteInsight, DescribeAccountOverview, DescribeAnomaly,
    DescribeInsight, DescribeOrganizationOverview, DescribeOrganizationResourceCollectionHealth,
    DescribeResourceCollectionHealth, GetResourceCollection, ListAnomaliesForInsight,
    ListAnomalousLogGroups, ListEvents, ListInsights, ListOrganizationInsights, ListRecommendations,
    RemoveNotificationChannel, SearchInsights, SearchOrganizationInsights, StartCostEstimation,
    UpdateResourceCollection, UpdateServiceIntegration,
}
