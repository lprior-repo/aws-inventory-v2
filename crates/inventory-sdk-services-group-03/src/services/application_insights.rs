use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "application_insights/op_describe_application.rs"]
mod op_describe_application;
#[path = "application_insights/op_list_applications.rs"]
mod op_list_applications;

fn client(context: &Context) -> Result<aws_sdk_applicationinsights::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_applicationinsights::Client>("aws_sdk_applicationinsights", context.max_body_bytes(), || {
        let config = aws_sdk_applicationinsights::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_applicationinsights::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeApplication" | "describe_application" => true,
        "ListApplications" | "list_applications" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeApplication" | "describe_application" => op_describe_application::invoke(context, input).await,
        "ListApplications" | "list_applications" => op_list_applications::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "application-insights"))),
    }
}
