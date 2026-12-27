use super::support::*;

plans! { part_0 {
    ("GetApi", arn_expanded_tagged("api", "apiArn", None, &["apiArn"], ("apiId", "ListApis", "apiId"), "tags")?),
}}

plans! { part_1 {
    ("GetDomainName", key_query_cursor("domainNameConfig", &["domainName"], Paginator::None, &["domainName"], Some("tags"), Some(("domainName", "ListDomainNames", "domainName")))?),
    ("GetFunction", denied(DenyReason::Content)),
    ("GetGraphqlApi", arn_expanded_tagged("graphqlApi", "arn", None, &["arn"], ("apiId", "ListGraphqlApis", "apiId"), "tags")?),
    ("ListApiKeys", denied(DenyReason::Secret)),
    ("ListApis", arn_tagged("apis", "apiArn", NEXT_TOKEN, &["apiArn"], "tags")?),
    ("ListChannelNamespaces", arn_expanded_tagged("channelNamespaces", "channelNamespaceArn", NEXT_TOKEN, &["channelNamespaceArn"], ("apiId", "ListApis", "apiId"), "tags")?),
    ("ListDataSources", arn_expanded("dataSources", "dataSourceArn", NEXT_TOKEN, &[], ("apiId", "ListGraphqlApis", "apiId"))?),
}}

plans! { part_2 {
    ("ListDomainNames", key_query_cursor("domainNameConfigs", &["domainName"], same_token("nextToken")?, &["domainName"], Some("tags"), None)?),
    ("ListFunctions", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("apiId", "ListGraphqlApis", "apiId")?,
            exclude_response_members: paths(&["functions.code", "functions.requestMappingTemplate", "functions.responseMappingTemplate"])?,
            ..super::regional_arn("functions", "functionArn", NEXT_TOKEN)?
        }),
    ("ListGraphqlApis", OperationOverlay {
            tags: Some(path("tags")?),
            queryable: vec![path("arn")?],
            fixed: fixed_string("owner", "CURRENT_ACCOUNT")?,
            ..super::regional_arn("graphqlApis", "arn", NEXT_TOKEN)?
        }),
    ("ListResolvers", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: bindings(&[
                ("apiId", "ListGraphqlApis", "apiId"),
                ("typeName", "ListTypes", "name"),
            ])?,
            exclude_response_members: paths(&["resolvers.code", "resolvers.requestMappingTemplate", "resolvers.responseMappingTemplate"])?,
            ..super::regional_arn("resolvers", "resolverArn", NEXT_TOKEN)?
        }),
    ("ListTypes", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("apiId", "ListGraphqlApis", "apiId")?,
            fixed: fixed_string("format", "SDL")?,
            ..super::regional_arn("types", "arn", NEXT_TOKEN)?
        }),
}}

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
