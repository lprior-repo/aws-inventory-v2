use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "arc_zonal_shift/op_start_zonal_shift.rs"]
mod op_start_zonal_shift;

fn client(context: &Context) -> Result<aws_sdk_arczonalshift::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_arczonalshift::Client>("aws_sdk_arczonalshift", context.max_body_bytes(), || {
        let config = aws_sdk_arczonalshift::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_arczonalshift::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "StartZonalShift" | "start_zonal_shift")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "StartZonalShift" | "start_zonal_shift" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_zonal_shift::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "arc-zonal-shift"))),
    }
}
