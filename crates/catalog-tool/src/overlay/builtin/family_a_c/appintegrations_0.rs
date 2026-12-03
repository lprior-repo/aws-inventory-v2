use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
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
                ..super::regional_arn("$", "Arn", None)?
            },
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
                ..super::regional_arn("$", "EventIntegrationArn", None)?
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
                ..super::regional_arn(
                    "ApplicationAssociations",
                    "ApplicationAssociationArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListApplications",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..super::regional_arn("Applications", "Arn", Some(("NextToken", "NextToken")))?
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
                ..super::regional_arn(
                    "DataIntegrationAssociations",
                    "DataIntegrationAssociationArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListDataIntegrations",
            OperationOverlay {
                queryable: vec![path("Arn")?],
                ..super::regional_arn("DataIntegrations", "Arn", Some(("NextToken", "NextToken")))?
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
                ..super::regional_arn(
                    "EventIntegrationAssociations",
                    "EventIntegrationAssociationArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        (
            "ListEventIntegrations",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("EventIntegrationArn")?],
                ..super::regional_arn(
                    "EventIntegrations",
                    "EventIntegrationArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateApplication",
    "CreateDataIntegration",
    "CreateDataIntegrationAssociation",
    "CreateEventIntegration",
    "DeleteApplication",
    "DeleteDataIntegration",
    "DeleteEventIntegration",
    "GetDataIntegration",
    "ListTagsForResource",
    "TagResource",
    "UntagResource",
    "UpdateApplication",
    "UpdateDataIntegration",
    "UpdateDataIntegrationAssociation",
    "UpdateEventIntegration",
];
