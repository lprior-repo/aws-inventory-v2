use super::support::*;
use crate::overlay::IdentityField;

plans! { part_0 {
    ("ListProductPages", project!(
            super::regional_arn("Items", "ProductPageArn", Some(("NextToken", "NextToken")))?, ["ProductPageId"],
            expand: from_binding("PortalProductId", "ListPortalProducts", "PortalProductId")?)),
}}

plans! { part_1 {
    ("GetApi", project!(
            read("$", keys(&["ApiId"])?, Scope::Region, Paginator::None)?, ["ApiId"],
            expand: from_binding("ApiId", "GetApis", "ApiId")?, tags: Some(path("Tags")?))),
    ("GetApis", project!(
            read("Items", keys(&["ApiId"])?, Scope::Region, token("NextToken", "NextToken")?)?, ["ApiId"], tags: Some(path("Tags")?))),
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
                token("NextToken", "NextToken")?,
            )?
        }),
    ("GetDomainName", project!(
            super::regional_arn("$", "DomainNameArn", None)?, ["DomainNameArn"],
            expand: from_binding("DomainName", "GetDomainNames", "DomainName")?, tags: Some(path("Tags")?))),
    ("GetDomainNames", project!(
            super::regional_arn("Items", "DomainNameArn", Some(("NextToken", "NextToken")))?, ["DomainName", "DomainNameArn"], tags: Some(path("Tags")?))),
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
                token("NextToken", "NextToken")?,
            )?
        }),
    ("GetVpcLink", project!(
            read("$", keys(&["VpcLinkId"])?, Scope::Region, Paginator::None)?, ["VpcLinkId"],
            expand: from_binding("VpcLinkId", "GetVpcLinks", "VpcLinkId")?, tags: Some(path("Tags")?))),
    ("GetVpcLinks", project!(
            read("Items", keys(&["VpcLinkId"])?, Scope::Region, token("NextToken", "NextToken")?)?, ["VpcLinkId"], tags: Some(path("Tags")?))),
    ("ListPortalProducts", project!(
            super::regional_arn("Items", "PortalProductArn", Some(("NextToken", "NextToken")))?, ["PortalProductArn", "PortalProductId"], tags: Some(path("Tags")?))),
    ("ListPortals", project!(
            super::regional_arn("Items", "PortalArn", Some(("NextToken", "NextToken")))?, ["PortalArn", "PortalId"], tags: Some(path("Tags")?))),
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
                Some(("NextToken", "NextToken")),
            )?
        }),
}}

plans! { part_4 {
    ("ListRoutingRules", project!(
            super::regional_arn("RoutingRules", "RoutingRuleArn", Some(("NextToken", "NextToken")))?, ["RoutingRuleArn", "RoutingRuleId"],
            expand: from_binding("DomainName", "GetDomainNames", "DomainName")?)),
}}
// Explicit review decisions; Smithy supplies diagnostic text only.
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
