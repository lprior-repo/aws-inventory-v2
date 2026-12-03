use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "ActivateSubscription",
            &["domainId", "subscriptionId"],
            "Activates a Subscription to enable billing for a user.",
        ),
        reviewed_missing_binding(
            "CreateDomain",
            &["name"],
            "Creates a new Domain for managing HealthAgent resources.",
        ),
        reviewed_missing_binding(
            "CreateSubscription",
            &["domainId"],
            "Creates a new Subscription within a Domain for billing and user management.",
        ),
        reviewed_missing_binding(
            "DeactivateSubscription",
            &["domainId", "subscriptionId"],
            "Deactivates a Subscription to stop billing for a user.",
        ),
        reviewed_missing_binding(
            "DeleteDomain",
            &["domainId"],
            "Deletes a Domain and all associated resources.",
        ),
        reviewed_missing_binding(
            "GetDataset",
            &["domainId", "datasetId"],
            "Retrieves information about a Dataset, including its status and, after it is built, its results. A dataset whose status is DELETED returns ResourceNotFoundException. Datasets are in preview release and are subject to change.",
        ),
        (
            "GetDomain",
            deferred_missing_binding(&["domainId"], "Retrieves information about a Domain."),
        ),
        ("GetMedicalCodingJob", denied(DenyReason::Content)),
        reviewed_missing_binding(
            "GetMedicalScribeListeningSession",
            &["sessionId", "domainId", "subscriptionId"],
            "Retrieves details about an existing Medical Scribe listening session",
        ),
        reviewed_missing_binding(
            "GetPatientInsightsJob",
            &["domainId", "jobId"],
            "Get details of a started patient insights job.",
        ),
        reviewed_missing_binding(
            "GetSubscription",
            &["domainId", "subscriptionId"],
            "Retrieves information about a Subscription.",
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
                ..super::regional_arn("items", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListDomains",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..super::regional_arn("domains", "arn", Some(("nextToken", "nextToken")))?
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
                ..super::regional_arn("subscriptions", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["resourceArn"],
            "Lists the tags associated with the specified resource",
        ),
        reviewed_missing_binding(
            "StartMedicalScribeListeningSession",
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
        reviewed_missing_binding(
            "StartPatientInsightsJob",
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
        reviewed_missing_binding(
            "TagResource",
            &["resourceArn", "tags"],
            "Associates the specified tags with the specified resource",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["resourceArn", "tagKeys"],
            "Removes the specified tags from the specified resource",
        ),
    ])
}
