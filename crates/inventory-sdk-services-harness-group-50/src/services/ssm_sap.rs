use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "ssm_sap/op_register_application.rs"]
mod op_register_application;

fn client(context: &Context) -> Result<aws_sdk_ssmsap::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ssmsap::Client>("aws_sdk_ssmsap", context.max_body_bytes(), || {
        let config = aws_sdk_ssmsap::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ssmsap::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "RegisterApplication" | "register_application")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "RegisterApplication" | "register_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_register_application::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ssm-sap"))),
    }
}
