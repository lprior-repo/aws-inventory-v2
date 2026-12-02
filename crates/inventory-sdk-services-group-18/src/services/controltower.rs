use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "controltower/op_list_control_operations.rs"]
mod op_list_control_operations;
#[path = "controltower/op_list_enabled_baselines.rs"]
mod op_list_enabled_baselines;
#[path = "controltower/op_list_enabled_controls.rs"]
mod op_list_enabled_controls;
#[path = "controltower/op_list_landing_zone_operations.rs"]
mod op_list_landing_zone_operations;

fn client(context: &Context) -> Result<aws_sdk_controltower::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_controltower::Client>("aws_sdk_controltower", context.max_body_bytes(), || {
        let config = aws_sdk_controltower::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_controltower::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListControlOperations" | "list_control_operations" | "ListEnabledBaselines" | "list_enabled_baselines" | "ListEnabledControls" | "list_enabled_controls" | "ListLandingZoneOperations" | "list_landing_zone_operations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListControlOperations" | "list_control_operations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_control_operations::invoke(context, input)); future.await }
        "ListEnabledBaselines" | "list_enabled_baselines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_enabled_baselines::invoke(context, input)); future.await }
        "ListEnabledControls" | "list_enabled_controls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_enabled_controls::invoke(context, input)); future.await }
        "ListLandingZoneOperations" | "list_landing_zone_operations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_landing_zone_operations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "controltower"))),
    }
}
