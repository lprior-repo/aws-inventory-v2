use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("GetMedicalCodingJob", denied(DenyReason::Content)),
        (
            "ListDatasets",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("domainId", "ListDomains", "domainId")?,
                queryable: vec![path("arn")?],
                ..super::regional_arn("items", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        arn_listing("ListDomains", "domains", "arn", "nextToken")?,
        (
            "ListSubscriptions",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("domainId", "ListDomains", "domainId")?,
                queryable: vec![path("arn")?],
                ..super::regional_arn("subscriptions", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
    ])
}

reviewed_deferrals! {
    "ActivateSubscription" => Requires(&["domainId", "subscriptionId"], "Activates a Subscription to enable billing for a user."),
    "CreateDomain" => Requires(&["name"], "Creates a new Domain for managing HealthAgent resources."),
    "CreateSubscription" => Requires(&["domainId"], "Creates a new Subscription within a Domain for billing and user management."),
    "DeactivateSubscription" => Requires(&["domainId", "subscriptionId"], "Deactivates a Subscription to stop billing for a user."),
    "DeleteDomain" => Requires(&["domainId"], "Deletes a Domain and all associated resources."),
    "GetDataset" => Requires(&["domainId", "datasetId"], "Retrieves information about a Dataset, including its status and, after it is built, its results. A dataset whose status is DELETED returns ResourceNotFoundException. Datasets are in preview release and are subject to change."),
    "GetDomain" => Requires(&["domainId"], "Retrieves information about a Domain."),
    "GetMedicalScribeListeningSession" => Requires(&["sessionId", "domainId", "subscriptionId"], "Retrieves details about an existing Medical Scribe listening session"),
    "GetPatientInsightsJob" => Requires(&["domainId", "jobId"], "Get details of a started patient insights job."),
    "GetSubscription" => Requires(&["domainId", "subscriptionId"], "Retrieves information about a Subscription."),
    "ListTagsForResource" => Requires(&["resourceArn"], "Lists the tags associated with the specified resource"),
    "StartMedicalScribeListeningSession" => Requires(&["sessionId", "domainId", "subscriptionId", "languageCode", "mediaSampleRateHertz", "mediaEncoding"], "Starts a new Medical Scribe listening session for real-time audio transcription"),
    "StartPatientInsightsJob" => Requires(&["domainId", "patientContext", "insightsContext", "encounterContext", "userContext", "inputDataConfig", "outputDataConfig"], "Starts a new patient insights job."),
    "TagResource" => Requires(&["resourceArn", "tags"], "Associates the specified tags with the specified resource"),
    "UntagResource" => Requires(&["resourceArn", "tagKeys"], "Removes the specified tags from the specified resource"),
}
