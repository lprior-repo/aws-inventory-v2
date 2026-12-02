use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "api_gateway/op_get_account.rs"]
mod op_get_account;
#[path = "api_gateway/op_get_api_keys.rs"]
mod op_get_api_keys;
#[path = "api_gateway/op_get_authorizers.rs"]
mod op_get_authorizers;
#[path = "api_gateway/op_get_client_certificates.rs"]
mod op_get_client_certificates;
#[path = "api_gateway/op_get_domain_name.rs"]
mod op_get_domain_name;
#[path = "api_gateway/op_get_domain_name_access_associations.rs"]
mod op_get_domain_name_access_associations;
#[path = "api_gateway/op_get_domain_names.rs"]
mod op_get_domain_names;
#[path = "api_gateway/op_get_models.rs"]
mod op_get_models;
#[path = "api_gateway/op_get_request_validators.rs"]
mod op_get_request_validators;
#[path = "api_gateway/op_get_resources.rs"]
mod op_get_resources;
#[path = "api_gateway/op_get_rest_api.rs"]
mod op_get_rest_api;
#[path = "api_gateway/op_get_rest_apis.rs"]
mod op_get_rest_apis;
#[path = "api_gateway/op_get_usage_plan.rs"]
mod op_get_usage_plan;
#[path = "api_gateway/op_get_usage_plans.rs"]
mod op_get_usage_plans;
#[path = "api_gateway/op_get_vpc_link.rs"]
mod op_get_vpc_link;
#[path = "api_gateway/op_get_vpc_links.rs"]
mod op_get_vpc_links;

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
    matches!(operation, "GetAccount" | "get_account" | "GetApiKeys" | "get_api_keys" | "GetAuthorizers" | "get_authorizers" | "GetClientCertificates" | "get_client_certificates" | "GetDomainName" | "get_domain_name" | "GetDomainNameAccessAssociations" | "get_domain_name_access_associations" | "GetDomainNames" | "get_domain_names" | "GetModels" | "get_models" | "GetRequestValidators" | "get_request_validators" | "GetResources" | "get_resources" | "GetRestApi" | "get_rest_api" | "GetRestApis" | "get_rest_apis" | "GetUsagePlan" | "get_usage_plan" | "GetUsagePlans" | "get_usage_plans" | "GetVpcLink" | "get_vpc_link" | "GetVpcLinks" | "get_vpc_links")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAccount" | "get_account" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_account::invoke(context, input)); future.await }
        "GetApiKeys" | "get_api_keys" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_api_keys::invoke(context, input)); future.await }
        "GetAuthorizers" | "get_authorizers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_authorizers::invoke(context, input)); future.await }
        "GetClientCertificates" | "get_client_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_client_certificates::invoke(context, input)); future.await }
        "GetDomainName" | "get_domain_name" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_domain_name::invoke(context, input)); future.await }
        "GetDomainNameAccessAssociations" | "get_domain_name_access_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_domain_name_access_associations::invoke(context, input)); future.await }
        "GetDomainNames" | "get_domain_names" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_domain_names::invoke(context, input)); future.await }
        "GetModels" | "get_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_models::invoke(context, input)); future.await }
        "GetRequestValidators" | "get_request_validators" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_request_validators::invoke(context, input)); future.await }
        "GetResources" | "get_resources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_resources::invoke(context, input)); future.await }
        "GetRestApi" | "get_rest_api" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_rest_api::invoke(context, input)); future.await }
        "GetRestApis" | "get_rest_apis" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_rest_apis::invoke(context, input)); future.await }
        "GetUsagePlan" | "get_usage_plan" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_usage_plan::invoke(context, input)); future.await }
        "GetUsagePlans" | "get_usage_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_usage_plans::invoke(context, input)); future.await }
        "GetVpcLink" | "get_vpc_link" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_vpc_link::invoke(context, input)); future.await }
        "GetVpcLinks" | "get_vpc_links" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_vpc_links::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "api-gateway"))),
    }
}
