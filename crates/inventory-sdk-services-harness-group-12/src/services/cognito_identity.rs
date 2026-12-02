use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cognito_identity/op_create_identity_pool.rs"]
mod op_create_identity_pool;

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
    matches!(operation, "CreateIdentityPool" | "create_identity_pool")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateIdentityPool" | "create_identity_pool" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_identity_pool::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cognito-identity"))),
    }
}
