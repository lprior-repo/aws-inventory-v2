use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ExportApi",
            deferred_missing_binding(&["ApiId", "OutputType", "Specification"], ""),
        ),
        (
            "ListProductPages",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("PortalProductId")?,
                    Binding::From {
                        operation: name("ListPortalProducts")?,
                        path: path("PortalProductId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("ProductPageId")?],
                ..read(
                    "Items",
                    Identity::Arn(path("ProductPageArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetApi",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("ApiId")?,
                    Binding::From {
                        operation: name("GetApis")?,
                        path: path("ApiId")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("Tags")?),
                queryable: vec![path("ApiId")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("ApiId")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetApis",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("ApiId")?],
                ..read(
                    "Items",
                    Identity::Key(vec![path("ApiId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "GetAuthorizers",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("ApiId")?,
                    Binding::From {
                        operation: name("GetApis")?,
                        path: path("ApiId")?,
                    },
                )]
                .into_iter()
                .collect(),
                ..read(
                    "Items",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("ApiId")?),
                        IdentityField::Selected(path("AuthorizerId")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "GetDomainName",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("DomainName")?,
                    Binding::From {
                        operation: name("GetDomainNames")?,
                        path: path("DomainName")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("Tags")?),
                queryable: vec![path("DomainNameArn")?],
                ..read(
                    "$",
                    Identity::Arn(path("DomainNameArn")?),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetDomainNames",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("DomainName")?, path("DomainNameArn")?],
                ..read(
                    "Items",
                    Identity::Arn(path("DomainNameArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetRoutes",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("ApiId")?,
                    Binding::From {
                        operation: name("GetApis")?,
                        path: path("ApiId")?,
                    },
                )]
                .into_iter()
                .collect(),
                ..read(
                    "Items",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("ApiId")?),
                        IdentityField::Selected(path("RouteId")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "GetVpcLink",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("VpcLinkId")?,
                    Binding::From {
                        operation: name("GetVpcLinks")?,
                        path: path("VpcLinkId")?,
                    },
                )]
                .into_iter()
                .collect(),
                tags: Some(path("Tags")?),
                queryable: vec![path("VpcLinkId")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("VpcLinkId")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetVpcLinks",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("VpcLinkId")?],
                ..read(
                    "Items",
                    Identity::Key(vec![path("VpcLinkId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListPortalProducts",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("PortalProductArn")?, path("PortalProductId")?],
                ..read(
                    "Items",
                    Identity::Arn(path("PortalProductArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListPortals",
            OperationOverlay {
                tags: Some(path("Tags")?),
                queryable: vec![path("PortalArn")?, path("PortalId")?],
                ..read(
                    "Items",
                    Identity::Arn(path("PortalArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "ListProductRestEndpointPages",
        OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: [(
                path("PortalProductId")?,
                Binding::From {
                    operation: name("ListPortalProducts")?,
                    path: path("PortalProductId")?,
                },
            )]
            .into_iter()
            .collect(),
            exclude_response_members: vec![path("Items.Endpoint")?, path("Items.StatusException")?],
            queryable: vec![path("ProductRestEndpointPageId")?],
            ..read(
                "Items",
                Identity::Arn(path("ProductRestEndpointPageArn")?),
                Scope::Region,
                token("NextToken", "NextToken")?,
            )?
        },
    )])
}

pub(super) fn part_4() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "ListRoutingRules",
        OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: [(
                path("DomainName")?,
                Binding::From {
                    operation: name("GetDomainNames")?,
                    path: path("DomainName")?,
                },
            )]
            .into_iter()
            .collect(),
            queryable: vec![path("RoutingRuleArn")?, path("RoutingRuleId")?],
            ..read(
                "RoutingRules",
                Identity::Arn(path("RoutingRuleArn")?),
                Scope::Region,
                token("NextToken", "NextToken")?,
            )?
        },
    )])
}
// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CreateApi",
    "CreateApiMapping",
    "CreateAuthorizer",
    "CreateDeployment",
    "CreateDomainName",
    "CreateIntegration",
    "CreateIntegrationResponse",
    "CreateModel",
    "CreatePortal",
    "CreatePortalProduct",
    "CreateProductPage",
    "CreateProductRestEndpointPage",
    "CreateRoute",
    "CreateRouteResponse",
    "CreateRoutingRule",
    "CreateStage",
    "CreateVpcLink",
    "DeleteAccessLogSettings",
    "DeleteApi",
    "DeleteApiMapping",
    "DeleteAuthorizer",
    "DeleteCorsConfiguration",
    "DeleteDeployment",
    "DeleteDomainName",
    "DeleteIntegration",
    "DeleteIntegrationResponse",
    "DeleteModel",
    "DeletePortal",
    "DeletePortalProduct",
    "DeletePortalProductSharingPolicy",
    "DeleteProductPage",
    "DeleteProductRestEndpointPage",
    "DeleteRoute",
    "DeleteRouteRequestParameter",
    "DeleteRouteResponse",
    "DeleteRouteSettings",
    "DeleteRoutingRule",
    "DeleteStage",
    "DeleteVpcLink",
    "DisablePortal",
    "GetApiMapping",
    "GetApiMappings",
    "GetAuthorizer",
    "GetDeployment",
    "GetDeployments",
    "GetIntegration",
    "GetIntegrationResponse",
    "GetIntegrationResponses",
    "GetIntegrations",
    "GetModel",
    "GetModelTemplate",
    "GetModels",
    "GetPortal",
    "GetPortalProduct",
    "GetPortalProductSharingPolicy",
    "GetProductPage",
    "GetProductRestEndpointPage",
    "GetRoute",
    "GetRouteResponse",
    "GetRouteResponses",
    "GetRoutingRule",
    "GetStage",
    "GetStages",
    "GetTags",
    "ImportApi",
    "PreviewPortal",
    "PublishPortal",
    "PutPortalProductSharingPolicy",
    "PutRoutingRule",
    "ReimportApi",
    "ResetAuthorizersCache",
    "TagResource",
    "UntagResource",
    "UpdateApi",
    "UpdateApiMapping",
    "UpdateAuthorizer",
    "UpdateDeployment",
    "UpdateDomainName",
    "UpdateIntegration",
    "UpdateIntegrationResponse",
    "UpdateModel",
    "UpdatePortal",
    "UpdatePortalProduct",
    "UpdateProductPage",
    "UpdateProductRestEndpointPage",
    "UpdateRoute",
    "UpdateRouteResponse",
    "UpdateStage",
    "UpdateVpcLink",
];
