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
                ..read(
                    "$",
                    Identity::Arn(path("Arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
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
