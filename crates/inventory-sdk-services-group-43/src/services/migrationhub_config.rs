use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "migrationhub_config/op_describe_home_region_controls.rs"]
mod op_describe_home_region_controls;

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
    matches!(operation, "DescribeHomeRegionControls" | "describe_home_region_controls")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeHomeRegionControls" | "describe_home_region_controls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_home_region_controls::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "migrationhub-config"))),
    }
}
