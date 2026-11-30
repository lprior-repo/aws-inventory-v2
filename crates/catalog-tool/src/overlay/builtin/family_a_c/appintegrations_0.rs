use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateApplication",
            deferred_missing_binding(
                &["Name", "Namespace", "ApplicationSourceConfig"],
                "Creates and persists an Application resource.",
            ),
        ),
        (
            "CreateDataIntegration",
            deferred_missing_binding(
                &["Name", "KmsKey"],
                "Creates and persists a DataIntegration resource. You cannot create a DataIntegration association for a DataIntegration that has been previously associated. Use a different DataIntegration, or recreate the DataIntegration using…",
            ),
        ),
        (
            "CreateDataIntegrationAssociation",
            deferred_missing_binding(
                &["DataIntegrationIdentifier"],
                "Creates and persists a DataIntegrationAssociation resource.",
            ),
        ),
        (
            "CreateEventIntegration",
            deferred_missing_binding(
                &["Name", "EventFilter", "EventBridgeBus"],
                "Creates an EventIntegration, given a specified name, description, and a reference to an Amazon EventBridge bus in your account and a partner event source that pushes events to that bus. No objects are created in the your account,…",
            ),
        ),
        (
            "DeleteApplication",
            deferred_missing_binding(
                &["Arn"],
                "Deletes an application. If the application has associations, you must delete them first. Alternatively, use the force option to delete the application and remove its associations.",
            ),
        ),
        (
            "DeleteDataIntegration",
            deferred_missing_binding(
                &["DataIntegrationIdentifier"],
                "Deletes the DataIntegration. Only DataIntegrations that don't have any DataIntegrationAssociations can be deleted. Deleting a DataIntegration also deletes the underlying Amazon AppFlow flow and service linked role. You cannot…",
            ),
        ),
        (
            "DeleteEventIntegration",
            deferred_missing_binding(
                &["Name"],
                "Deletes the specified existing event integration. If the event integration is associated with clients, the request is rejected.",
            ),
        ),
        (
            "GetApplication",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("Arn")?,
                    Binding::From {
                        operation: name("ListApplications")?,
                        path: path("Arn")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("Tags")?),
                queryable: vec![path("Arn")?],
                ..read(
                    "$",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetDataIntegration",
            deferred_missing_binding(
                &["Identifier"],
                "Returns information about the DataIntegration. You cannot create a DataIntegration association for a DataIntegration that has been previously associated. Use a different DataIntegration, or recreate the DataIntegration using the…",
            ),
        ),
        (
            "GetEventIntegration",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("Name")?,
                    Binding::From {
                        operation: name("ListEventIntegrations")?,
                        path: path("Name")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("Tags")?),
                queryable: vec![path("EventIntegrationArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("EventIntegrationArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "ListApplicationAssociations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("ApplicationId")?,
                    Binding::From {
                        operation: name("ListApplications")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("ApplicationAssociationArn")?],
                ..read(
                    "ApplicationAssociations",
                    Identity::Arn(path("ApplicationAssociationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListApplications",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "Applications",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListDataIntegrationAssociations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("DataIntegrationIdentifier")?,
                    Binding::From {
                        operation: name("ListDataIntegrations")?,
                        path: path("Arn")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("DataIntegrationAssociationArn")?],
                ..read(
                    "DataIntegrationAssociations",
                    Identity::Arn(path("DataIntegrationAssociationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListDataIntegrations",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..read(
                    "DataIntegrations",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListEventIntegrationAssociations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("EventIntegrationName")?,
                    Binding::From {
                        operation: name("ListEventIntegrations")?,
                        path: path("Name")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("EventIntegrationAssociationArn")?],
                ..read(
                    "EventIntegrationAssociations",
                    Identity::Arn(path("EventIntegrationAssociationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListEventIntegrations",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("EventIntegrationArn")?],
                ..read(
                    "EventIntegrations",
                    Identity::Arn(path("EventIntegrationArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Lists the tags for the specified resource.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Adds the specified tags to the specified resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes the specified tags from the specified resource.",
            ),
        ),
        (
            "UpdateApplication",
            deferred_missing_binding(&["Arn"], "Updates and persists an Application resource."),
        ),
        (
            "UpdateDataIntegration",
            deferred_missing_binding(
                &["Identifier"],
                "Updates the description of a DataIntegration. You cannot create a DataIntegration association for a DataIntegration that has been previously associated. Use a different DataIntegration, or recreate the DataIntegration using the…",
            ),
        ),
        (
            "UpdateDataIntegrationAssociation",
            deferred_missing_binding(
                &[
                    "DataIntegrationIdentifier",
                    "DataIntegrationAssociationIdentifier",
                    "ExecutionConfiguration",
                ],
                "Updates and persists a DataIntegrationAssociation resource. Updating a DataIntegrationAssociation with ExecutionConfiguration will rerun the on-demand job.",
            ),
        ),
        (
            "UpdateEventIntegration",
            deferred_missing_binding(
                &["Name"],
                "Updates the description of an event integration.",
            ),
        ),
    ])
}
