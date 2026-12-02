use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListCIMDPolicies" | "list_cimd_policies" | "ListClientMetadataURLs" | "list_client_metadata_urls" | "ListGroups" | "list_groups" | "ListIdentityProviders" | "list_identity_providers" | "ListPointInTimeRecoveries" | "list_point_in_time_recoveries" | "ListResourceServers" | "list_resource_servers" | "ListTerms" | "list_terms" | "ListUserPoolClients" | "list_user_pool_clients" | "ListUserPools" | "list_user_pools")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCIMDPolicies" | "list_cimd_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cimd_policies::invoke(context, input)); future.await }
        "ListClientMetadataURLs" | "list_client_metadata_urls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_client_metadata_urls::invoke(context, input)); future.await }
        "ListGroups" | "list_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_groups::invoke(context, input)); future.await }
        "ListIdentityProviders" | "list_identity_providers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_identity_providers::invoke(context, input)); future.await }
        "ListPointInTimeRecoveries" | "list_point_in_time_recoveries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_point_in_time_recoveries::invoke(context, input)); future.await }
        "ListResourceServers" | "list_resource_servers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_servers::invoke(context, input)); future.await }
        "ListTerms" | "list_terms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_terms::invoke(context, input)); future.await }
        "ListUserPoolClients" | "list_user_pool_clients" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_user_pool_clients::invoke(context, input)); future.await }
        "ListUserPools" | "list_user_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_user_pools::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cognito-identity-provider"))),
    }
}
