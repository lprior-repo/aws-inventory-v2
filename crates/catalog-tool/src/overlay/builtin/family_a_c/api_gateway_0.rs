use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateApiKey",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is id, value, name, customerId, description, enabled, createdDate, lastUpdatedDate, stageKeys, tags; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Create an ApiKey resource.",
            ),
        ),
        (
            "GenerateClientCertificate",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is clientCertificateId, description, pemEncodedCertificate, createdDate, expirationDate, tags; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Generates a ClientCertificate resource.",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetAccount",
            OperationOverlay {
                ..read(
                    "$",
                    Identity::Template(
                        "apigateway-account:{partition}:{account}:{region}".to_owned(),
                    ),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetApiKeys",
            OperationOverlay {
                fixed: [(path("includeValues")?, FixedValue::Boolean(false))]
                    .into_iter()
                    .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("id")?],
                ..read(
                    "items",
                    Identity::Key(vec![path("id")?]),
                    Scope::Region,
                    token("position", "position")?,
                )?
            },
        ),
        (
            "GetAuthorizers",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("restApiId")?,
                    Binding::From {
                        operation: name("GetRestApis")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                ..read(
                    "items",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("restApiId")?),
                        IdentityField::Selected(path("id")?),
                    ]),
                    Scope::Region,
                    token("position", "position")?,
                )?
            },
        ),
        (
            "GetClientCertificates",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("clientCertificateId")?],
                ..read(
                    "items",
                    Identity::Key(vec![path("clientCertificateId")?]),
                    Scope::Region,
                    token("position", "position")?,
                )?
            },
        ),
        (
            "GetBasePathMappings",
            deferred(
                "GetDomainNames includes PRIVATE endpoint domains, but GetBasePathMappings is supported only for public custom domains and this binding cannot filter by endpoint type.",
            ),
        ),
        (
            "GetDomainName",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("domainName")?,
                    Binding::From {
                        operation: name("GetDomainNames")?,
                        path: path("domainName")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("domainNameArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("domainNameArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetDomainNameAccessAssociations",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("domainNameAccessAssociationArn")?],
                ..read(
                    "items",
                    Identity::Arn(path("domainNameAccessAssociationArn")?),
                    Scope::Region,
                    token("position", "position")?,
                )?
            },
        ),
        (
            "GetDomainNames",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("domainNameArn")?],
                ..read(
                    "items",
                    Identity::Arn(path("domainNameArn")?),
                    Scope::Region,
                    token("position", "position")?,
                )?
            },
        ),
        (
            "GetRequestValidators",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("restApiId")?,
                    Binding::From {
                        operation: name("GetRestApis")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                ..read(
                    "items",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("restApiId")?),
                        IdentityField::Selected(path("id")?),
                    ]),
                    Scope::Region,
                    token("position", "position")?,
                )?
            },
        ),
        (
            "GetResources",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("restApiId")?,
                    Binding::From {
                        operation: name("GetRestApis")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                ..read(
                    "items",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("restApiId")?),
                        IdentityField::Selected(path("id")?),
                    ]),
                    Scope::Region,
                    token("position", "position")?,
                )?
            },
        ),
        (
            "GetRestApi",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("restApiId")?,
                    Binding::From {
                        operation: name("GetRestApis")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("id")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("id")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetRestApis",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("id")?],
                ..read(
                    "items",
                    Identity::Key(vec![path("id")?]),
                    Scope::Region,
                    token("position", "position")?,
                )?
            },
        ),
        (
            "GetModels",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("restApiId")?,
                    Binding::From {
                        operation: name("GetRestApis")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                exclude_response_members: vec![path("items.schema")?],
                queryable: vec![path("name")?],
                ..read(
                    "items",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("restApiId")?),
                        IdentityField::Selected(path("name")?),
                    ]),
                    Scope::Region,
                    token("position", "position")?,
                )?
            },
        ),
        ("GetUsagePlanKeys", denied(DenyReason::Secret)),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetSdkTypes",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is items; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Gets SDK types",
            ),
        ),
        (
            "GetUsagePlan",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("usagePlanId")?,
                    Binding::From {
                        operation: name("GetUsagePlans")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("id")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("id")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetUsagePlans",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("id")?],
                ..read(
                    "items",
                    Identity::Key(vec![path("id")?]),
                    Scope::Region,
                    token("position", "position")?,
                )?
            },
        ),
        (
            "GetVpcLink",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("vpcLinkId")?,
                    Binding::From {
                        operation: name("GetVpcLinks")?,
                        path: path("id")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("tags")?),
                queryable: vec![path("id")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("id")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetVpcLinks",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("id")?],
                ..read(
                    "items",
                    Identity::Key(vec![path("id")?]),
                    Scope::Region,
                    token("position", "position")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_4() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "UpdateAccount",
        deferred(
            "No safe resource collection plan is approved for this modeled operation. Its output is cloudwatchRoleArn, throttleSettings, features, apiKeyVersion; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Changes information about the current Account resource.",
        ),
    )])
}

// Reviewed deferrals, not inferred by operation name or model traits.
pub(in crate::overlay) const MODEL_DEFERRALS: &[&str] = &[
    "CreateAuthorizer",
    "CreateBasePathMapping",
    "CreateDeployment",
    "CreateDocumentationPart",
    "CreateDocumentationVersion",
    "CreateDomainName",
    "CreateDomainNameAccessAssociation",
    "CreateModel",
    "CreateRequestValidator",
    "CreateResource",
    "CreateRestApi",
    "CreateStage",
    "CreateUsagePlan",
    "CreateUsagePlanKey",
    "CreateVpcLink",
    "DeleteApiKey",
    "DeleteAuthorizer",
    "DeleteBasePathMapping",
    "DeleteClientCertificate",
    "DeleteDeployment",
    "DeleteDocumentationPart",
    "DeleteDocumentationVersion",
    "DeleteDomainName",
    "DeleteDomainNameAccessAssociation",
    "DeleteGatewayResponse",
    "DeleteIntegration",
    "DeleteIntegrationResponse",
    "DeleteMethod",
    "DeleteMethodResponse",
    "DeleteModel",
    "DeleteRequestValidator",
    "DeleteResource",
    "DeleteRestApi",
    "DeleteStage",
    "DeleteUsagePlan",
    "DeleteUsagePlanKey",
    "DeleteVpcLink",
    "FlushStageAuthorizersCache",
    "FlushStageCache",
    "GetApiKey",
    "GetAuthorizer",
    "GetBasePathMapping",
    "GetClientCertificate",
    "GetDeployment",
    "GetDeployments",
    "GetDocumentationPart",
    "GetDocumentationParts",
    "GetDocumentationVersion",
    "GetDocumentationVersions",
    "GetExport",
    "GetGatewayResponse",
    "GetGatewayResponses",
    "GetIntegration",
    "GetIntegrationResponse",
    "GetMethod",
    "GetMethodResponse",
    "GetModel",
    "GetModelTemplate",
    "GetRequestValidator",
    "GetResource",
    "GetSdk",
    "GetSdkType",
    "GetStage",
    "GetStages",
    "GetTags",
    "GetUsage",
    "GetUsagePlanKey",
    "ImportApiKeys",
    "ImportDocumentationParts",
    "ImportRestApi",
    "PutGatewayResponse",
    "PutIntegration",
    "PutIntegrationResponse",
    "PutMethod",
    "PutMethodResponse",
    "PutRestApi",
    "RejectDomainNameAccessAssociation",
    "TagResource",
    "TestInvokeAuthorizer",
    "TestInvokeMethod",
    "UntagResource",
    "UpdateApiKey",
    "UpdateAuthorizer",
    "UpdateBasePathMapping",
    "UpdateClientCertificate",
    "UpdateDeployment",
    "UpdateDocumentationPart",
    "UpdateDocumentationVersion",
    "UpdateDomainName",
    "UpdateGatewayResponse",
    "UpdateIntegration",
    "UpdateIntegrationResponse",
    "UpdateMethod",
    "UpdateMethodResponse",
    "UpdateModel",
    "UpdateRequestValidator",
    "UpdateResource",
    "UpdateRestApi",
    "UpdateStage",
    "UpdateUsage",
    "UpdateUsagePlan",
    "UpdateVpcLink",
];
