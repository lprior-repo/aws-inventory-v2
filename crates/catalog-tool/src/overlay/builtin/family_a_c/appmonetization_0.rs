use super::support::*;
use crate::overlay::IdentityField;

plans! { part_0 {
    ("ListApps", arn_query("apps", "arn", NEXT_TOKEN, &["arn", "appId", "name"])?),
    ("ListOneTimePrices", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("appId", "ListApps", "appId")?,
            fixed: [(path("scope")?, FixedValue::String("live".to_owned()))]
                .into_iter()
                .collect(),
            ..read(
                "oneTimePrices",
                Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("appId")?),
                    IdentityField::Selected(path("oneTimePriceId")?),
                ]),
                Scope::Region,
                same_token("nextToken")?,
            )?
        }),
    ("ListPlans", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("appId", "ListApps", "appId")?,
            fixed: [(path("scope")?, FixedValue::String("live".to_owned()))]
                .into_iter()
                .collect(),
            ..read(
                "plans",
                Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("appId")?),
                    IdentityField::Selected(path("planId")?),
                ]),
                Scope::Region,
                same_token("nextToken")?,
            )?
        }),
}}

model_deferrals! { pub(super),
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
}
