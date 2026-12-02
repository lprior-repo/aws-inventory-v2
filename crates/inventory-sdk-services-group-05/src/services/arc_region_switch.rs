use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "arc_region_switch/op_list_plans.rs"]
mod op_list_plans;
#[path = "arc_region_switch/op_list_plans_in_region.rs"]
mod op_list_plans_in_region;

fn client(context: &Context) -> Result<aws_sdk_arcregionswitch::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_arcregionswitch::Client>("aws_sdk_arcregionswitch", context.max_body_bytes(), || {
        let config = aws_sdk_arcregionswitch::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_arcregionswitch::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListPlans" | "list_plans" | "ListPlansInRegion" | "list_plans_in_region")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListPlans" | "list_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_plans::invoke(context, input)); future.await }
        "ListPlansInRegion" | "list_plans_in_region" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_plans_in_region::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "arc-region-switch"))),
    }
}
