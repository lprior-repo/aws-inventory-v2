use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "ecr/op_complete_layer_upload.rs"]
mod op_complete_layer_upload;
#[path = "ecr/op_create_pull_through_cache_rule.rs"]
mod op_create_pull_through_cache_rule;
#[path = "ecr/op_create_repository.rs"]
mod op_create_repository;
#[path = "ecr/op_create_repository_creation_template.rs"]
mod op_create_repository_creation_template;
#[path = "ecr/op_initiate_layer_upload.rs"]
mod op_initiate_layer_upload;
#[path = "ecr/op_put_image.rs"]
mod op_put_image;
#[path = "ecr/op_upload_layer_part.rs"]
mod op_upload_layer_part;

fn client(context: &Context) -> Result<aws_sdk_ecr::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ecr::Client>("aws_sdk_ecr", context.max_body_bytes(), || {
        let config = aws_sdk_ecr::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ecr::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CompleteLayerUpload" | "complete_layer_upload" | "CreatePullThroughCacheRule" | "create_pull_through_cache_rule" | "CreateRepository" | "create_repository" | "CreateRepositoryCreationTemplate" | "create_repository_creation_template" | "InitiateLayerUpload" | "initiate_layer_upload" | "PutImage" | "put_image" | "UploadLayerPart" | "upload_layer_part")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CompleteLayerUpload" | "complete_layer_upload" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_complete_layer_upload::invoke(context, input)); future.await }
        "CreatePullThroughCacheRule" | "create_pull_through_cache_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_pull_through_cache_rule::invoke(context, input)); future.await }
        "CreateRepository" | "create_repository" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_repository::invoke(context, input)); future.await }
        "CreateRepositoryCreationTemplate" | "create_repository_creation_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_repository_creation_template::invoke(context, input)); future.await }
        "InitiateLayerUpload" | "initiate_layer_upload" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_initiate_layer_upload::invoke(context, input)); future.await }
        "PutImage" | "put_image" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_image::invoke(context, input)); future.await }
        "UploadLayerPart" | "upload_layer_part" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_upload_layer_part::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ecr"))),
    }
}
