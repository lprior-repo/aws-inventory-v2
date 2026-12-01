use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AssociateApi",
            deferred_missing_binding(
                &["domainName", "apiId"],
                "Maps an endpoint to your custom domain.",
            ),
        ),
        (
            "AssociateMergedGraphqlApi",
            deferred_missing_binding(
                &["sourceApiIdentifier", "mergedApiIdentifier"],
                "Creates an association between a Merged API and source API using the source API's identifier.",
            ),
        ),
        (
            "AssociateSourceGraphqlApi",
            deferred_missing_binding(
                &["mergedApiIdentifier", "sourceApiIdentifier"],
                "Creates an association between a Merged API and source API using the Merged API's identifier.",
            ),
        ),
        (
            "CreateApi",
            deferred_missing_binding(
                &["name", "eventConfig"],
                "Creates an Api object. Use this operation to create an AppSync API with your preferred configuration, such as an Event API that provides real-time message publishing and message subscriptions over WebSockets.",
            ),
        ),
        (
            "CreateApiCache",
            deferred_missing_binding(
                &["apiId", "ttl", "apiCachingBehavior", "type"],
                "Creates a cache for the GraphQL API.",
            ),
        ),
        (
            "CreateApiKey",
            deferred_missing_binding(
                &["apiId"],
                "Creates a unique key that you can distribute to clients who invoke your API.",
            ),
        ),
        (
            "CreateChannelNamespace",
            deferred_missing_binding(
                &["apiId", "name"],
                "Creates a ChannelNamespace for an Api .",
            ),
        ),
        (
            "CreateDataSource",
            deferred_missing_binding(&["apiId", "name", "type"], "Creates a DataSource object."),
        ),
        (
            "CreateDomainName",
            deferred_missing_binding(
                &["domainName", "certificateArn"],
                "Creates a custom DomainName object.",
            ),
        ),
        (
            "CreateFunction",
            deferred_missing_binding(
                &["apiId", "name", "dataSourceName"],
                "Creates a Function object. A function is a reusable entity. You can use multiple functions to compose the resolver logic.",
            ),
        ),
        (
            "CreateGraphqlApi",
            deferred_missing_binding(
                &["name", "authenticationType"],
                "Creates a GraphqlApi object.",
            ),
        ),
        (
            "CreateResolver",
            deferred_missing_binding(
                &["apiId", "typeName", "fieldName"],
                "Creates a Resolver object. A resolver converts incoming requests into a format that a data source can understand, and converts the data source's responses into GraphQL.",
            ),
        ),
        (
            "CreateType",
            deferred_missing_binding(&["apiId", "definition", "format"], "Creates a Type object."),
        ),
        (
            "DeleteApi",
            deferred_missing_binding(&["apiId"], "Deletes an Api object"),
        ),
        (
            "DeleteApiCache",
            deferred_missing_binding(&["apiId"], "Deletes an ApiCache object."),
        ),
        (
            "DeleteApiKey",
            deferred_missing_binding(&["apiId", "id"], "Deletes an API key."),
        ),
        (
            "DeleteChannelNamespace",
            deferred_missing_binding(&["apiId", "name"], "Deletes a ChannelNamespace ."),
        ),
        (
            "DeleteDataSource",
            deferred_missing_binding(&["apiId", "name"], "Deletes a DataSource object."),
        ),
        (
            "DeleteDomainName",
            deferred_missing_binding(&["domainName"], "Deletes a custom DomainName object."),
        ),
        (
            "DeleteFunction",
            deferred_missing_binding(&["apiId", "functionId"], "Deletes a Function ."),
        ),
        (
            "DeleteGraphqlApi",
            deferred_missing_binding(&["apiId"], "Deletes a GraphqlApi object."),
        ),
        (
            "DeleteResolver",
            deferred_missing_binding(
                &["apiId", "typeName", "fieldName"],
                "Deletes a Resolver object.",
            ),
        ),
        (
            "DeleteType",
            deferred_missing_binding(&["apiId", "typeName"], "Deletes a Type object."),
        ),
        (
            "DisassociateApi",
            deferred_missing_binding(
                &["domainName"],
                "Removes an ApiAssociation object from a custom domain.",
            ),
        ),
        (
            "DisassociateMergedGraphqlApi",
            deferred_missing_binding(
                &["sourceApiIdentifier", "associationId"],
                "Deletes an association between a Merged API and source API using the source API's identifier and the association ID.",
            ),
        ),
        (
            "DisassociateSourceGraphqlApi",
            deferred_missing_binding(
                &["mergedApiIdentifier", "associationId"],
                "Deletes an association between a Merged API and source API using the Merged API's identifier and the association ID.",
            ),
        ),
        (
            "EvaluateCode",
            deferred_missing_binding(
                &["runtime", "code", "context"],
                "Evaluates the given code and returns the response. The code definition requirements depend on the specified runtime. For APPSYNC_JS runtimes, the code defines the request and response functions. The request function takes the…",
            ),
        ),
        (
            "EvaluateMappingTemplate",
            deferred_missing_binding(
                &["template", "context"],
                "Evaluates a given template and returns the response. The mapping template can be a request or response template. Request templates take the incoming request after a GraphQL operation is parsed and convert it into a request…",
            ),
        ),
        (
            "FlushApiCache",
            deferred_missing_binding(&["apiId"], "Flushes an ApiCache object."),
        ),
        (
            "GetApi",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("apiId")?,
                    Binding::From {
                        operation: name("ListApis")?,
                        path: path("apiId")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("apiArn")?],
                ..read(
                    "api",
                    Identity::Arn(path("apiArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetApiAssociation",
            deferred_missing_binding(&["domainName"], "Retrieves an ApiAssociation object."),
        ),
        (
            "GetApiCache",
            deferred_missing_binding(&["apiId"], "Retrieves an ApiCache object."),
        ),
        (
            "GetChannelNamespace",
            deferred_missing_binding(
                &["apiId", "name"],
                "Retrieves the channel namespace for a specified Api .",
            ),
        ),
        (
            "GetDataSource",
            deferred_missing_binding(&["apiId", "name"], "Retrieves a DataSource object."),
        ),
        (
            "GetDataSourceIntrospection",
            deferred_missing_binding(
                &["introspectionId"],
                "Retrieves the record of an existing introspection. If the retrieval is successful, the result of the instrospection will also be returned. If the retrieval fails the operation, an error message will be returned instead.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetDomainName",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("domainName")?,
                    Binding::From {
                        operation: name("ListDomainNames")?,
                        path: path("domainName")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("domainName")?],
                ..read(
                    "domainNameConfig",
                    Identity::Key(vec![path("domainName")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        ("GetFunction", denied(DenyReason::Content)),
        (
            "GetGraphqlApi",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("apiId")?,
                    Binding::From {
                        operation: name("ListGraphqlApis")?,
                        path: path("apiId")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                ..read(
                    "graphqlApi",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetGraphqlApiEnvironmentVariables",
            deferred_missing_binding(
                &["apiId"],
                "Retrieves the list of environmental variable key-value pairs associated with an API by its ID value.",
            ),
        ),
        (
            "GetIntrospectionSchema",
            deferred_missing_binding(
                &["apiId", "format"],
                "Retrieves the introspection schema for a GraphQL API.",
            ),
        ),
        (
            "GetResolver",
            deferred_missing_binding(
                &["apiId", "typeName", "fieldName"],
                "Retrieves a Resolver object.",
            ),
        ),
        (
            "GetSchemaCreationStatus",
            deferred_missing_binding(
                &["apiId"],
                "Retrieves the current status of a schema creation operation.",
            ),
        ),
        (
            "GetSourceApiAssociation",
            deferred_missing_binding(
                &["mergedApiIdentifier", "associationId"],
                "Retrieves a SourceApiAssociation object.",
            ),
        ),
        (
            "GetType",
            deferred_missing_binding(&["apiId", "typeName", "format"], "Retrieves a Type object."),
        ),
        ("ListApiKeys", denied(DenyReason::Secret)),
        (
            "ListApis",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("apiArn")?],
                ..read(
                    "apis",
                    Identity::Arn(path("apiArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListChannelNamespaces",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("apiId")?,
                    Binding::From {
                        operation: name("ListApis")?,
                        path: path("apiId")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("channelNamespaceArn")?],
                ..read(
                    "channelNamespaces",
                    Identity::Arn(path("channelNamespaceArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListDataSources",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("apiId")?,
                    Binding::From {
                        operation: name("ListGraphqlApis")?,
                        path: path("apiId")?,
                    },
                )]
                .into_iter()
                .collect(),
                ..read(
                    "dataSources",
                    Identity::Arn(path("dataSourceArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListDomainNames",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("domainName")?],
                ..read(
                    "domainNameConfigs",
                    Identity::Key(vec![path("domainName")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListFunctions",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("apiId")?,
                    Binding::From {
                        operation: name("ListGraphqlApis")?,
                        path: path("apiId")?,
                    },
                )]
                .into_iter()
                .collect(),
                exclude_response_members: vec![
                    path("functions.code")?,
                    path("functions.requestMappingTemplate")?,
                    path("functions.responseMappingTemplate")?,
                ],
                ..read(
                    "functions",
                    Identity::Arn(path("functionArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListGraphqlApis",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("arn")?],
                fixed: [(
                    path("owner")?,
                    FixedValue::String("CURRENT_ACCOUNT".to_owned()),
                )]
                .into_iter()
                .collect(),
                ..read(
                    "graphqlApis",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListResolvers",
            OperationOverlay {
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
                ..read(
                    "resolvers",
                    Identity::Arn(path("resolverArn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListResolversByFunction",
            deferred(
                "ListResolvers already enumerates every resolver for each API type; this function-filtered subset adds no resource coverage.",
            ),
        ),
        (
            "ListSourceApiAssociations",
            deferred(
                "ListGraphqlApis includes non-MERGED APIs, but SourceApiAssociations are valid only for merged APIs and the list plan cannot filter by API type.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(&["resourceArn"], "Lists the tags for a resource."),
        ),
        (
            "ListTypes",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("apiId")?,
                    Binding::From {
                        operation: name("ListGraphqlApis")?,
                        path: path("apiId")?,
                    },
                )]
                .into_iter()
                .collect(),
                fixed: [(path("format")?, FixedValue::String("SDL".to_owned()))]
                    .into_iter()
                    .collect(),
                ..read(
                    "types",
                    Identity::Arn(path("arn")?),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListTypesByAssociation",
            deferred(
                "Requires an association from ListSourceApiAssociations, whose merged-API-only scope cannot be safely selected from the mixed ListGraphqlApis collection.",
            ),
        ),
        (
            "PutGraphqlApiEnvironmentVariables",
            deferred_missing_binding(
                &["apiId", "environmentVariables"],
                "Creates a list of environmental variables in an API by its ID value. When creating an environmental variable, it must follow the constraints below: Both JavaScript and VTL templates support environmental variables. Environmental…",
            ),
        ),
        (
            "StartDataSourceIntrospection",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is introspectionId, introspectionStatus, introspectionStatusDetail; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates a new introspection. Returns the introspectionId of the new introspection after its creation.",
            ),
        ),
        (
            "StartSchemaCreation",
            deferred_missing_binding(
                &["apiId", "definition"],
                "Adds a new schema to your GraphQL API. This operation is asynchronous. Use to determine when it has completed.",
            ),
        ),
        (
            "StartSchemaMerge",
            deferred_missing_binding(
                &["associationId", "mergedApiIdentifier"],
                "Initiates a merge operation. Returns a status that shows the result of the merge operation.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Tags a resource with user-supplied tags.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(&["resourceArn", "tagKeys"], "Untags a resource."),
        ),
        (
            "UpdateApi",
            deferred_missing_binding(&["apiId", "name", "eventConfig"], "Updates an Api ."),
        ),
        (
            "UpdateApiCache",
            deferred_missing_binding(
                &["apiId", "ttl", "apiCachingBehavior", "type"],
                "Updates the cache for the GraphQL API.",
            ),
        ),
        (
            "UpdateApiKey",
            deferred_missing_binding(
                &["apiId", "id"],
                "Updates an API key. You can update the key as long as it's not deleted.",
            ),
        ),
        (
            "UpdateChannelNamespace",
            deferred_missing_binding(
                &["apiId", "name"],
                "Updates a ChannelNamespace associated with an Api .",
            ),
        ),
        (
            "UpdateDataSource",
            deferred_missing_binding(&["apiId", "name", "type"], "Updates a DataSource object."),
        ),
        (
            "UpdateDomainName",
            deferred_missing_binding(&["domainName"], "Updates a custom DomainName object."),
        ),
        (
            "UpdateFunction",
            deferred_missing_binding(
                &["apiId", "name", "functionId", "dataSourceName"],
                "Updates a Function object.",
            ),
        ),
        (
            "UpdateGraphqlApi",
            deferred_missing_binding(
                &["apiId", "name", "authenticationType"],
                "Updates a GraphqlApi object.",
            ),
        ),
        (
            "UpdateResolver",
            deferred_missing_binding(
                &["apiId", "typeName", "fieldName"],
                "Updates a Resolver object.",
            ),
        ),
        (
            "UpdateSourceApiAssociation",
            deferred_missing_binding(
                &["associationId", "mergedApiIdentifier"],
                "Updates some of the configuration choices of a particular source API association.",
            ),
        ),
        (
            "UpdateType",
            deferred_missing_binding(&["apiId", "typeName", "format"], "Updates a Type object."),
        ),
    ])
}
