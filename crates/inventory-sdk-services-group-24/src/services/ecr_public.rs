use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeImageTags" | "describe_image_tags" => true,
        "DescribeImages" | "describe_images" => true,
        "DescribeRegistries" | "describe_registries" => true,
        "DescribeRepositories" | "describe_repositories" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeImageTags" | "describe_image_tags" => op_describe_image_tags::invoke(context, input).await,
        "DescribeImages" | "describe_images" => op_describe_images::invoke(context, input).await,
        "DescribeRegistries" | "describe_registries" => op_describe_registries::invoke(context, input).await,
        "DescribeRepositories" | "describe_repositories" => op_describe_repositories::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ecr-public"))),
    }
}
