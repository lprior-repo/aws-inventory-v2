use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetApplication",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("Arn", "ListApplications", "Arn")?,
                tags: Some(path("Tags")?),
                queryable: vec![path("Arn")?],
                ..super::regional_arn("$", "Arn", None)?
            },
        ),
        (
            "GetEventIntegration",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("Name", "ListEventIntegrations", "Name")?,
                tags: Some(path("Tags")?),
                queryable: vec![path("EventIntegrationArn")?],
                ..super::regional_arn("$", "EventIntegrationArn", None)?
            },
        ),
        (
            "ListApplicationAssociations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("ApplicationId", "ListApplications", "Id")?,
                queryable: vec![path("ApplicationAssociationArn")?],
                ..super::regional_arn(
                    "ApplicationAssociations",
                    "ApplicationAssociationArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        arn_listing("ListApplications", "Applications", "Arn", "NextToken")?,
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListDataIntegrationAssociations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("DataIntegrationIdentifier", "ListDataIntegrations", "Arn")?,
                queryable: vec![path("DataIntegrationAssociationArn")?],
                ..super::regional_arn(
                    "DataIntegrationAssociations",
                    "DataIntegrationAssociationArn",
                    Some(("NextToken", "NextToken")),
                )?
            },
        ),
        arn_listing(
            "ListDataIntegrations",
            "DataIntegrations",
            "Arn",
            "NextToken",
        )?,
        (
            "ListEventIntegrationAssociations",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("EventIntegrationName", "ListEventIntegrations", "Name")?,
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
