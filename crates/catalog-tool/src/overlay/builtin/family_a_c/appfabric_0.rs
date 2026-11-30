use super::support::*;
use crate::overlay::ContextSource;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateAppBundle",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is appBundle; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates an app bundle to collect data from an application using AppFabric.",
            ),
        ),
        (
            "GetAppBundle",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("appBundleIdentifier")?,
                    Binding::From {
                        operation: name("ListAppBundles")?,
                        path: path("arn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "appBundle",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListAppAuthorizations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("appBundleIdentifier")?,
                    Binding::From {
                        operation: name("ListAppBundles")?,
                        path: path("arn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("appAuthorizationArn")?],
                ..read(
                    "appAuthorizationSummaryList",
                    Identity::Arn(path("appAuthorizationArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListAppBundles",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "appBundleSummaryList",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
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
                ..read(
                    "ingestionDestinations",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListIngestions",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("appBundleIdentifier")?,
                    Binding::From {
                        operation: name("ListAppBundles")?,
                        path: path("arn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "ingestions",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![])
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
