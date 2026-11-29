use super::support::*;
use crate::overlay::ContextSource;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "BatchGetUserAccessTasks",
            deferred_missing_binding(
                &["appBundleIdentifier", "taskIdList"],
                "Gets user access details in a batch request. This action polls data from the tasks that are kicked off by the StartUserAccessTasks action.",
            ),
        ),
        (
            "ConnectAppAuthorization",
            deferred_missing_binding(
                &["appBundleIdentifier", "appAuthorizationIdentifier"],
                "Establishes a connection between Amazon Web Services AppFabric and an application, which allows AppFabric to call the APIs of the application.",
            ),
        ),
        (
            "CreateAppAuthorization",
            deferred_missing_binding(
                &[
                    "appBundleIdentifier",
                    "app",
                    "credential",
                    "tenant",
                    "authType",
                ],
                "Creates an app authorization within an app bundle, which allows AppFabric to connect to an application.",
            ),
        ),
        (
            "CreateAppBundle",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is appBundle; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates an app bundle to collect data from an application using AppFabric.",
            ),
        ),
        (
            "CreateIngestion",
            deferred_missing_binding(
                &["appBundleIdentifier", "app", "tenantId", "ingestionType"],
                "Creates a data ingestion for an application.",
            ),
        ),
        (
            "CreateIngestionDestination",
            deferred_missing_binding(
                &[
                    "appBundleIdentifier",
                    "ingestionIdentifier",
                    "processingConfiguration",
                    "destinationConfiguration",
                ],
                "Creates an ingestion destination, which specifies how an application's ingested data is processed by Amazon Web Services AppFabric and where it's delivered.",
            ),
        ),
        (
            "DeleteAppAuthorization",
            deferred_missing_binding(
                &["appBundleIdentifier", "appAuthorizationIdentifier"],
                "Deletes an app authorization. You must delete the associated ingestion before you can delete an app authorization.",
            ),
        ),
        (
            "DeleteAppBundle",
            deferred_missing_binding(
                &["appBundleIdentifier"],
                "Deletes an app bundle. You must delete all associated app authorizations before you can delete an app bundle.",
            ),
        ),
        (
            "DeleteIngestion",
            deferred_missing_binding(
                &["appBundleIdentifier", "ingestionIdentifier"],
                "Deletes an ingestion. You must stop (disable) the ingestion and you must delete all associated ingestion destinations before you can delete an app ingestion.",
            ),
        ),
        (
            "DeleteIngestionDestination",
            deferred_missing_binding(
                &[
                    "appBundleIdentifier",
                    "ingestionIdentifier",
                    "ingestionDestinationIdentifier",
                ],
                "Deletes an ingestion destination. This deletes the association between an ingestion and it's destination. It doesn't delete previously ingested data or the storage destination, such as the Amazon S3 bucket where the data is…",
            ),
        ),
        (
            "GetAppAuthorization",
            deferred_missing_binding(
                &["appBundleIdentifier", "appAuthorizationIdentifier"],
                "Returns information about an app authorization.",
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
            "GetIngestion",
            deferred_missing_binding(
                &["appBundleIdentifier", "ingestionIdentifier"],
                "Returns information about an ingestion.",
            ),
        ),
        (
            "GetIngestionDestination",
            deferred_missing_binding(
                &[
                    "appBundleIdentifier",
                    "ingestionIdentifier",
                    "ingestionDestinationIdentifier",
                ],
                "Returns information about an ingestion destination.",
            ),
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
        (
            "ListTagsForResource",
            deferred_missing_binding(&["resourceArn"], "Returns a list of tags for a resource."),
        ),
        (
            "StartIngestion",
            deferred_missing_binding(
                &["ingestionIdentifier", "appBundleIdentifier"],
                "Starts (enables) an ingestion, which collects data from an application.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "StartUserAccessTasks",
            deferred_missing_binding(
                &["appBundleIdentifier", "email"],
                "Starts the tasks to search user access status for a specific email address. The tasks are stopped when the user access status data is found. The tasks are terminated when the API calls to the application time out.",
            ),
        ),
        (
            "StopIngestion",
            deferred_missing_binding(
                &["ingestionIdentifier", "appBundleIdentifier"],
                "Stops (disables) an ingestion.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Assigns one or more tags (key-value pairs) to the specified resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes a tag or tags from a resource.",
            ),
        ),
        (
            "UpdateAppAuthorization",
            deferred_missing_binding(
                &["appBundleIdentifier", "appAuthorizationIdentifier"],
                "Updates an app authorization within an app bundle, which allows AppFabric to connect to an application. If the app authorization was in a connected state, updating the app authorization will set it back to a PendingConnect state.",
            ),
        ),
        (
            "UpdateIngestionDestination",
            deferred_missing_binding(
                &[
                    "appBundleIdentifier",
                    "ingestionIdentifier",
                    "ingestionDestinationIdentifier",
                    "destinationConfiguration",
                ],
                "Updates an ingestion destination, which specifies how an application's ingested data is processed by Amazon Web Services AppFabric and where it's delivered.",
            ),
        ),
    ])
}
