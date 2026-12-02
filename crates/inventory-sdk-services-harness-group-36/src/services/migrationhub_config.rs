use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "migrationhub_config/op_create_home_region_control.rs"]
mod op_create_home_region_control;

fn client(context: &Context) -> Result<aws_sdk_migrationhubconfig::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_migrationhubconfig::Client>("aws_sdk_migrationhubconfig", context.max_body_bytes(), || {
        let config = aws_sdk_migrationhubconfig::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_migrationhubconfig::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateHomeRegionControl" | "create_home_region_control")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateHomeRegionControl" | "create_home_region_control" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_home_region_control::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "migrationhub-config"))),
    }
}
