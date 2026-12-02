use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "timestream_query/op_create_scheduled_query.rs"]
mod op_create_scheduled_query;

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
    matches!(operation, "CreateScheduledQuery" | "create_scheduled_query")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateScheduledQuery" | "create_scheduled_query" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_scheduled_query::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "timestream-query"))),
    }
}
