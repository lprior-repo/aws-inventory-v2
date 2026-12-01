use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetAccount" | "get_account" => true,
        "GetApiKeys" | "get_api_keys" => true,
        "GetAuthorizers" | "get_authorizers" => true,
        "GetClientCertificates" | "get_client_certificates" => true,
        "GetDomainName" | "get_domain_name" => true,
        "GetDomainNameAccessAssociations" | "get_domain_name_access_associations" => true,
        "GetDomainNames" | "get_domain_names" => true,
        "GetModels" | "get_models" => true,
        "GetRequestValidators" | "get_request_validators" => true,
        "GetResources" | "get_resources" => true,
        "GetRestApi" | "get_rest_api" => true,
        "GetRestApis" | "get_rest_apis" => true,
        "GetUsagePlan" | "get_usage_plan" => true,
        "GetUsagePlans" | "get_usage_plans" => true,
        "GetVpcLink" | "get_vpc_link" => true,
        "GetVpcLinks" | "get_vpc_links" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAccount" | "get_account" => op_get_account::invoke(context, input).await,
        "GetApiKeys" | "get_api_keys" => op_get_api_keys::invoke(context, input).await,
        "GetAuthorizers" | "get_authorizers" => op_get_authorizers::invoke(context, input).await,
        "GetClientCertificates" | "get_client_certificates" => op_get_client_certificates::invoke(context, input).await,
        "GetDomainName" | "get_domain_name" => op_get_domain_name::invoke(context, input).await,
        "GetDomainNameAccessAssociations" | "get_domain_name_access_associations" => op_get_domain_name_access_associations::invoke(context, input).await,
        "GetDomainNames" | "get_domain_names" => op_get_domain_names::invoke(context, input).await,
        "GetModels" | "get_models" => op_get_models::invoke(context, input).await,
        "GetRequestValidators" | "get_request_validators" => op_get_request_validators::invoke(context, input).await,
        "GetResources" | "get_resources" => op_get_resources::invoke(context, input).await,
        "GetRestApi" | "get_rest_api" => op_get_rest_api::invoke(context, input).await,
        "GetRestApis" | "get_rest_apis" => op_get_rest_apis::invoke(context, input).await,
        "GetUsagePlan" | "get_usage_plan" => op_get_usage_plan::invoke(context, input).await,
        "GetUsagePlans" | "get_usage_plans" => op_get_usage_plans::invoke(context, input).await,
        "GetVpcLink" | "get_vpc_link" => op_get_vpc_link::invoke(context, input).await,
        "GetVpcLinks" | "get_vpc_links" => op_get_vpc_links::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "api-gateway"))),
    }
}
