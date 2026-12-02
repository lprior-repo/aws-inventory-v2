use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "pinpoint_email/op_create_configuration_set.rs"]
mod op_create_configuration_set;
#[path = "pinpoint_email/op_create_email_identity.rs"]
mod op_create_email_identity;

fn client(context: &Context) -> Result<aws_sdk_pinpointemail::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_pinpointemail::Client>("aws_sdk_pinpointemail", context.max_body_bytes(), || {
        let config = aws_sdk_pinpointemail::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_pinpointemail::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateConfigurationSet" | "create_configuration_set" | "CreateEmailIdentity" | "create_email_identity")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateConfigurationSet" | "create_configuration_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_configuration_set::invoke(context, input)); future.await }
        "CreateEmailIdentity" | "create_email_identity" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_email_identity::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pinpoint-email"))),
    }
}
