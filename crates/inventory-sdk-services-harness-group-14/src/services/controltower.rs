use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateLandingZone" | "create_landing_zone" => true,
        "EnableBaseline" | "enable_baseline" => true,
        "EnableControl" | "enable_control" => true,
        "ListBaselines" | "list_baselines" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateLandingZone" | "create_landing_zone" => op_create_landing_zone::invoke(context, input).await,
        "EnableBaseline" | "enable_baseline" => op_enable_baseline::invoke(context, input).await,
        "EnableControl" | "enable_control" => op_enable_control::invoke(context, input).await,
        "ListBaselines" | "list_baselines" => op_list_baselines::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "controltower"))),
    }
}
