use super::support::*;
use crate::overlay::ContextSource;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetAppBundle",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("appBundleIdentifier", "ListAppBundles", "arn")?,
                queryable: vec![path("arn")?],
                ..super::regional_arn("appBundle", "arn", None)?
            },
        ),
        (
            "ListAppAuthorizations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("appBundleIdentifier", "ListAppBundles", "arn")?,
                queryable: vec![path("appAuthorizationArn")?],
                ..super::regional_arn(
                    "appAuthorizationSummaryList",
                    "appAuthorizationArn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        arn_listing("ListAppBundles", "appBundleSummaryList", "arn", "nextToken")?,
        (
            "ListIngestionDestinations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [
                    (
                        path("ingestionIdentifier")?,
                        Binding::From {
                            operation: name("ListIngestions")?,
                            path: path("arn")?,
                        },
                    ),
                    (
                        path("appBundleIdentifier")?,
                        Binding::Context {
                            operation: name("ListIngestions")?,
                            source: ContextSource::Request,
                            path: path("appBundleIdentifier")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..super::regional_arn(
                    "ingestionDestinations",
                    "arn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        (
            "ListIngestions",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("appBundleIdentifier", "ListAppBundles", "arn")?,
                queryable: vec![path("arn")?],
                ..super::regional_arn("ingestions", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "BatchGetUserAccessTasks",
    "ConnectAppAuthorization",
    "CreateAppAuthorization",
    "CreateIngestion",
    "CreateIngestionDestination",
    "DeleteAppAuthorization",
    "DeleteAppBundle",
    "DeleteIngestion",
    "DeleteIngestionDestination",
    "GetAppAuthorization",
    "GetIngestion",
    "GetIngestionDestination",
    "ListTagsForResource",
    "StartIngestion",
    "StartUserAccessTasks",
    "StopIngestion",
    "TagResource",
    "UntagResource",
    "UpdateAppAuthorization",
    "UpdateIngestionDestination",
];

reviewed_deferrals! {
    "CreateAppBundle" => Output("appBundle", "Creates an app bundle to collect data from an application using AppFabric."),
}
