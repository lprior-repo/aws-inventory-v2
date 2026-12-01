use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "api_gateway/op_create_api_key.rs"]
mod op_create_api_key;
#[path = "api_gateway/op_create_authorizer.rs"]
mod op_create_authorizer;
#[path = "api_gateway/op_create_domain_name.rs"]
mod op_create_domain_name;
#[path = "api_gateway/op_create_domain_name_access_association.rs"]
mod op_create_domain_name_access_association;
#[path = "api_gateway/op_create_request_validator.rs"]
mod op_create_request_validator;
#[path = "api_gateway/op_create_resource.rs"]
mod op_create_resource;
#[path = "api_gateway/op_create_rest_api.rs"]
mod op_create_rest_api;
#[path = "api_gateway/op_create_usage_plan.rs"]
mod op_create_usage_plan;
#[path = "api_gateway/op_create_vpc_link.rs"]
mod op_create_vpc_link;
#[path = "api_gateway/op_generate_client_certificate.rs"]
mod op_generate_client_certificate;

fn client(context: &Context) -> Result<aws_sdk_apigateway::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_apigateway::Client>("aws_sdk_apigateway", context.max_body_bytes(), || {
        let config = aws_sdk_apigateway::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_apigateway::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateApiKey" | "create_api_key" => true,
        "CreateAuthorizer" | "create_authorizer" => true,
        "CreateDomainName" | "create_domain_name" => true,
        "CreateDomainNameAccessAssociation" | "create_domain_name_access_association" => true,
        "CreateRequestValidator" | "create_request_validator" => true,
        "CreateResource" | "create_resource" => true,
        "CreateRestApi" | "create_rest_api" => true,
        "CreateUsagePlan" | "create_usage_plan" => true,
        "CreateVpcLink" | "create_vpc_link" => true,
        "GenerateClientCertificate" | "generate_client_certificate" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApiKey" | "create_api_key" => op_create_api_key::invoke(context, input).await,
        "CreateAuthorizer" | "create_authorizer" => op_create_authorizer::invoke(context, input).await,
        "CreateDomainName" | "create_domain_name" => op_create_domain_name::invoke(context, input).await,
        "CreateDomainNameAccessAssociation" | "create_domain_name_access_association" => op_create_domain_name_access_association::invoke(context, input).await,
        "CreateRequestValidator" | "create_request_validator" => op_create_request_validator::invoke(context, input).await,
        "CreateResource" | "create_resource" => op_create_resource::invoke(context, input).await,
        "CreateRestApi" | "create_rest_api" => op_create_rest_api::invoke(context, input).await,
        "CreateUsagePlan" | "create_usage_plan" => op_create_usage_plan::invoke(context, input).await,
        "CreateVpcLink" | "create_vpc_link" => op_create_vpc_link::invoke(context, input).await,
        "GenerateClientCertificate" | "generate_client_certificate" => op_generate_client_certificate::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "api-gateway"))),
    }
}
