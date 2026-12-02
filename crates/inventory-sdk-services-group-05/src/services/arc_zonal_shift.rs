use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "arc_zonal_shift/op_list_managed_resources.rs"]
mod op_list_managed_resources;
#[path = "arc_zonal_shift/op_list_zonal_shifts.rs"]
mod op_list_zonal_shifts;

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
    matches!(operation, "ListManagedResources" | "list_managed_resources" | "ListZonalShifts" | "list_zonal_shifts")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListManagedResources" | "list_managed_resources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_managed_resources::invoke(context, input)); future.await }
        "ListZonalShifts" | "list_zonal_shifts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_zonal_shifts::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "arc-zonal-shift"))),
    }
}
