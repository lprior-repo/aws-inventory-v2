use super::support::*;

plans! { part_0 {
    ("GetApplication", project!(
            super::regional_arn("$", "Arn", None)?, ["Arn"],
            expand: from_binding("Arn", "ListApplications", "Arn")?, tags: Some(path("Tags")?))),
    ("GetEventIntegration", project!(
            super::regional_arn("$", "EventIntegrationArn", None)?, ["EventIntegrationArn"],
            expand: from_binding("Name", "ListEventIntegrations", "Name")?, tags: Some(path("Tags")?))),
    ("ListApplicationAssociations", project!(
            super::regional_arn("ApplicationAssociations", "ApplicationAssociationArn", Some(("NextToken", "NextToken")))?, ["ApplicationAssociationArn"],
            expand: from_binding("ApplicationId", "ListApplications", "Id")?)),
    arn_listing("ListApplications", "Applications", "Arn", "NextToken")?,
}}

plans! { part_1 {
    ("ListDataIntegrationAssociations", project!(
            super::regional_arn("DataIntegrationAssociations", "DataIntegrationAssociationArn", Some(("NextToken", "NextToken")))?, ["DataIntegrationAssociationArn"],
            expand: from_binding("DataIntegrationIdentifier", "ListDataIntegrations", "Arn")?)),
    arn_listing("ListDataIntegrations", "DataIntegrations", "Arn", "NextToken")?,
    ("ListEventIntegrationAssociations", project!(
            super::regional_arn("EventIntegrationAssociations", "EventIntegrationAssociationArn", Some(("NextToken", "NextToken")))?, ["EventIntegrationAssociationArn"],
            expand: from_binding("EventIntegrationName", "ListEventIntegrations", "Name")?)),
    ("ListEventIntegrations", project!(
            super::regional_arn("EventIntegrations", "EventIntegrationArn", Some(("NextToken", "NextToken")))?, ["EventIntegrationArn"], tags: Some(path("Tags")?))),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    CreateApplication, CreateDataIntegration, CreateDataIntegrationAssociation,
    CreateEventIntegration, DeleteApplication, DeleteDataIntegration, DeleteEventIntegration,
    GetDataIntegration, ListTagsForResource, TagResource, UntagResource, UpdateApplication,
    UpdateDataIntegration, UpdateDataIntegrationAssociation, UpdateEventIntegration,
}
