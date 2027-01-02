service_policy! { "api-gateway";
    calls plans [
        ("GetAccount", project!(
                read("$", Identity::Template(String::from("apigateway-account:{partition}:{account}:{region}")), Scope::Region, Paginator::None)?, [])),
        ("GetApiKeys", project!(
                read("items", Identity::Key(vec![path("id")?]), Scope::Region, token("position", "position")?)?, ["id"],
                fixed: fixed_flag("includeValues", false)?,
                tags: Some(path("tags")?))),
        ("GetAuthorizers", expanded_correlated("items", ("restApiId", "GetRestApis", "id"), "id", &[], token("position", "position")?)?),
        ("GetClientCertificates", key_query_cursor("items", &["clientCertificateId"], token("position", "position")?, &["clientCertificateId"], &key_query_options(Some("tags"), &None))?),
        ("GetBasePathMappings", deferred("GetDomainNames includes PRIVATE endpoint domains, but GetBasePathMappings is supported only for public custom domains and this binding cannot filter by endpoint type.")),
        ("GetDomainName", arn_expanded_tagged("$", "domainNameArn", &None, &["domainNameArn"], &expanded_tagged(&("domainName", "GetDomainNames", "domainName"), "tags"))?),
        ("GetDomainNameAccessAssociations", project!(
                super::regional_arn("items", "domainNameAccessAssociationArn", &Some(("position", "position")))?, ["domainNameAccessAssociationArn"], tags: Some(path("tags")?))),
        ("GetDomainNames", project!(
                super::regional_arn("items", "domainNameArn", &Some(("position", "position")))?, ["domainNameArn"], tags: Some(path("tags")?))),
        ("GetRequestValidators", expanded_correlated("items", ("restApiId", "GetRestApis", "id"), "id", &[], token("position", "position")?)?),
        ("GetResources", expanded_correlated("items", ("restApiId", "GetRestApis", "id"), "id", &[], token("position", "position")?)?),
        ("GetRestApi", key_query_cursor("$", &["id"], Paginator::None, &["id"], &key_query_options(Some("tags"), &Some(("restApiId", "GetRestApis", "id"))))?),
        ("GetRestApis", key_query_cursor("items", &["id"], token("position", "position")?, &["id"], &key_query_options(Some("tags"), &None))?),
        ("GetModels", OperationOverlay {
                exclude_response_members: paths(&["items.schema"])?,
                ..expanded_correlated("items", ("restApiId", "GetRestApis", "id"), "name", &["name"], token("position", "position")?)?
            }),
        ("GetUsagePlanKeys", denied(DenyReason::Secret)),
        ("GetUsagePlan", key_query_cursor("$", &["id"], Paginator::None, &["id"], &key_query_options(Some("tags"), &Some(("usagePlanId", "GetUsagePlans", "id"))))?),
        ("GetUsagePlans", key_query_cursor("items", &["id"], token("position", "position")?, &["id"], &key_query_options(Some("tags"), &None))?),
        ("GetVpcLink", key_query_cursor("$", &["id"], Paginator::None, &["id"], &key_query_options(Some("tags"), &Some(("vpcLinkId", "GetVpcLinks", "id"))))?),
        ("GetVpcLinks", key_query_cursor("items", &["id"], token("position", "position")?, &["id"], &key_query_options(Some("tags"), &None))?),
        ("UpdateAccount", deferred("No safe resource collection plan is approved for this modeled operation. Its output is cloudwatchRoleArn, throttleSettings, features, apiKeyVersion; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Changes information about the current Account resource.")),
    ]
    review {
        "CreateApiKey" => Output("id, value, name, customerId, description, enabled, createdDate, lastUpdatedDate, stageKeys, tags", "Create an ApiKey resource."),
        "GenerateClientCertificate" => Output("clientCertificateId, description, pemEncodedCertificate, createdDate, expirationDate, tags", "Generates a ClientCertificate resource."),
        "GetSdkTypes" => Output("items", "Gets SDK types"),
    }
    model [
        CreateAuthorizer, CreateBasePathMapping, CreateDeployment, CreateDocumentationPart,
        CreateDocumentationVersion, CreateDomainName, CreateDomainNameAccessAssociation, CreateModel,
        CreateRequestValidator, CreateResource, CreateRestApi, CreateStage, CreateUsagePlan,
        CreateUsagePlanKey, CreateVpcLink, DeleteApiKey, DeleteAuthorizer, DeleteBasePathMapping,
        DeleteClientCertificate, DeleteDeployment, DeleteDocumentationPart, DeleteDocumentationVersion,
        DeleteDomainName, DeleteDomainNameAccessAssociation, DeleteGatewayResponse, DeleteIntegration,
        DeleteIntegrationResponse, DeleteMethod, DeleteMethodResponse, DeleteModel,
        DeleteRequestValidator, DeleteResource, DeleteRestApi, DeleteStage, DeleteUsagePlan,
        DeleteUsagePlanKey, DeleteVpcLink, FlushStageAuthorizersCache, FlushStageCache, GetApiKey,
        GetAuthorizer, GetBasePathMapping, GetClientCertificate, GetDeployment, GetDeployments,
        GetDocumentationPart, GetDocumentationParts, GetDocumentationVersion, GetDocumentationVersions,
        GetExport, GetGatewayResponse, GetGatewayResponses, GetIntegration, GetIntegrationResponse,
        GetMethod, GetMethodResponse, GetModel, GetModelTemplate, GetRequestValidator, GetResource,
        GetSdk, GetSdkType, GetStage, GetStages, GetTags, GetUsage, GetUsagePlanKey, ImportApiKeys,
        ImportDocumentationParts, ImportRestApi, PutGatewayResponse, PutIntegration,
        PutIntegrationResponse, PutMethod, PutMethodResponse, PutRestApi,
        RejectDomainNameAccessAssociation, TagResource, TestInvokeAuthorizer, TestInvokeMethod,
        UntagResource, UpdateApiKey, UpdateAuthorizer, UpdateBasePathMapping, UpdateClientCertificate,
        UpdateDeployment, UpdateDocumentationPart, UpdateDocumentationVersion, UpdateDomainName,
        UpdateGatewayResponse, UpdateIntegration, UpdateIntegrationResponse, UpdateMethod,
        UpdateMethodResponse, UpdateModel, UpdateRequestValidator, UpdateResource, UpdateRestApi,
        UpdateStage, UpdateUsage, UpdateUsagePlan, UpdateVpcLink,
    ]
}
