use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "cognito_identity_provider/op_list_cimd_policies.rs"]
mod op_list_cimd_policies;
#[path = "cognito_identity_provider/op_list_client_metadata_urls.rs"]
mod op_list_client_metadata_urls;
#[path = "cognito_identity_provider/op_list_groups.rs"]
mod op_list_groups;
#[path = "cognito_identity_provider/op_list_identity_providers.rs"]
mod op_list_identity_providers;
#[path = "cognito_identity_provider/op_list_point_in_time_recoveries.rs"]
mod op_list_point_in_time_recoveries;
#[path = "cognito_identity_provider/op_list_resource_servers.rs"]
mod op_list_resource_servers;
#[path = "cognito_identity_provider/op_list_terms.rs"]
mod op_list_terms;
#[path = "cognito_identity_provider/op_list_user_pool_clients.rs"]
mod op_list_user_pool_clients;
#[path = "cognito_identity_provider/op_list_user_pools.rs"]
mod op_list_user_pools;

fn client(context: &Context) -> Result<aws_sdk_cognitoidentityprovider::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cognitoidentityprovider::Client>("aws_sdk_cognitoidentityprovider", context.max_body_bytes(), || {
        let config = aws_sdk_cognitoidentityprovider::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cognitoidentityprovider::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListCIMDPolicies" | "list_cimd_policies" => true,
        "ListClientMetadataURLs" | "list_client_metadata_urls" => true,
        "ListGroups" | "list_groups" => true,
        "ListIdentityProviders" | "list_identity_providers" => true,
        "ListPointInTimeRecoveries" | "list_point_in_time_recoveries" => true,
        "ListResourceServers" | "list_resource_servers" => true,
        "ListTerms" | "list_terms" => true,
        "ListUserPoolClients" | "list_user_pool_clients" => true,
        "ListUserPools" | "list_user_pools" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCIMDPolicies" | "list_cimd_policies" => op_list_cimd_policies::invoke(context, input).await,
        "ListClientMetadataURLs" | "list_client_metadata_urls" => op_list_client_metadata_urls::invoke(context, input).await,
        "ListGroups" | "list_groups" => op_list_groups::invoke(context, input).await,
        "ListIdentityProviders" | "list_identity_providers" => op_list_identity_providers::invoke(context, input).await,
        "ListPointInTimeRecoveries" | "list_point_in_time_recoveries" => op_list_point_in_time_recoveries::invoke(context, input).await,
        "ListResourceServers" | "list_resource_servers" => op_list_resource_servers::invoke(context, input).await,
        "ListTerms" | "list_terms" => op_list_terms::invoke(context, input).await,
        "ListUserPoolClients" | "list_user_pool_clients" => op_list_user_pool_clients::invoke(context, input).await,
        "ListUserPools" | "list_user_pools" => op_list_user_pools::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cognito-identity-provider"))),
    }
}
