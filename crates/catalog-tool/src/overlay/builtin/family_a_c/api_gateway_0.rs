use super::support::*;
use crate::overlay::IdentityField;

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
                bind: from_binding("restApiId", "GetRestApis", "id")?,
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
                bind: from_binding("domainName", "GetDomainNames", "domainName")?,
                tags: Some(path("tags")?),
                queryable: vec![path("domainNameArn")?],
                ..super::regional_arn("$", "domainNameArn", None)?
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
                ..super::regional_arn(
                    "items",
                    "domainNameAccessAssociationArn",
                    Some(("position", "position")),
                )?
            },
        ),
        (
            "GetDomainNames",
            OperationOverlay {
                tags: Some(path("tags")?),
                queryable: vec![path("domainNameArn")?],
                ..super::regional_arn("items", "domainNameArn", Some(("position", "position")))?
            },
        ),
        (
            "GetRequestValidators",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("restApiId", "GetRestApis", "id")?,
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
                bind: from_binding("restApiId", "GetRestApis", "id")?,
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
                bind: from_binding("restApiId", "GetRestApis", "id")?,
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
                bind: from_binding("restApiId", "GetRestApis", "id")?,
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
            "GetUsagePlan",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("usagePlanId", "GetUsagePlans", "id")?,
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
                bind: from_binding("vpcLinkId", "GetVpcLinks", "id")?,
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

reviewed_deferrals! {
    "CreateApiKey" => Output("id, value, name, customerId, description, enabled, createdDate, lastUpdatedDate, stageKeys, tags", "Create an ApiKey resource."),
    "GenerateClientCertificate" => Output("clientCertificateId, description, pemEncodedCertificate, createdDate, expirationDate, tags", "Generates a ClientCertificate resource."),
    "GetSdkTypes" => Output("items", "Gets SDK types"),
}
