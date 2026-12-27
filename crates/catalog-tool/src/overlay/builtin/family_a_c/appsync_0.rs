use super::support::*;

plans! { part_0 {
    ("GetApi", project!(
            super::regional_arn("api", "apiArn", None)?, ["apiArn"],
            expand: from_binding("apiId", "ListApis", "apiId")?, tags: Some(path("tags")?))),
}}

plans! { part_1 {
    ("GetDomainName", project!(
            read("domainNameConfig", keys(&["domainName"])?, Scope::Region, Paginator::None)?, ["domainName"],
            expand: from_binding("domainName", "ListDomainNames", "domainName")?, tags: Some(path("tags")?))),
    ("GetFunction", denied(DenyReason::Content)),
    ("GetGraphqlApi", project!(
            super::regional_arn("graphqlApi", "arn", None)?, ["arn"],
            expand: from_binding("apiId", "ListGraphqlApis", "apiId")?, tags: Some(path("tags")?))),
    ("ListApiKeys", denied(DenyReason::Secret)),
    ("ListApis", project!(
            super::regional_arn("apis", "apiArn", Some(("nextToken", "nextToken")))?, ["apiArn"], tags: Some(path("tags")?))),
    ("ListChannelNamespaces", project!(
            super::regional_arn("channelNamespaces", "channelNamespaceArn", Some(("nextToken", "nextToken")))?, ["channelNamespaceArn"],
            expand: from_binding("apiId", "ListApis", "apiId")?, tags: Some(path("tags")?))),
    ("ListDataSources", project!(
            super::regional_arn("dataSources", "dataSourceArn", Some(("nextToken", "nextToken")))?, [],
            expand: from_binding("apiId", "ListGraphqlApis", "apiId")?)),
}}

plans! { part_2 {
    ("ListDomainNames", project!(
            read("domainNameConfigs", keys(&["domainName"])?, Scope::Region, token("nextToken", "nextToken")?)?, ["domainName"], tags: Some(path("tags")?))),
    ("ListFunctions", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("apiId", "ListGraphqlApis", "apiId")?,
            exclude_response_members: vec![
                path("functions.code")?,
                path("functions.requestMappingTemplate")?,
                path("functions.responseMappingTemplate")?,
            ],
            ..super::regional_arn("functions", "functionArn", Some(("nextToken", "nextToken")))?
        }),
    ("ListGraphqlApis", OperationOverlay {
            tags: Some(path("tags")?),
            queryable: vec![path("arn")?],
            fixed: [(
                path("owner")?,
                FixedValue::String("CURRENT_ACCOUNT".to_owned()),
            )]
            .into_iter()
            .collect(),
            ..super::regional_arn("graphqlApis", "arn", Some(("nextToken", "nextToken")))?
        }),
    ("ListResolvers", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: [
                (
                    path("apiId")?,
                    Binding::From {
                        operation: name("ListGraphqlApis")?,
                        path: path("apiId")?,
                    },
                ),
                (
                    path("typeName")?,
                    Binding::From {
                        operation: name("ListTypes")?,
                        path: path("name")?,
                    },
                ),
            ]
            .into_iter()
            .collect(),
            exclude_response_members: vec![
                path("resolvers.code")?,
                path("resolvers.requestMappingTemplate")?,
                path("resolvers.responseMappingTemplate")?,
            ],
            ..super::regional_arn("resolvers", "resolverArn", Some(("nextToken", "nextToken")))?
        }),
    ("ListTypes", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("apiId", "ListGraphqlApis", "apiId")?,
            fixed: [(path("format")?, FixedValue::String("SDL".to_owned()))]
                .into_iter()
                .collect(),
            ..super::regional_arn("types", "arn", Some(("nextToken", "nextToken")))?
        }),
}}

// Explicit review decisions; Smithy supplies diagnostic text only.
model_deferrals! { pub(super),
    AssociateApi, AssociateMergedGraphqlApi, AssociateSourceGraphqlApi, CreateApi, CreateApiCache,
    CreateApiKey, CreateDataSource, CreateDomainName, CreateFunction, CreateGraphqlApi,
    CreateResolver, CreateType, DeleteApi, DeleteApiCache, DeleteApiKey, DeleteDataSource,
    DeleteDomainName, DeleteGraphqlApi, DeleteResolver, DeleteType, DisassociateApi,
    DisassociateMergedGraphqlApi, DisassociateSourceGraphqlApi, EvaluateCode,
    EvaluateMappingTemplate, FlushApiCache, GetApiAssociation, GetApiCache, GetDataSource,
    GetDataSourceIntrospection, GetGraphqlApiEnvironmentVariables, GetIntrospectionSchema,
    GetResolver, GetSchemaCreationStatus, GetSourceApiAssociation, GetType, ListResolversByFunction,
    ListSourceApiAssociations, ListTagsForResource, ListTypesByAssociation,
    PutGraphqlApiEnvironmentVariables, StartSchemaCreation, StartSchemaMerge, TagResource,
    UntagResource, UpdateApiCache, UpdateApiKey, UpdateDataSource, UpdateDomainName, UpdateFunction,
    UpdateGraphqlApi, UpdateResolver, UpdateSourceApiAssociation, UpdateType,
}

reviewed_deferrals! {
    "CreateChannelNamespace" => Requires(&["apiId", "name"], "Creates a ChannelNamespace for an Api ."),
    "DeleteChannelNamespace" => Requires(&["apiId", "name"], "Deletes a ChannelNamespace ."),
    "DeleteFunction" => Requires(&["apiId", "functionId"], "Deletes a Function ."),
    "GetChannelNamespace" => Requires(&["apiId", "name"], "Retrieves the channel namespace for a specified Api ."),
    "StartDataSourceIntrospection" => Output("introspectionId, introspectionStatus, introspectionStatusDetail", "Creates a new introspection. Returns the introspectionId of the new introspection after its creation."),
    "UpdateApi" => Requires(&["apiId", "name", "eventConfig"], "Updates an Api ."),
    "UpdateChannelNamespace" => Requires(&["apiId", "name"], "Updates a ChannelNamespace associated with an Api ."),
}
