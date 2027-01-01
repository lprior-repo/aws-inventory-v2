service_policy! { "appmonetization";
    calls plans [
        ("ListApps", arn_query("apps", "arn", &NEXT_TOKEN, &["arn", "appId", "name"])?),
        ("ListOneTimePrices", project!(
                read("oneTimePrices", correlated(&["appId"], &["oneTimePriceId"])?, Scope::Region, same_token("nextToken")?)?, [],
                fixed: fixed_string("scope", "live")?,
                expand: from_binding("appId", "ListApps", "appId")?)),
        ("ListPlans", project!(
                read("plans", correlated(&["appId"], &["planId"])?, Scope::Region, same_token("nextToken")?)?, [],
                fixed: fixed_string("scope", "live")?,
                expand: from_binding("appId", "ListApps", "appId")?)),
    ]
    model [
        ArchiveMetric, ArchivePlan, CancelSubscription, CreateApp, CreateAppPaymentRegistration,
        CreateBillingPortalSession, CreateMetric, CreateOneTimeCheckoutSession, CreateOneTimePrice,
        CreatePlan, CreateSubscriptionCheckoutSession, DeleteApp, DeleteOneTimePrice,
        DeleteThirdPartyCost, GetApp, GetAppInfraCostSummary, GetAppPaymentRegistration,
        GetAppRevenueSummary, GetAppSubscriptionSummary, GetAppUsageSummary, GetEntitlementDecision,
        GetMetric, GetMetricUsage, GetOneTimePrice, GetPlan, GetPlanRecommendation, GetSubscription,
        GetSubscriptionHistory, GetThirdPartyCost, ListMetrics, ListSubscriptions, ListTagsForResource,
        ListThirdPartyCosts, PublishDraft, PutAwsServiceEvent, PutCustomCharges, PutEvent,
        PutThirdPartyCost, TagResource, UntagResource, UpdateApp, UpdateAppPaymentRegistration,
        UpdateMetric, UpdateOneTimePrice, UpdatePlan,
    ]
}
