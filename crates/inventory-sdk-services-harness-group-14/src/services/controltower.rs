use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "controltower/op_create_landing_zone.rs"]
mod op_create_landing_zone;
#[path = "controltower/op_enable_baseline.rs"]
mod op_enable_baseline;
#[path = "controltower/op_enable_control.rs"]
mod op_enable_control;
#[path = "controltower/op_list_baselines.rs"]
mod op_list_baselines;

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
    matches!(operation, "CreateLandingZone" | "create_landing_zone" | "EnableBaseline" | "enable_baseline" | "EnableControl" | "enable_control" | "ListBaselines" | "list_baselines")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateLandingZone" | "create_landing_zone" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_landing_zone::invoke(context, input)); future.await }
        "EnableBaseline" | "enable_baseline" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_enable_baseline::invoke(context, input)); future.await }
        "EnableControl" | "enable_control" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_enable_control::invoke(context, input)); future.await }
        "ListBaselines" | "list_baselines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_baselines::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "controltower"))),
    }
}
