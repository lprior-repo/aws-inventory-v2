use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateApiKey" | "create_api_key" | "CreateAuthorizer" | "create_authorizer" | "CreateDomainName" | "create_domain_name" | "CreateDomainNameAccessAssociation" | "create_domain_name_access_association" | "CreateRequestValidator" | "create_request_validator" | "CreateResource" | "create_resource" | "CreateRestApi" | "create_rest_api" | "CreateUsagePlan" | "create_usage_plan" | "CreateVpcLink" | "create_vpc_link" | "GenerateClientCertificate" | "generate_client_certificate")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApiKey" | "create_api_key" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_api_key::invoke(context, input)); future.await }
        "CreateAuthorizer" | "create_authorizer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_authorizer::invoke(context, input)); future.await }
        "CreateDomainName" | "create_domain_name" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_domain_name::invoke(context, input)); future.await }
        "CreateDomainNameAccessAssociation" | "create_domain_name_access_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_domain_name_access_association::invoke(context, input)); future.await }
        "CreateRequestValidator" | "create_request_validator" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_request_validator::invoke(context, input)); future.await }
        "CreateResource" | "create_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_resource::invoke(context, input)); future.await }
        "CreateRestApi" | "create_rest_api" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_rest_api::invoke(context, input)); future.await }
        "CreateUsagePlan" | "create_usage_plan" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_usage_plan::invoke(context, input)); future.await }
        "CreateVpcLink" | "create_vpc_link" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_vpc_link::invoke(context, input)); future.await }
        "GenerateClientCertificate" | "generate_client_certificate" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_generate_client_certificate::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "api-gateway"))),
    }
}
