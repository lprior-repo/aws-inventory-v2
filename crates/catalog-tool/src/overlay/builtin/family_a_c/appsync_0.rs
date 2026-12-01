use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateChannelNamespace",
            deferred_missing_binding(
                &["apiId", "name"],
                "Creates a ChannelNamespace for an Api .",
            ),
        ),
        (
            "DeleteChannelNamespace",
            deferred_missing_binding(&["apiId", "name"], "Deletes a ChannelNamespace ."),
        ),
        (
            "DeleteFunction",
            deferred_missing_binding(&["apiId", "functionId"], "Deletes a Function ."),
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
            "GetChannelNamespace",
            deferred_missing_binding(
                &["apiId", "name"],
                "Retrieves the channel namespace for a specified Api .",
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
            "StartDataSourceIntrospection",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is introspectionId, introspectionStatus, introspectionStatusDetail; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Creates a new introspection. Returns the introspectionId of the new introspection after its creation.",
            ),
        ),
        (
            "UpdateApi",
            deferred_missing_binding(&["apiId", "name", "eventConfig"], "Updates an Api ."),
        ),
        (
            "UpdateChannelNamespace",
            deferred_missing_binding(
                &["apiId", "name"],
                "Updates a ChannelNamespace associated with an Api .",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateApi",
    "AssociateMergedGraphqlApi",
    "AssociateSourceGraphqlApi",
    "CreateApi",
    "CreateApiCache",
    "CreateApiKey",
    "CreateDataSource",
    "CreateDomainName",
    "CreateFunction",
    "CreateGraphqlApi",
    "CreateResolver",
    "CreateType",
    "DeleteApi",
    "DeleteApiCache",
    "DeleteApiKey",
    "DeleteDataSource",
    "DeleteDomainName",
    "DeleteGraphqlApi",
    "DeleteResolver",
    "DeleteType",
    "DisassociateApi",
    "DisassociateMergedGraphqlApi",
    "DisassociateSourceGraphqlApi",
    "EvaluateCode",
    "EvaluateMappingTemplate",
    "FlushApiCache",
    "GetApiAssociation",
    "GetApiCache",
    "GetDataSource",
    "GetDataSourceIntrospection",
    "GetGraphqlApiEnvironmentVariables",
    "GetIntrospectionSchema",
    "GetResolver",
    "GetSchemaCreationStatus",
    "GetSourceApiAssociation",
    "GetType",
    "ListResolversByFunction",
    "ListSourceApiAssociations",
    "ListTagsForResource",
    "ListTypesByAssociation",
    "PutGraphqlApiEnvironmentVariables",
    "StartSchemaCreation",
    "StartSchemaMerge",
    "TagResource",
    "UntagResource",
    "UpdateApiCache",
    "UpdateApiKey",
    "UpdateDataSource",
    "UpdateDomainName",
    "UpdateFunction",
    "UpdateGraphqlApi",
    "UpdateResolver",
    "UpdateSourceApiAssociation",
    "UpdateType",
];
