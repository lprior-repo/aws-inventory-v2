use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudhsm/op_describe_hapg.rs"]
mod op_describe_hapg;
#[path = "cloudhsm/op_describe_hsm.rs"]
mod op_describe_hsm;
#[path = "cloudhsm/op_list_hapgs.rs"]
mod op_list_hapgs;
#[path = "cloudhsm/op_list_hsms.rs"]
mod op_list_hsms;
#[path = "cloudhsm/op_list_luna_clients.rs"]
mod op_list_luna_clients;

fn client(context: &Context) -> Result<aws_sdk_cloudhsm::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudhsm::Client>("aws_sdk_cloudhsm", context.max_body_bytes(), || {
        let config = aws_sdk_cloudhsm::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudhsm::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeHapg" | "describe_hapg" | "DescribeHsm" | "describe_hsm" | "ListHapgs" | "list_hapgs" | "ListHsms" | "list_hsms" | "ListLunaClients" | "list_luna_clients")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeHapg" | "describe_hapg" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_hapg::invoke(context, input)); future.await }
        "DescribeHsm" | "describe_hsm" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_hsm::invoke(context, input)); future.await }
        "ListHapgs" | "list_hapgs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_hapgs::invoke(context, input)); future.await }
        "ListHsms" | "list_hsms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_hsms::invoke(context, input)); future.await }
        "ListLunaClients" | "list_luna_clients" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_luna_clients::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudhsm"))),
    }
}
