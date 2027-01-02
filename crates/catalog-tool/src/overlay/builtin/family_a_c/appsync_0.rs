service_policy! { "appsync";
    calls plans [
        ("GetApi", arn_expanded_tagged("api", "apiArn", &None, &["apiArn"], &expanded_tagged(&("apiId", "ListApis", "apiId"), "tags"))?),
        ("GetDomainName", key_query_cursor("domainNameConfig", &["domainName"], Paginator::None, &["domainName"], &key_query_options(Some("tags"), &Some(("domainName", "ListDomainNames", "domainName"))))?),
        ("GetFunction", denied(DenyReason::Content)),
        ("GetGraphqlApi", arn_expanded_tagged("graphqlApi", "arn", &None, &["arn"], &expanded_tagged(&("apiId", "ListGraphqlApis", "apiId"), "tags"))?),
        ("ListApiKeys", denied(DenyReason::Secret)),
        ("ListApis", arn_tagged("apis", "apiArn", &NEXT_TOKEN, &["apiArn"], "tags")?),
        ("ListChannelNamespaces", arn_expanded_tagged("channelNamespaces", "channelNamespaceArn", &NEXT_TOKEN, &["channelNamespaceArn"], &expanded_tagged(&("apiId", "ListApis", "apiId"), "tags"))?),
        ("ListDataSources", arn_expanded("dataSources", "dataSourceArn", &NEXT_TOKEN, &[], ("apiId", "ListGraphqlApis", "apiId"))?),
        ("ListDomainNames", key_query_cursor("domainNameConfigs", &["domainName"], same_token("nextToken")?, &["domainName"], &key_query_options(Some("tags"), &None))?),
        ("ListFunctions", project!(
                super::regional_arn("functions", "functionArn", &NEXT_TOKEN)?, [],
                exclude: paths(&["functions.code", "functions.requestMappingTemplate", "functions.responseMappingTemplate"])?,
                expand: from_binding("apiId", "ListGraphqlApis", "apiId")?)),
        ("ListGraphqlApis", project!(
                super::regional_arn("graphqlApis", "arn", &NEXT_TOKEN)?, ["arn"],
                fixed: fixed_string("owner", "CURRENT_ACCOUNT")?,
                tags: Some(path("tags")?))),
        ("ListResolvers", project!(
                super::regional_arn("resolvers", "resolverArn", &NEXT_TOKEN)?, [],
                exclude: paths(&["resolvers.code", "resolvers.requestMappingTemplate", "resolvers.responseMappingTemplate"])?,
                expand: bindings_with_context(&[("typeName", "ListTypes", "name")], &[("apiId", "ListTypes", "apiId")])?)),
        ("ListTypes", project!(
                super::regional_arn("types", "arn", &NEXT_TOKEN)?, [],
                fixed: fixed_string("format", "SDL")?,
                expand: from_binding("apiId", "ListGraphqlApis", "apiId")?)),
    ]
    review {
        "CreateChannelNamespace" => Requires(&["apiId", "name"], "Creates a ChannelNamespace for an Api ."),
        "DeleteChannelNamespace" => Requires(&["apiId", "name"], "Deletes a ChannelNamespace ."),
        "DeleteFunction" => Requires(&["apiId", "functionId"], "Deletes a Function ."),
        "GetChannelNamespace" => Requires(&["apiId", "name"], "Retrieves the channel namespace for a specified Api ."),
        "StartDataSourceIntrospection" => Output("introspectionId, introspectionStatus, introspectionStatusDetail", "Creates a new introspection. Returns the introspectionId of the new introspection after its creation."),
        "UpdateApi" => Requires(&["apiId", "name", "eventConfig"], "Updates an Api ."),
        "UpdateChannelNamespace" => Requires(&["apiId", "name"], "Updates a ChannelNamespace associated with an Api ."),
    }
    model [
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
    ]
}
