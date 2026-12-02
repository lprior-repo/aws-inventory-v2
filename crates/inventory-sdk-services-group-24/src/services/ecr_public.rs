use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "ecr_public/op_describe_image_tags.rs"]
mod op_describe_image_tags;
#[path = "ecr_public/op_describe_images.rs"]
mod op_describe_images;
#[path = "ecr_public/op_describe_registries.rs"]
mod op_describe_registries;
#[path = "ecr_public/op_describe_repositories.rs"]
mod op_describe_repositories;

fn client(context: &Context) -> Result<aws_sdk_ecrpublic::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ecrpublic::Client>("aws_sdk_ecrpublic", context.max_body_bytes(), || {
        let config = aws_sdk_ecrpublic::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ecrpublic::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeImageTags" | "describe_image_tags" | "DescribeImages" | "describe_images" | "DescribeRegistries" | "describe_registries" | "DescribeRepositories" | "describe_repositories")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeImageTags" | "describe_image_tags" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_image_tags::invoke(context, input)); future.await }
        "DescribeImages" | "describe_images" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_images::invoke(context, input)); future.await }
        "DescribeRegistries" | "describe_registries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_registries::invoke(context, input)); future.await }
        "DescribeRepositories" | "describe_repositories" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_repositories::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ecr-public"))),
    }
}
