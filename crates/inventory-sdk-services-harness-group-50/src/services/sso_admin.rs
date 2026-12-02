use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "sso_admin/op_create_application.rs"]
mod op_create_application;
#[path = "sso_admin/op_create_trusted_token_issuer.rs"]
mod op_create_trusted_token_issuer;

fn client(context: &Context) -> Result<aws_sdk_ssoadmin::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ssoadmin::Client>("aws_sdk_ssoadmin", context.max_body_bytes(), || {
        let config = aws_sdk_ssoadmin::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ssoadmin::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateApplication" | "create_application" | "CreateTrustedTokenIssuer" | "create_trusted_token_issuer")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_application::invoke(context, input)); future.await }
        "CreateTrustedTokenIssuer" | "create_trusted_token_issuer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_trusted_token_issuer::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sso-admin"))),
    }
}
