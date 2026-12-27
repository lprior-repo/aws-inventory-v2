use super::support::*;
use crate::overlay::IdentityField;

plans! { part_1 {
    ("GetAccount", project!(
            read("$", Identity::Template("apigateway-account:{partition}:{account}:{region}".to_owned()), Scope::Region, Paginator::None)?, [])),
    ("GetApiKeys", OperationOverlay {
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
        }),
    ("GetAuthorizers", OperationOverlay {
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
        }),
    ("GetClientCertificates", key_query_cursor("items", &["clientCertificateId"], token("position", "position")?, &["clientCertificateId"], Some("tags"), None)?),
    ("GetBasePathMappings", deferred("GetDomainNames includes PRIVATE endpoint domains, but GetBasePathMappings is supported only for public custom domains and this binding cannot filter by endpoint type.")),
    ("GetDomainName", arn_expanded_tagged("$", "domainNameArn", None, &["domainNameArn"], ("domainName", "GetDomainNames", "domainName"), "tags")?),
}}

plans! { part_2 {
    ("GetDomainNameAccessAssociations", project!(
            super::regional_arn("items", "domainNameAccessAssociationArn", Some(("position", "position")))?, ["domainNameAccessAssociationArn"], tags: Some(path("tags")?))),
    ("GetDomainNames", project!(
            super::regional_arn("items", "domainNameArn", Some(("position", "position")))?, ["domainNameArn"], tags: Some(path("tags")?))),
    ("GetRequestValidators", OperationOverlay {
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
        }),
    ("GetResources", OperationOverlay {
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
        }),
    ("GetRestApi", key_query_cursor("$", &["id"], Paginator::None, &["id"], Some("tags"), Some(("restApiId", "GetRestApis", "id")))?),
    ("GetRestApis", key_query_cursor("items", &["id"], token("position", "position")?, &["id"], Some("tags"), None)?),
    ("GetModels", OperationOverlay {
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
        }),
    ("GetUsagePlanKeys", denied(DenyReason::Secret)),
}}

plans! { part_3 {
    ("GetUsagePlan", key_query_cursor("$", &["id"], Paginator::None, &["id"], Some("tags"), Some(("usagePlanId", "GetUsagePlans", "id")))?),
    ("GetUsagePlans", key_query_cursor("items", &["id"], token("position", "position")?, &["id"], Some("tags"), None)?),
    ("GetVpcLink", key_query_cursor("$", &["id"], Paginator::None, &["id"], Some("tags"), Some(("vpcLinkId", "GetVpcLinks", "id")))?),
    ("GetVpcLinks", key_query_cursor("items", &["id"], token("position", "position")?, &["id"], Some("tags"), None)?),
}}

plans! { part_4 {
    ("UpdateAccount", deferred("No safe resource collection plan is approved for this modeled operation. Its output is cloudwatchRoleArn, throttleSettings, features, apiKeyVersion; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Changes information about the current Account resource.")),
}}

model_deferrals! { pub(in crate::overlay),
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
}

reviewed_deferrals! {
    "CreateApiKey" => Output("id, value, name, customerId, description, enabled, createdDate, lastUpdatedDate, stageKeys, tags", "Create an ApiKey resource."),
    "GenerateClientCertificate" => Output("clientCertificateId, description, pemEncodedCertificate, createdDate, expirationDate, tags", "Generates a ClientCertificate resource."),
    "GetSdkTypes" => Output("items", "Gets SDK types"),
}
