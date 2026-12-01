use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "m2/op_get_environment.rs"]
mod op_get_environment;
#[path = "m2/op_list_applications.rs"]
mod op_list_applications;
#[path = "m2/op_list_environments.rs"]
mod op_list_environments;

fn client(context: &Context) -> Result<aws_sdk_m2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_m2::Client>("aws_sdk_m2", context.max_body_bytes(), || {
        let config = aws_sdk_m2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_m2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetEnvironment" | "get_environment" | "ListApplications" | "list_applications" | "ListEnvironments" | "list_environments")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetEnvironment" | "get_environment" => op_get_environment::invoke(context, input).await,
        "ListApplications" | "list_applications" => op_list_applications::invoke(context, input).await,
        "ListEnvironments" | "list_environments" => op_list_environments::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "m2"))),
    }
}
