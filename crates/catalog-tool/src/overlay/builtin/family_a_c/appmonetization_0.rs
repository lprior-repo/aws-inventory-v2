use super::support::*;
use crate::overlay::IdentityField;

plans! { part_0 {
    ("ListApps", project!(super::regional_arn("apps", "arn", Some(("nextToken", "nextToken")))?, ["arn", "appId", "name"])),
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
                token("nextToken", "nextToken")?,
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
                token("nextToken", "nextToken")?,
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
