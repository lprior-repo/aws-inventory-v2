use super::support::*;
use crate::overlay::IdentityField;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateApi",
            deferred_missing_binding(&["Name", "ProtocolType"], "Creates an Api resource."),
        ),
        (
            "CreateApiMapping",
            deferred_missing_binding(&["ApiId", "DomainName", "Stage"], "Creates an API mapping."),
        ),
        (
            "CreateAuthorizer",
            deferred_missing_binding(
                &["ApiId", "AuthorizerType", "IdentitySource", "Name"],
                "Creates an Authorizer for an API.",
            ),
        ),
        (
            "CreateDeployment",
            deferred_missing_binding(&["ApiId"], "Creates a Deployment for an API."),
        ),
        (
            "CreateDomainName",
            deferred_missing_binding(&["DomainName"], "Creates a domain name."),
        ),
        (
            "CreateIntegration",
            deferred_missing_binding(&["ApiId", "IntegrationType"], "Creates an Integration."),
        ),
        (
            "CreateIntegrationResponse",
            deferred_missing_binding(
                &["ApiId", "IntegrationId", "IntegrationResponseKey"],
                "Creates an IntegrationResponses.",
            ),
        ),
        (
            "CreateModel",
            deferred_missing_binding(&["ApiId", "Name", "Schema"], "Creates a Model for an API."),
        ),
        (
            "CreatePortal",
            deferred_missing_binding(
                &["Authorization", "EndpointConfiguration", "PortalContent"],
                "Creates a portal.",
            ),
        ),
        (
            "CreatePortalProduct",
            deferred_missing_binding(&["DisplayName"], "Creates a new portal product."),
        ),
        (
            "CreateProductPage",
            deferred_missing_binding(
                &["DisplayContent", "PortalProductId"],
                "Creates a new product page for a portal product.",
            ),
        ),
        (
            "CreateProductRestEndpointPage",
            deferred_missing_binding(
                &["PortalProductId", "RestEndpointIdentifier"],
                "Creates a product REST endpoint page for a portal product.",
            ),
        ),
        (
            "CreateRoute",
            deferred_missing_binding(&["ApiId", "RouteKey"], "Creates a Route for an API."),
        ),
        (
            "CreateRouteResponse",
            deferred_missing_binding(
                &["ApiId", "RouteId", "RouteResponseKey"],
                "Creates a RouteResponse for a Route.",
            ),
        ),
        (
            "CreateRoutingRule",
            deferred_missing_binding(
                &["Actions", "Conditions", "DomainName", "Priority"],
                "Creates a RoutingRule.",
            ),
        ),
        (
            "CreateStage",
            deferred_missing_binding(&["ApiId", "StageName"], "Creates a Stage for an API."),
        ),
        (
            "CreateVpcLink",
            deferred_missing_binding(&["Name", "SubnetIds"], "Creates a VPC link."),
        ),
        (
            "DeleteAccessLogSettings",
            deferred_missing_binding(
                &["ApiId", "StageName"],
                "Deletes the AccessLogSettings for a Stage. To disable access logging for a Stage, delete its AccessLogSettings.",
            ),
        ),
        (
            "DeleteApi",
            deferred_missing_binding(&["ApiId"], "Deletes an Api resource."),
        ),
        (
            "DeleteApiMapping",
            deferred_missing_binding(&["ApiMappingId", "DomainName"], "Deletes an API mapping."),
        ),
        (
            "DeleteAuthorizer",
            deferred_missing_binding(&["ApiId", "AuthorizerId"], "Deletes an Authorizer."),
        ),
        (
            "DeleteCorsConfiguration",
            deferred_missing_binding(&["ApiId"], "Deletes a CORS configuration."),
        ),
        (
            "DeleteDeployment",
            deferred_missing_binding(&["ApiId", "DeploymentId"], "Deletes a Deployment."),
        ),
        (
            "DeleteDomainName",
            deferred_missing_binding(&["DomainName"], "Deletes a domain name."),
        ),
        (
            "DeleteIntegration",
            deferred_missing_binding(&["ApiId", "IntegrationId"], "Deletes an Integration."),
        ),
        (
            "DeleteIntegrationResponse",
            deferred_missing_binding(
                &["ApiId", "IntegrationId", "IntegrationResponseId"],
                "Deletes an IntegrationResponses.",
            ),
        ),
        (
            "DeleteModel",
            deferred_missing_binding(&["ApiId", "ModelId"], "Deletes a Model."),
        ),
        (
            "DeletePortal",
            deferred_missing_binding(&["PortalId"], "Deletes a portal."),
        ),
        (
            "DeletePortalProduct",
            deferred_missing_binding(&["PortalProductId"], "Deletes a portal product."),
        ),
        (
            "DeletePortalProductSharingPolicy",
            deferred_missing_binding(
                &["PortalProductId"],
                "Deletes the sharing policy for a portal product.",
            ),
        ),
        (
            "DeleteProductPage",
            deferred_missing_binding(
                &["PortalProductId", "ProductPageId"],
                "Deletes a product page of a portal product.",
            ),
        ),
        (
            "DeleteProductRestEndpointPage",
            deferred_missing_binding(
                &["PortalProductId", "ProductRestEndpointPageId"],
                "Deletes a product REST endpoint page.",
            ),
        ),
        (
            "DeleteRoute",
            deferred_missing_binding(&["ApiId", "RouteId"], "Deletes a Route."),
        ),
        (
            "DeleteRouteRequestParameter",
            deferred_missing_binding(
                &["ApiId", "RequestParameterKey", "RouteId"],
                "Deletes a route request parameter. Supported only for WebSocket APIs.",
            ),
        ),
        (
            "DeleteRouteResponse",
            deferred_missing_binding(
                &["ApiId", "RouteId", "RouteResponseId"],
                "Deletes a RouteResponse.",
            ),
        ),
        (
            "DeleteRouteSettings",
            deferred_missing_binding(
                &["ApiId", "RouteKey", "StageName"],
                "Deletes the RouteSettings for a stage.",
            ),
        ),
        (
            "DeleteRoutingRule",
            deferred_missing_binding(&["DomainName", "RoutingRuleId"], "Deletes a routing rule."),
        ),
        (
            "DeleteStage",
            deferred_missing_binding(&["ApiId", "StageName"], "Deletes a Stage."),
        ),
        (
            "DeleteVpcLink",
            deferred_missing_binding(&["VpcLinkId"], "Deletes a VPC link."),
        ),
        (
            "DisablePortal",
            deferred_missing_binding(&["PortalId"], "Deletes the publication of a portal portal."),
        ),
        (
            "ExportApi",
            deferred_missing_binding(&["ApiId", "OutputType", "Specification"], ""),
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
            "GetApiMapping",
            deferred_missing_binding(&["ApiMappingId", "DomainName"], "Gets an API mapping."),
        ),
        (
            "GetApiMappings",
            deferred_missing_binding(&["DomainName"], "Gets API mappings."),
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
            "GetAuthorizer",
            deferred_missing_binding(&["ApiId", "AuthorizerId"], "Gets an Authorizer."),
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
            "GetDeployment",
            deferred_missing_binding(&["ApiId", "DeploymentId"], "Gets a Deployment."),
        ),
        (
            "GetDeployments",
            deferred_missing_binding(&["ApiId"], "Gets the Deployments for an API."),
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
        (
            "GetIntegration",
            deferred_missing_binding(&["ApiId", "IntegrationId"], "Gets an Integration."),
        ),
        (
            "GetIntegrationResponse",
            deferred_missing_binding(
                &["ApiId", "IntegrationId", "IntegrationResponseId"],
                "Gets an IntegrationResponses.",
            ),
        ),
        (
            "GetIntegrationResponses",
            deferred_missing_binding(
                &["ApiId", "IntegrationId"],
                "Gets the IntegrationResponses for an Integration.",
            ),
        ),
        (
            "GetIntegrations",
            deferred_missing_binding(&["ApiId"], "Gets the Integrations for an API."),
        ),
        (
            "GetModel",
            deferred_missing_binding(&["ApiId", "ModelId"], "Gets a Model."),
        ),
        (
            "GetModelTemplate",
            deferred_missing_binding(&["ApiId", "ModelId"], "Gets a model template."),
        ),
        (
            "GetModels",
            deferred_missing_binding(&["ApiId"], "Gets the Models for an API."),
        ),
        (
            "GetPortal",
            deferred_missing_binding(&["PortalId"], "Gets a portal."),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetPortalProduct",
            deferred_missing_binding(&["PortalProductId"], "Gets a portal product."),
        ),
        (
            "GetPortalProductSharingPolicy",
            deferred_missing_binding(
                &["PortalProductId"],
                "Gets the sharing policy for a portal product.",
            ),
        ),
        (
            "GetProductPage",
            deferred_missing_binding(
                &["PortalProductId", "ProductPageId"],
                "Gets a product page of a portal product.",
            ),
        ),
        (
            "GetProductRestEndpointPage",
            deferred_missing_binding(
                &["PortalProductId", "ProductRestEndpointPageId"],
                "Gets a product REST endpoint page.",
            ),
        ),
        (
            "GetRoute",
            deferred_missing_binding(&["ApiId", "RouteId"], "Gets a Route."),
        ),
        (
            "GetRouteResponse",
            deferred_missing_binding(
                &["ApiId", "RouteId", "RouteResponseId"],
                "Gets a RouteResponse.",
            ),
        ),
        (
            "GetRouteResponses",
            deferred_missing_binding(
                &["ApiId", "RouteId"],
                "Gets the RouteResponses for a Route.",
            ),
        ),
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
            "GetRoutingRule",
            deferred_missing_binding(&["DomainName", "RoutingRuleId"], "Gets a routing rule."),
        ),
        (
            "GetStage",
            deferred_missing_binding(&["ApiId", "StageName"], "Gets a Stage."),
        ),
        (
            "GetStages",
            deferred_missing_binding(&["ApiId"], "Gets the Stages for an API."),
        ),
        (
            "GetTags",
            deferred_missing_binding(&["ResourceArn"], "Gets a collection of Tag resources."),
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
            "ImportApi",
            deferred_missing_binding(&["Body"], "Imports an API."),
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
        (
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
                exclude_response_members: vec![
                    path("Items.Endpoint")?,
                    path("Items.StatusException")?,
                ],
                queryable: vec![path("ProductRestEndpointPageId")?],
                ..read(
                    "Items",
                    Identity::Arn(path("ProductRestEndpointPageArn")?),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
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
        ),
        (
            "PreviewPortal",
            deferred_missing_binding(&["PortalId"], "Creates a portal preview."),
        ),
        (
            "PublishPortal",
            deferred_missing_binding(&["PortalId"], "Publishes a portal."),
        ),
        (
            "PutPortalProductSharingPolicy",
            deferred_missing_binding(
                &["PolicyDocument", "PortalProductId"],
                "Updates the sharing policy for a portal product.",
            ),
        ),
        (
            "PutRoutingRule",
            deferred_missing_binding(
                &[
                    "Actions",
                    "Conditions",
                    "DomainName",
                    "Priority",
                    "RoutingRuleId",
                ],
                "Updates a routing rule.",
            ),
        ),
        (
            "ReimportApi",
            deferred_missing_binding(&["ApiId", "Body"], "Puts an Api resource."),
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ResetAuthorizersCache",
            deferred_missing_binding(
                &["ApiId", "StageName"],
                "Resets all authorizer cache entries on a stage. Supported only for HTTP APIs.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "Creates a new Tag resource to represent a tag.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(&["ResourceArn", "TagKeys"], "Deletes a Tag."),
        ),
        (
            "UpdateApi",
            deferred_missing_binding(&["ApiId"], "Updates an Api resource."),
        ),
        (
            "UpdateApiMapping",
            deferred_missing_binding(&["ApiId", "ApiMappingId", "DomainName"], "The API mapping."),
        ),
        (
            "UpdateAuthorizer",
            deferred_missing_binding(&["ApiId", "AuthorizerId"], "Updates an Authorizer."),
        ),
        (
            "UpdateDeployment",
            deferred_missing_binding(&["ApiId", "DeploymentId"], "Updates a Deployment."),
        ),
        (
            "UpdateDomainName",
            deferred_missing_binding(&["DomainName"], "Updates a domain name."),
        ),
        (
            "UpdateIntegration",
            deferred_missing_binding(&["ApiId", "IntegrationId"], "Updates an Integration."),
        ),
        (
            "UpdateIntegrationResponse",
            deferred_missing_binding(
                &["ApiId", "IntegrationId", "IntegrationResponseId"],
                "Updates an IntegrationResponses.",
            ),
        ),
        (
            "UpdateModel",
            deferred_missing_binding(&["ApiId", "ModelId"], "Updates a Model."),
        ),
        (
            "UpdatePortal",
            deferred_missing_binding(&["PortalId"], "Updates a portal."),
        ),
        (
            "UpdatePortalProduct",
            deferred_missing_binding(&["PortalProductId"], "Updates the portal product."),
        ),
        (
            "UpdateProductPage",
            deferred_missing_binding(
                &["PortalProductId", "ProductPageId"],
                "Updates a product page of a portal product.",
            ),
        ),
        (
            "UpdateProductRestEndpointPage",
            deferred_missing_binding(
                &["PortalProductId", "ProductRestEndpointPageId"],
                "Updates a product REST endpoint page.",
            ),
        ),
        (
            "UpdateRoute",
            deferred_missing_binding(&["ApiId", "RouteId"], "Updates a Route."),
        ),
        (
            "UpdateRouteResponse",
            deferred_missing_binding(
                &["ApiId", "RouteId", "RouteResponseId"],
                "Updates a RouteResponse.",
            ),
        ),
        (
            "UpdateStage",
            deferred_missing_binding(&["ApiId", "StageName"], "Updates a Stage."),
        ),
        (
            "UpdateVpcLink",
            deferred_missing_binding(&["VpcLinkId"], "Updates a VPC link."),
        ),
    ])
}
