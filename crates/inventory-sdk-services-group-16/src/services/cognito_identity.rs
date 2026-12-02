use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cognito_identity/op_describe_identity_pool.rs"]
mod op_describe_identity_pool;
#[path = "cognito_identity/op_list_identity_pools.rs"]
mod op_list_identity_pools;

fn client(context: &Context) -> Result<aws_sdk_cognitoidentity::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cognitoidentity::Client>("aws_sdk_cognitoidentity", context.max_body_bytes(), || {
        let config = aws_sdk_cognitoidentity::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cognitoidentity::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeIdentityPool" | "describe_identity_pool" | "ListIdentityPools" | "list_identity_pools")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeIdentityPool" | "describe_identity_pool" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_identity_pool::invoke(context, input)); future.await }
        "ListIdentityPools" | "list_identity_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_identity_pools::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cognito-identity"))),
    }
}
