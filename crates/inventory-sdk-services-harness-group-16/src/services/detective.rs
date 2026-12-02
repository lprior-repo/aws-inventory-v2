use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "detective/op_create_graph.rs"]
mod op_create_graph;
#[path = "detective/op_create_members.rs"]
mod op_create_members;

fn client(context: &Context) -> Result<aws_sdk_detective::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_detective::Client>("aws_sdk_detective", context.max_body_bytes(), || {
        let config = aws_sdk_detective::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_detective::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateGraph" | "create_graph" | "CreateMembers" | "create_members")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateGraph" | "create_graph" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_graph::invoke(context, input)); future.await }
        "CreateMembers" | "create_members" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_members::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "detective"))),
    }
}
