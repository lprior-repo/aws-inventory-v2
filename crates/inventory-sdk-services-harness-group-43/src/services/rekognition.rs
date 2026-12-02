use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "rekognition/op_create_collection.rs"]
mod op_create_collection;
#[path = "rekognition/op_create_project.rs"]
mod op_create_project;

fn client(context: &Context) -> Result<aws_sdk_rekognition::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_rekognition::Client>("aws_sdk_rekognition", context.max_body_bytes(), || {
        let config = aws_sdk_rekognition::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_rekognition::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateCollection" | "create_collection" | "CreateProject" | "create_project")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCollection" | "create_collection" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_collection::invoke(context, input)); future.await }
        "CreateProject" | "create_project" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_project::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rekognition"))),
    }
}
