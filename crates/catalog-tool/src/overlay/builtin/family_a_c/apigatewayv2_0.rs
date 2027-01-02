service_policy! { "apigatewayv2";
    calls plans [
        ("ListProductPages", arn_expanded("Items", "ProductPageArn", &NEXT_TOKEN_UPPER, &["ProductPageId"], ("PortalProductId", "ListPortalProducts", "PortalProductId"))?),
        ("GetApi", key_query_cursor("$", &["ApiId"], Paginator::None, &["ApiId"], &key_query_options(Some("Tags"), &Some(("ApiId", "GetApis", "ApiId"))))?),
        ("GetApis", key_query_cursor("Items", &["ApiId"], same_token("NextToken")?, &["ApiId"], &key_query_options(Some("Tags"), &None))?),
        ("GetAuthorizers", expanded_correlated("Items", ("ApiId", "GetApis", "ApiId"), "AuthorizerId", &[], same_token("NextToken")?)?),
        ("GetDomainName", arn_expanded_tagged("$", "DomainNameArn", &None, &["DomainNameArn"], &expanded_tagged(&("DomainName", "GetDomainNames", "DomainName"), "Tags"))?),
        ("GetDomainNames", arn_tagged("Items", "DomainNameArn", &NEXT_TOKEN_UPPER, &["DomainName", "DomainNameArn"], "Tags")?),
        ("GetRoutes", expanded_correlated("Items", ("ApiId", "GetApis", "ApiId"), "RouteId", &[], same_token("NextToken")?)?),
        ("GetVpcLink", key_query_cursor("$", &["VpcLinkId"], Paginator::None, &["VpcLinkId"], &key_query_options(Some("Tags"), &Some(("VpcLinkId", "GetVpcLinks", "VpcLinkId"))))?),
        ("GetVpcLinks", key_query_cursor("Items", &["VpcLinkId"], same_token("NextToken")?, &["VpcLinkId"], &key_query_options(Some("Tags"), &None))?),
        ("ListPortalProducts", arn_tagged("Items", "PortalProductArn", &NEXT_TOKEN_UPPER, &["PortalProductArn", "PortalProductId"], "Tags")?),
        ("ListPortals", arn_tagged("Items", "PortalArn", &NEXT_TOKEN_UPPER, &["PortalArn", "PortalId"], "Tags")?),
        ("ListProductRestEndpointPages", project!(
                super::regional_arn("Items", "ProductRestEndpointPageArn", &NEXT_TOKEN_UPPER)?, ["ProductRestEndpointPageId"],
                exclude: paths(&["Items.Endpoint", "Items.StatusException"])?,
                expand: from_binding("PortalProductId", "ListPortalProducts", "PortalProductId")?)),
        ("ListRoutingRules", arn_expanded("RoutingRules", "RoutingRuleArn", &NEXT_TOKEN_UPPER, &["RoutingRuleArn", "RoutingRuleId"], ("DomainName", "GetDomainNames", "DomainName"))?),
    ]
    review {
        "ExportApi" => Requires(&["ApiId", "OutputType", "Specification"], ""),
    }
    model [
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
    ]
}
