service_policy! { "appintegrations";
    calls plans [
        ("GetApplication", arn_expanded_tagged("$", "Arn", &None, &["Arn"], &expanded_tagged(&("Arn", "ListApplications", "Arn"), "Tags"))?),
        ("GetEventIntegration", arn_expanded_tagged("$", "EventIntegrationArn", &None, &["EventIntegrationArn"], &expanded_tagged(&("Name", "ListEventIntegrations", "Name"), "Tags"))?),
        ("ListApplicationAssociations", arn_expanded("ApplicationAssociations", "ApplicationAssociationArn", &NEXT_TOKEN_UPPER, &["ApplicationAssociationArn"], ("ApplicationId", "ListApplications", "Id"))?),
        arn_listing("ListApplications", "Applications", "Arn", "NextToken")?,
        ("ListDataIntegrationAssociations", arn_expanded("DataIntegrationAssociations", "DataIntegrationAssociationArn", &NEXT_TOKEN_UPPER, &["DataIntegrationAssociationArn"], ("DataIntegrationIdentifier", "ListDataIntegrations", "Arn"))?),
        arn_listing("ListDataIntegrations", "DataIntegrations", "Arn", "NextToken")?,
        ("ListEventIntegrationAssociations", arn_expanded("EventIntegrationAssociations", "EventIntegrationAssociationArn", &NEXT_TOKEN_UPPER, &["EventIntegrationAssociationArn"], ("EventIntegrationName", "ListEventIntegrations", "Name"))?),
        ("ListEventIntegrations", arn_tagged("EventIntegrations", "EventIntegrationArn", &NEXT_TOKEN_UPPER, &["EventIntegrationArn"], "Tags")?),
    ]
    model [
        CreateApplication, CreateDataIntegration, CreateDataIntegrationAssociation,
        CreateEventIntegration, DeleteApplication, DeleteDataIntegration, DeleteEventIntegration,
        GetDataIntegration, ListTagsForResource, TagResource, UntagResource, UpdateApplication,
        UpdateDataIntegration, UpdateDataIntegrationAssociation, UpdateEventIntegration,
    ]
}
