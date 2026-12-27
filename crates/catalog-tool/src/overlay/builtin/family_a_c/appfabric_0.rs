use super::support::*;
use crate::overlay::ContextSource;

plans! { part_0 {
    ("GetAppBundle", arn_expanded("appBundle", "arn", None, &["arn"], ("appBundleIdentifier", "ListAppBundles", "arn"))?),
    ("ListAppAuthorizations", arn_expanded("appAuthorizationSummaryList", "appAuthorizationArn", NEXT_TOKEN, &["appAuthorizationArn"], ("appBundleIdentifier", "ListAppBundles", "arn"))?),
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
                NEXT_TOKEN,
            )?
        }),
    ("ListIngestions", arn_expanded("ingestions", "arn", NEXT_TOKEN, &["arn"], ("appBundleIdentifier", "ListAppBundles", "arn"))?),
}}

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
