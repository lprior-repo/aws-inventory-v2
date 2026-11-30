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
            "CreateAuthorizer",
            deferred_missing_binding(
                &["restApiId", "name", "type"],
                "Adds a new Authorizer resource to an existing RestApi resource.",
            ),
        ),
        (
            "CreateBasePathMapping",
            deferred_missing_binding(
                &["domainName", "restApiId"],
                "Creates a new BasePathMapping resource.",
            ),
        ),
        (
            "CreateDeployment",
            deferred_missing_binding(
                &["restApiId"],
                "Creates a Deployment resource, which makes a specified RestApi callable over the internet.",
            ),
        ),
        (
            "CreateDocumentationPart",
            deferred_missing_binding(
                &["restApiId", "location", "properties"],
                "Creates a documentation part.",
            ),
        ),
        (
            "CreateDocumentationVersion",
            deferred_missing_binding(
                &["restApiId", "documentationVersion"],
                "Creates a documentation version",
            ),
        ),
        (
            "CreateDomainName",
            deferred_missing_binding(&["domainName"], "Creates a new domain name."),
        ),
        (
            "CreateDomainNameAccessAssociation",
            deferred_missing_binding(
                &[
                    "domainNameArn",
                    "accessAssociationSourceType",
                    "accessAssociationSource",
                ],
                "Creates a domain name access association resource between an access association source and a private custom domain name.",
            ),
        ),
        (
            "CreateModel",
            deferred_missing_binding(
                &["restApiId", "name", "contentType"],
                "Adds a new Model resource to an existing RestApi resource.",
            ),
        ),
        (
            "CreateRequestValidator",
            deferred_missing_binding(
                &["restApiId"],
                "Creates a RequestValidator of a given RestApi.",
            ),
        ),
        (
            "CreateResource",
            deferred_missing_binding(
                &["restApiId", "parentId", "pathPart"],
                "Creates a Resource resource.",
            ),
        ),
        (
            "CreateRestApi",
            deferred_missing_binding(&["name"], "Creates a new RestApi resource."),
        ),
        (
            "CreateStage",
            deferred_missing_binding(
                &["restApiId", "stageName", "deploymentId"],
                "Creates a new Stage resource that references a pre-existing Deployment for the API.",
            ),
        ),
        (
            "CreateUsagePlan",
            deferred_missing_binding(
                &["name"],
                "Creates a usage plan with the throttle and quota limits, as well as the associated API stages, specified in the payload.",
            ),
        ),
        (
            "CreateUsagePlanKey",
            deferred_missing_binding(
                &["usagePlanId", "keyId", "keyType"],
                "Creates a usage plan key for adding an existing API key to a usage plan.",
            ),
        ),
        (
            "CreateVpcLink",
            deferred_missing_binding(
                &["name", "targetArns"],
                "Creates a VPC link, under the caller's account in a selected region, in an asynchronous operation that typically takes 2-4 minutes to complete and become operational. The caller must have permissions to create and update VPC…",
            ),
        ),
        (
            "DeleteApiKey",
            deferred_missing_binding(&["apiKey"], "Deletes the ApiKey resource."),
        ),
        (
            "DeleteAuthorizer",
            deferred_missing_binding(
                &["restApiId", "authorizerId"],
                "Deletes an existing Authorizer resource.",
            ),
        ),
        (
            "DeleteBasePathMapping",
            deferred_missing_binding(
                &["domainName", "basePath"],
                "Deletes the BasePathMapping resource.",
            ),
        ),
        (
            "DeleteClientCertificate",
            deferred_missing_binding(
                &["clientCertificateId"],
                "Deletes the ClientCertificate resource.",
            ),
        ),
        (
            "DeleteDeployment",
            deferred_missing_binding(
                &["restApiId", "deploymentId"],
                "Deletes a Deployment resource. Deleting a deployment will only succeed if there are no Stage resources associated with it.",
            ),
        ),
        (
            "DeleteDocumentationPart",
            deferred_missing_binding(
                &["restApiId", "documentationPartId"],
                "Deletes a documentation part",
            ),
        ),
        (
            "DeleteDocumentationVersion",
            deferred_missing_binding(
                &["restApiId", "documentationVersion"],
                "Deletes a documentation version.",
            ),
        ),
        (
            "DeleteDomainName",
            deferred_missing_binding(&["domainName"], "Deletes the DomainName resource."),
        ),
        (
            "DeleteDomainNameAccessAssociation",
            deferred_missing_binding(
                &["domainNameAccessAssociationArn"],
                "Deletes the DomainNameAccessAssociation resource. Only the AWS account that created the DomainNameAccessAssociation resource can delete it. To stop an access association source in another AWS account from accessing your private…",
            ),
        ),
        (
            "DeleteGatewayResponse",
            deferred_missing_binding(
                &["restApiId", "responseType"],
                "Clears any customization of a GatewayResponse of a specified response type on the given RestApi and resets it with the default settings.",
            ),
        ),
        (
            "DeleteIntegration",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod"],
                "Represents a delete integration.",
            ),
        ),
        (
            "DeleteIntegrationResponse",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod", "statusCode"],
                "Represents a delete integration response.",
            ),
        ),
        (
            "DeleteMethod",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod"],
                "Deletes an existing Method resource.",
            ),
        ),
        (
            "DeleteMethodResponse",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod", "statusCode"],
                "Deletes an existing MethodResponse resource.",
            ),
        ),
        (
            "DeleteModel",
            deferred_missing_binding(&["restApiId", "modelName"], "Deletes a model."),
        ),
        (
            "DeleteRequestValidator",
            deferred_missing_binding(
                &["restApiId", "requestValidatorId"],
                "Deletes a RequestValidator of a given RestApi.",
            ),
        ),
        (
            "DeleteResource",
            deferred_missing_binding(&["restApiId", "resourceId"], "Deletes a Resource resource."),
        ),
        (
            "DeleteRestApi",
            deferred_missing_binding(&["restApiId"], "Deletes the specified API."),
        ),
        (
            "DeleteStage",
            deferred_missing_binding(&["restApiId", "stageName"], "Deletes a Stage resource."),
        ),
        (
            "DeleteUsagePlan",
            deferred_missing_binding(&["usagePlanId"], "Deletes a usage plan of a given plan Id."),
        ),
        (
            "DeleteUsagePlanKey",
            deferred_missing_binding(
                &["usagePlanId", "keyId"],
                "Deletes a usage plan key and remove the underlying API key from the associated usage plan.",
            ),
        ),
        (
            "DeleteVpcLink",
            deferred_missing_binding(
                &["vpcLinkId"],
                "Deletes an existing VpcLink of a specified identifier.",
            ),
        ),
        (
            "FlushStageAuthorizersCache",
            deferred_missing_binding(
                &["restApiId", "stageName"],
                "Flushes all authorizer cache entries on a stage.",
            ),
        ),
        (
            "FlushStageCache",
            deferred_missing_binding(&["restApiId", "stageName"], "Flushes a stage's cache."),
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
            "GetApiKey",
            deferred_missing_binding(
                &["apiKey"],
                "Gets information about the current ApiKey resource.",
            ),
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
            "GetAuthorizer",
            deferred_missing_binding(
                &["restApiId", "authorizerId"],
                "Describe an existing Authorizer resource.",
            ),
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
            "GetBasePathMapping",
            deferred_missing_binding(
                &["domainName", "basePath"],
                "Describe a BasePathMapping resource.",
            ),
        ),
        (
            "GetBasePathMappings",
            deferred(
                "GetDomainNames includes PRIVATE endpoint domains, but GetBasePathMappings is supported only for public custom domains and this binding cannot filter by endpoint type.",
            ),
        ),
        (
            "GetClientCertificate",
            deferred_missing_binding(
                &["clientCertificateId"],
                "Gets information about the current ClientCertificate resource.",
            ),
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
            "GetDeployment",
            deferred_missing_binding(
                &["restApiId", "deploymentId"],
                "Gets information about a Deployment resource.",
            ),
        ),
        (
            "GetDeployments",
            deferred_missing_binding(
                &["restApiId"],
                "Gets information about a Deployments collection.",
            ),
        ),
        (
            "GetDocumentationPart",
            deferred_missing_binding(
                &["restApiId", "documentationPartId"],
                "Gets a documentation part.",
            ),
        ),
        (
            "GetDocumentationParts",
            deferred_missing_binding(&["restApiId"], "Gets documentation parts."),
        ),
        (
            "GetDocumentationVersion",
            deferred_missing_binding(
                &["restApiId", "documentationVersion"],
                "Gets a documentation version.",
            ),
        ),
        (
            "GetDocumentationVersions",
            deferred_missing_binding(&["restApiId"], "Gets documentation versions."),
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
            "GetExport",
            deferred_missing_binding(
                &["restApiId", "stageName", "exportType"],
                "Exports a deployed version of a RestApi in a specified format.",
            ),
        ),
        (
            "GetGatewayResponse",
            deferred_missing_binding(
                &["restApiId", "responseType"],
                "Gets a GatewayResponse of a specified response type on the given RestApi.",
            ),
        ),
        (
            "GetGatewayResponses",
            deferred_missing_binding(
                &["restApiId"],
                "Gets the GatewayResponses collection on the given RestApi. If an API developer has not added any definitions for gateway responses, the result will be the API Gateway-generated default GatewayResponses collection for the…",
            ),
        ),
        (
            "GetIntegration",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod"],
                "Get the integration settings.",
            ),
        ),
        (
            "GetIntegrationResponse",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod", "statusCode"],
                "Represents a get integration response.",
            ),
        ),
        (
            "GetMethod",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod"],
                "Describe an existing Method resource.",
            ),
        ),
        (
            "GetMethodResponse",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod", "statusCode"],
                "Describes a MethodResponse resource.",
            ),
        ),
        (
            "GetModel",
            deferred_missing_binding(
                &["restApiId", "modelName"],
                "Describes an existing model defined for a RestApi resource.",
            ),
        ),
        (
            "GetModelTemplate",
            deferred_missing_binding(
                &["restApiId", "modelName"],
                "Generates a sample mapping template that can be used to transform a payload into the structure of a model.",
            ),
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
        (
            "GetRequestValidator",
            deferred_missing_binding(
                &["restApiId", "requestValidatorId"],
                "Gets a RequestValidator of a given RestApi.",
            ),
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
            "GetResource",
            deferred_missing_binding(
                &["restApiId", "resourceId"],
                "Lists information about a resource.",
            ),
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
            "GetSdk",
            deferred_missing_binding(
                &["restApiId", "stageName", "sdkType"],
                "Generates a client SDK for a RestApi and Stage.",
            ),
        ),
        (
            "GetSdkType",
            deferred_missing_binding(&["id"], "Gets an SDK type."),
        ),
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
            "GetStage",
            deferred_missing_binding(
                &["restApiId", "stageName"],
                "Gets information about a Stage resource.",
            ),
        ),
        (
            "GetStages",
            deferred_missing_binding(
                &["restApiId"],
                "Gets information about one or more Stage resources.",
            ),
        ),
        (
            "GetTags",
            deferred_missing_binding(
                &["resourceArn"],
                "Gets the Tags collection for a given resource.",
            ),
        ),
        (
            "GetUsage",
            deferred_missing_binding(
                &["usagePlanId", "startDate", "endDate"],
                "Gets the usage data of a usage plan in a specified time interval.",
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
            "GetUsagePlanKey",
            deferred_missing_binding(
                &["usagePlanId", "keyId"],
                "Gets a usage plan key of a given key identifier.",
            ),
        ),
        ("GetUsagePlanKeys", denied(DenyReason::Secret)),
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
        (
            "ImportApiKeys",
            deferred_missing_binding(
                &["body", "format"],
                "Import API keys from an external source, such as a CSV-formatted file.",
            ),
        ),
        (
            "ImportDocumentationParts",
            deferred_missing_binding(&["restApiId", "body"], "Imports documentation parts"),
        ),
        (
            "ImportRestApi",
            deferred_missing_binding(
                &["body"],
                "A feature of the API Gateway control service for creating a new API from an external API definition file.",
            ),
        ),
        (
            "PutGatewayResponse",
            deferred_missing_binding(
                &["restApiId", "responseType"],
                "Creates a customization of a GatewayResponse of a specified response type and status code on the given RestApi.",
            ),
        ),
        (
            "PutIntegration",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod", "type"],
                "Sets up a method's integration.",
            ),
        ),
        (
            "PutIntegrationResponse",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod", "statusCode"],
                "Represents a put integration.",
            ),
        ),
        (
            "PutMethod",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod", "authorizationType"],
                "Add a method to an existing Resource resource.",
            ),
        ),
    ])
}

pub(super) fn part_4() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "PutMethodResponse",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod", "statusCode"],
                "Adds a MethodResponse to an existing Method resource.",
            ),
        ),
        (
            "PutRestApi",
            deferred_missing_binding(
                &["restApiId", "body"],
                "A feature of the API Gateway control service for updating an existing API with an input of external API definitions. The update can take the form of merging the supplied definition into the existing API or overwriting the…",
            ),
        ),
        (
            "RejectDomainNameAccessAssociation",
            deferred_missing_binding(
                &["domainNameAccessAssociationArn", "domainNameArn"],
                "Rejects a domain name access association with a private custom domain name. To reject a domain name access association with an access association source in another AWS account, use this operation. To remove a domain name access…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "tags"],
                "Adds or updates a tag on a given resource.",
            ),
        ),
        (
            "TestInvokeAuthorizer",
            deferred_missing_binding(
                &["restApiId", "authorizerId"],
                "Simulate the execution of an Authorizer in your RestApi with headers, parameters, and an incoming request body.",
            ),
        ),
        (
            "TestInvokeMethod",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod"],
                "Simulate the invocation of a Method in your RestApi with headers, parameters, and an incoming request body.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "tagKeys"],
                "Removes a tag from a given resource.",
            ),
        ),
        (
            "UpdateAccount",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is cloudwatchRoleArn, throttleSettings, features, apiKeyVersion; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Changes information about the current Account resource.",
            ),
        ),
        (
            "UpdateApiKey",
            deferred_missing_binding(&["apiKey"], "Changes information about an ApiKey resource."),
        ),
        (
            "UpdateAuthorizer",
            deferred_missing_binding(
                &["restApiId", "authorizerId"],
                "Updates an existing Authorizer resource.",
            ),
        ),
        (
            "UpdateBasePathMapping",
            deferred_missing_binding(
                &["domainName", "basePath"],
                "Changes information about the BasePathMapping resource.",
            ),
        ),
        (
            "UpdateClientCertificate",
            deferred_missing_binding(
                &["clientCertificateId"],
                "Changes information about an ClientCertificate resource.",
            ),
        ),
        (
            "UpdateDeployment",
            deferred_missing_binding(
                &["restApiId", "deploymentId"],
                "Changes information about a Deployment resource.",
            ),
        ),
        (
            "UpdateDocumentationPart",
            deferred_missing_binding(
                &["restApiId", "documentationPartId"],
                "Updates a documentation part.",
            ),
        ),
        (
            "UpdateDocumentationVersion",
            deferred_missing_binding(
                &["restApiId", "documentationVersion"],
                "Updates a documentation version.",
            ),
        ),
        (
            "UpdateDomainName",
            deferred_missing_binding(
                &["domainName"],
                "Changes information about the DomainName resource.",
            ),
        ),
        (
            "UpdateGatewayResponse",
            deferred_missing_binding(
                &["restApiId", "responseType"],
                "Updates a GatewayResponse of a specified response type on the given RestApi.",
            ),
        ),
        (
            "UpdateIntegration",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod"],
                "Represents an update integration.",
            ),
        ),
        (
            "UpdateIntegrationResponse",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod", "statusCode"],
                "Represents an update integration response.",
            ),
        ),
        (
            "UpdateMethod",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod"],
                "Updates an existing Method resource.",
            ),
        ),
        (
            "UpdateMethodResponse",
            deferred_missing_binding(
                &["restApiId", "resourceId", "httpMethod", "statusCode"],
                "Updates an existing MethodResponse resource.",
            ),
        ),
        (
            "UpdateModel",
            deferred_missing_binding(
                &["restApiId", "modelName"],
                "Changes information about a model. The maximum size of the model is 400 KB.",
            ),
        ),
        (
            "UpdateRequestValidator",
            deferred_missing_binding(
                &["restApiId", "requestValidatorId"],
                "Updates a RequestValidator of a given RestApi.",
            ),
        ),
        (
            "UpdateResource",
            deferred_missing_binding(
                &["restApiId", "resourceId"],
                "Changes information about a Resource resource.",
            ),
        ),
        (
            "UpdateRestApi",
            deferred_missing_binding(
                &["restApiId"],
                "Changes information about the specified API.",
            ),
        ),
        (
            "UpdateStage",
            deferred_missing_binding(
                &["restApiId", "stageName"],
                "Changes information about a Stage resource.",
            ),
        ),
        (
            "UpdateUsage",
            deferred_missing_binding(
                &["usagePlanId", "keyId"],
                "Grants a temporary extension to the remaining quota of a usage plan associated with a specified API key.",
            ),
        ),
        (
            "UpdateUsagePlan",
            deferred_missing_binding(&["usagePlanId"], "Updates a usage plan of a given plan Id."),
        ),
        (
            "UpdateVpcLink",
            deferred_missing_binding(
                &["vpcLinkId"],
                "Updates an existing VpcLink of a specified identifier.",
            ),
        ),
    ])
}
