use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "pinpoint/op_get_app.rs"]
mod op_get_app;
#[path = "pinpoint/op_get_apps.rs"]
mod op_get_apps;
#[path = "pinpoint/op_get_recommender_configuration.rs"]
mod op_get_recommender_configuration;
#[path = "pinpoint/op_get_recommender_configurations.rs"]
mod op_get_recommender_configurations;

fn client(context: &Context) -> Result<aws_sdk_pinpoint::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_pinpoint::Client>("aws_sdk_pinpoint", context.max_body_bytes(), || {
        let config = aws_sdk_pinpoint::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_pinpoint::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetApp" | "get_app" | "GetApps" | "get_apps" | "GetRecommenderConfiguration" | "get_recommender_configuration" | "GetRecommenderConfigurations" | "get_recommender_configurations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApp" | "get_app" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_app::invoke(context, input)); future.await }
        "GetApps" | "get_apps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_apps::invoke(context, input)); future.await }
        "GetRecommenderConfiguration" | "get_recommender_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_recommender_configuration::invoke(context, input)); future.await }
        "GetRecommenderConfigurations" | "get_recommender_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_recommender_configurations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pinpoint"))),
    }
}
