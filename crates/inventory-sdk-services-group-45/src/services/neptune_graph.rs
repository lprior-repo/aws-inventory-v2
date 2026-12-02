use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "neptune_graph/op_list_graph_snapshots.rs"]
mod op_list_graph_snapshots;
#[path = "neptune_graph/op_list_graphs.rs"]
mod op_list_graphs;
#[path = "neptune_graph/op_list_private_graph_endpoints.rs"]
mod op_list_private_graph_endpoints;

fn client(context: &Context) -> Result<aws_sdk_neptunegraph::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_neptunegraph::Client>("aws_sdk_neptunegraph", context.max_body_bytes(), || {
        let config = aws_sdk_neptunegraph::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_neptunegraph::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListGraphSnapshots" | "list_graph_snapshots" | "ListGraphs" | "list_graphs" | "ListPrivateGraphEndpoints" | "list_private_graph_endpoints")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListGraphSnapshots" | "list_graph_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_graph_snapshots::invoke(context, input)); future.await }
        "ListGraphs" | "list_graphs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_graphs::invoke(context, input)); future.await }
        "ListPrivateGraphEndpoints" | "list_private_graph_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_private_graph_endpoints::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "neptune-graph"))),
    }
}
