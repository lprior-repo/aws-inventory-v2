use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cognito_identity_provider/op_create_group.rs"]
mod op_create_group;
#[path = "cognito_identity_provider/op_create_identity_provider.rs"]
mod op_create_identity_provider;
#[path = "cognito_identity_provider/op_create_resource_server.rs"]
mod op_create_resource_server;
#[path = "cognito_identity_provider/op_create_terms.rs"]
mod op_create_terms;
#[path = "cognito_identity_provider/op_create_user_pool.rs"]
mod op_create_user_pool;
#[path = "cognito_identity_provider/op_create_user_pool_client.rs"]
mod op_create_user_pool_client;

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
    matches!(operation, "CreateGroup" | "create_group" | "CreateIdentityProvider" | "create_identity_provider" | "CreateResourceServer" | "create_resource_server" | "CreateTerms" | "create_terms" | "CreateUserPool" | "create_user_pool" | "CreateUserPoolClient" | "create_user_pool_client")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateGroup" | "create_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_group::invoke(context, input)); future.await }
        "CreateIdentityProvider" | "create_identity_provider" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_identity_provider::invoke(context, input)); future.await }
        "CreateResourceServer" | "create_resource_server" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_resource_server::invoke(context, input)); future.await }
        "CreateTerms" | "create_terms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_terms::invoke(context, input)); future.await }
        "CreateUserPool" | "create_user_pool" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_user_pool::invoke(context, input)); future.await }
        "CreateUserPoolClient" | "create_user_pool_client" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_user_pool_client::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cognito-identity-provider"))),
    }
}
