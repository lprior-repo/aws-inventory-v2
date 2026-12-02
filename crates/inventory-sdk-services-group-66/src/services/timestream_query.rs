use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "timestream_query/op_describe_endpoints.rs"]
mod op_describe_endpoints;
#[path = "timestream_query/op_list_scheduled_queries.rs"]
mod op_list_scheduled_queries;
#[path = "timestream_query/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client_without_discovery(context: &Context) -> Result<aws_sdk_timestreamquery::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_timestreamquery::Client>("aws_sdk_timestreamquery", context.max_body_bytes(), || {
        let config = aws_sdk_timestreamquery::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_timestreamquery::Client::from_conf(config.build())
    })
}
async fn client(context: &Context) -> Result<aws_sdk_timestreamquery::Client, SdkServiceError> {
    if context.endpoint_url().is_some() {
        return client_without_discovery(context);
    }
    context.sdk_client_with_reloader("aws_sdk_timestreamquery", context.max_body_bytes(), || async {
        let config = aws_sdk_timestreamquery::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let client = aws_sdk_timestreamquery::Client::from_conf(config.build());
        let (client, reloader) = client.with_endpoint_discovery_enabled().await
            .map_err(|error| SdkServiceError::internal(error.to_string()))?;
        Ok((client, reloader.reload_task()))
    }).await
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeEndpoints" | "describe_endpoints" | "ListScheduledQueries" | "list_scheduled_queries" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeEndpoints" | "describe_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_endpoints::invoke(context, input)); future.await }
        "ListScheduledQueries" | "list_scheduled_queries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_scheduled_queries::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "timestream-query"))),
    }
}
