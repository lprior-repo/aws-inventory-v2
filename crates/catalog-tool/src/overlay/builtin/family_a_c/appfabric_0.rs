use super::support::*;
use crate::overlay::ContextSource;

plans! { part_0 {
    ("GetAppBundle", project!(
            super::regional_arn("appBundle", "arn", None)?, ["arn"],
            expand: from_binding("appBundleIdentifier", "ListAppBundles", "arn")?)),
    ("ListAppAuthorizations", project!(
            super::regional_arn("appAuthorizationSummaryList", "appAuthorizationArn", Some(("nextToken", "nextToken")))?, ["appAuthorizationArn"],
            expand: from_binding("appBundleIdentifier", "ListAppBundles", "arn")?)),
    arn_listing("ListAppBundles", "appBundleSummaryList", "arn", "nextToken")?,
    ("ListIngestionDestinations", OperationOverlay {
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
        }),
    ("ListIngestions", project!(
            super::regional_arn("ingestions", "arn", Some(("nextToken", "nextToken")))?, ["arn"],
            expand: from_binding("appBundleIdentifier", "ListAppBundles", "arn")?)),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    BatchGetUserAccessTasks, ConnectAppAuthorization, CreateAppAuthorization, CreateIngestion,
    CreateIngestionDestination, DeleteAppAuthorization, DeleteAppBundle, DeleteIngestion,
    DeleteIngestionDestination, GetAppAuthorization, GetIngestion, GetIngestionDestination,
    ListTagsForResource, StartIngestion, StartUserAccessTasks, StopIngestion, TagResource,
    UntagResource, UpdateAppAuthorization, UpdateIngestionDestination,
}

reviewed_deferrals! {
    "CreateAppBundle" => Output("appBundle", "Creates an app bundle to collect data from an application using AppFabric."),
}
