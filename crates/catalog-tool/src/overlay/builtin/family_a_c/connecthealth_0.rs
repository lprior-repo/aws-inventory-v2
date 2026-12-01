use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ActivateSubscription",
            deferred_missing_binding(
                &["domainId", "subscriptionId"],
                "Activates a Subscription to enable billing for a user.",
            ),
        ),
        (
            "CreateDomain",
            deferred_missing_binding(
                &["name"],
                "Creates a new Domain for managing HealthAgent resources.",
            ),
        ),
        (
            "CreateSubscription",
            deferred_missing_binding(
                &["domainId"],
                "Creates a new Subscription within a Domain for billing and user management.",
            ),
        ),
        (
            "DeactivateSubscription",
            deferred_missing_binding(
                &["domainId", "subscriptionId"],
                "Deactivates a Subscription to stop billing for a user.",
            ),
        ),
        (
            "DeleteDomain",
            deferred_missing_binding(
                &["domainId"],
                "Deletes a Domain and all associated resources.",
            ),
        ),
        (
            "GetDataset",
            deferred_missing_binding(
                &["domainId", "datasetId"],
                "Retrieves information about a Dataset, including its status and, after it is built, its results. A dataset whose status is DELETED returns ResourceNotFoundException. Datasets are in preview release and are subject to change.",
            ),
        ),
        (
            "GetDomain",
            deferred_missing_binding(&["domainId"], "Retrieves information about a Domain."),
        ),
        ("GetMedicalCodingJob", denied(DenyReason::Content)),
        (
            "GetMedicalScribeListeningSession",
            deferred_missing_binding(
                &["sessionId", "domainId", "subscriptionId"],
                "Retrieves details about an existing Medical Scribe listening session",
            ),
        ),
        (
            "GetPatientInsightsJob",
            deferred_missing_binding(
                &["domainId", "jobId"],
                "Get details of a started patient insights job.",
            ),
        ),
        (
            "GetSubscription",
            deferred_missing_binding(
                &["domainId", "subscriptionId"],
                "Retrieves information about a Subscription.",
            ),
        ),
        (
            "ListDatasets",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("domainId")?,
                    Binding::From {
                        operation: name("ListDomains")?,
                        path: path("domainId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "items",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListDomains",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "domains",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListSubscriptions",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("domainId")?,
                    Binding::From {
                        operation: name("ListDomains")?,
                        path: path("domainId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("arn")?],
                ..read(
                    "subscriptions",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Lists the tags associated with the specified resource",
            ),
        ),
        (
            "StartMedicalScribeListeningSession",
            deferred_missing_binding(
                &[
                    "sessionId",
                    "domainId",
                    "subscriptionId",
                    "languageCode",
                    "mediaSampleRateHertz",
                    "mediaEncoding",
                ],
                "Starts a new Medical Scribe listening session for real-time audio transcription",
            ),
        ),
        (
            "StartPatientInsightsJob",
            deferred_missing_binding(
                &[
                    "domainId",
                    "patientContext",
                    "insightsContext",
                    "encounterContext",
                    "userContext",
                    "inputDataConfig",
                    "outputDataConfig",
                ],
                "Starts a new patient insights job.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Associates the specified tags with the specified resource",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes the specified tags from the specified resource",
            ),
        ),
    ])
}
