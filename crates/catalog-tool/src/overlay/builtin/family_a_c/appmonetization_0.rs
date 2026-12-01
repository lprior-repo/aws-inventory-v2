use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListApps",
            OperationOverlay {
                queryable: vec![path("arn")?, path("appId")?, path("name")?],
                ..read(
                    "apps",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListOneTimePrices",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("appId")?,
                    Binding::From {
                        operation: name("ListApps")?,
                        path: path("appId")?,
                    },
                )]
                .into_iter()
                .collect(),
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
            },
        ),
        (
            "ListPlans",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("appId")?,
                    Binding::From {
                        operation: name("ListApps")?,
                        path: path("appId")?,
                    },
                )]
                .into_iter()
                .collect(),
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
            },
        ),
    ])
}

pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "ArchiveMetric",
    "ArchivePlan",
    "CancelSubscription",
    "CreateApp",
    "CreateAppPaymentRegistration",
    "CreateBillingPortalSession",
    "CreateMetric",
    "CreateOneTimeCheckoutSession",
    "CreateOneTimePrice",
    "CreatePlan",
    "CreateSubscriptionCheckoutSession",
    "DeleteApp",
    "DeleteOneTimePrice",
    "DeleteThirdPartyCost",
    "GetApp",
    "GetAppInfraCostSummary",
    "GetAppPaymentRegistration",
    "GetAppRevenueSummary",
    "GetAppSubscriptionSummary",
    "GetAppUsageSummary",
    "GetEntitlementDecision",
    "GetMetric",
    "GetMetricUsage",
    "GetOneTimePrice",
    "GetPlan",
    "GetPlanRecommendation",
    "GetSubscription",
    "GetSubscriptionHistory",
    "GetThirdPartyCost",
    "ListMetrics",
    "ListSubscriptions",
    "ListTagsForResource",
    "ListThirdPartyCosts",
    "PublishDraft",
    "PutAwsServiceEvent",
    "PutCustomCharges",
    "PutEvent",
    "PutThirdPartyCost",
    "TagResource",
    "UntagResource",
    "UpdateApp",
    "UpdateAppPaymentRegistration",
    "UpdateMetric",
    "UpdateOneTimePrice",
    "UpdatePlan",
];
