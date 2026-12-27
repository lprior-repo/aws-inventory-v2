use super::support::*;
use crate::overlay::IdentityField;

plans! { part_0 {
    ("ListProductPages", arn_expanded("Items", "ProductPageArn", NEXT_TOKEN_UPPER, &["ProductPageId"], ("PortalProductId", "ListPortalProducts", "PortalProductId"))?),
}}

plans! { part_1 {
    ("GetApi", key_query_cursor("$", &["ApiId"], Paginator::None, &["ApiId"], Some("Tags"), Some(("ApiId", "GetApis", "ApiId")))?),
    ("GetApis", key_query_cursor("Items", &["ApiId"], same_token("NextToken")?, &["ApiId"], Some("Tags"), None)?),
    ("GetAuthorizers", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("ApiId", "GetApis", "ApiId")?,
            ..read(
                "Items",
                Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("ApiId")?),
                    IdentityField::Selected(path("AuthorizerId")?),
                ]),
                Scope::Region,
                same_token("NextToken")?,
            )?
        }),
    ("GetDomainName", arn_expanded_tagged("$", "DomainNameArn", None, &["DomainNameArn"], ("DomainName", "GetDomainNames", "DomainName"), "Tags")?),
    ("GetDomainNames", arn_tagged("Items", "DomainNameArn", NEXT_TOKEN_UPPER, &["DomainName", "DomainNameArn"], "Tags")?),
}}

plans! { part_2 {
    ("GetRoutes", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("ApiId", "GetApis", "ApiId")?,
            ..read(
                "Items",
                Identity::CorrelatedKey(vec![
                    IdentityField::Request(path("ApiId")?),
                    IdentityField::Selected(path("RouteId")?),
                ]),
                Scope::Region,
                same_token("NextToken")?,
            )?
        }),
    ("GetVpcLink", key_query_cursor("$", &["VpcLinkId"], Paginator::None, &["VpcLinkId"], Some("Tags"), Some(("VpcLinkId", "GetVpcLinks", "VpcLinkId")))?),
    ("GetVpcLinks", key_query_cursor("Items", &["VpcLinkId"], same_token("NextToken")?, &["VpcLinkId"], Some("Tags"), None)?),
    ("ListPortalProducts", arn_tagged("Items", "PortalProductArn", NEXT_TOKEN_UPPER, &["PortalProductArn", "PortalProductId"], "Tags")?),
    ("ListPortals", arn_tagged("Items", "PortalArn", NEXT_TOKEN_UPPER, &["PortalArn", "PortalId"], "Tags")?),
}}

plans! { part_3 {
    ("ListProductRestEndpointPages", OperationOverlay {
            class: Some(OverlayClass::Expand),
            bind: from_binding("PortalProductId", "ListPortalProducts", "PortalProductId")?,
            exclude_response_members: vec![path("Items.Endpoint")?, path("Items.StatusException")?],
            queryable: vec![path("ProductRestEndpointPageId")?],
            ..super::regional_arn(
                "Items",
                "ProductRestEndpointPageArn",
                NEXT_TOKEN_UPPER,
            )?
        }),
}}

plans! { part_4 {
    ("ListRoutingRules", arn_expanded("RoutingRules", "RoutingRuleArn", NEXT_TOKEN_UPPER, &["RoutingRuleArn", "RoutingRuleId"], ("DomainName", "GetDomainNames", "DomainName"))?),
}}
model_deferrals! { pub(super),
    CreateApi, CreateApiMapping, CreateAuthorizer, CreateDeployment, CreateDomainName,
    CreateIntegration, CreateIntegrationResponse, CreateModel, CreatePortal, CreatePortalProduct,
    CreateProductPage, CreateProductRestEndpointPage, CreateRoute, CreateRouteResponse,
    CreateRoutingRule, CreateStage, CreateVpcLink, DeleteAccessLogSettings, DeleteApi,
    DeleteApiMapping, DeleteAuthorizer, DeleteCorsConfiguration, DeleteDeployment, DeleteDomainName,
    DeleteIntegration, DeleteIntegrationResponse, DeleteModel, DeletePortal, DeletePortalProduct,
    DeletePortalProductSharingPolicy, DeleteProductPage, DeleteProductRestEndpointPage, DeleteRoute,
    DeleteRouteRequestParameter, DeleteRouteResponse, DeleteRouteSettings, DeleteRoutingRule,
    DeleteStage, DeleteVpcLink, DisablePortal, GetApiMapping, GetApiMappings, GetAuthorizer,
    GetDeployment, GetDeployments, GetIntegration, GetIntegrationResponse, GetIntegrationResponses,
    GetIntegrations, GetModel, GetModelTemplate, GetModels, GetPortal, GetPortalProduct,
    GetPortalProductSharingPolicy, GetProductPage, GetProductRestEndpointPage, GetRoute,
    GetRouteResponse, GetRouteResponses, GetRoutingRule, GetStage, GetStages, GetTags, ImportApi,
    PreviewPortal, PublishPortal, PutPortalProductSharingPolicy, PutRoutingRule, ReimportApi,
    ResetAuthorizersCache, TagResource, UntagResource, UpdateApi, UpdateApiMapping,
    UpdateAuthorizer, UpdateDeployment, UpdateDomainName, UpdateIntegration,
    UpdateIntegrationResponse, UpdateModel, UpdatePortal, UpdatePortalProduct, UpdateProductPage,
    UpdateProductRestEndpointPage, UpdateRoute, UpdateRouteResponse, UpdateStage, UpdateVpcLink,
}

reviewed_deferrals! {
    "ExportApi" => Requires(&["ApiId", "OutputType", "Specification"], ""),
}
