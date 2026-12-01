use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "imagebuilder/op_create_component.rs"]
mod op_create_component;
#[path = "imagebuilder/op_create_image_recipe.rs"]
mod op_create_image_recipe;
#[path = "imagebuilder/op_create_infrastructure_configuration.rs"]
mod op_create_infrastructure_configuration;

fn client(context: &Context) -> Result<aws_sdk_imagebuilder::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_imagebuilder::Client>("aws_sdk_imagebuilder", context.max_body_bytes(), || {
        let config = aws_sdk_imagebuilder::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_imagebuilder::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateComponent" | "create_component" => true,
        "CreateImageRecipe" | "create_image_recipe" => true,
        "CreateInfrastructureConfiguration" | "create_infrastructure_configuration" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateComponent" | "create_component" => op_create_component::invoke(context, input).await,
        "CreateImageRecipe" | "create_image_recipe" => op_create_image_recipe::invoke(context, input).await,
        "CreateInfrastructureConfiguration" | "create_infrastructure_configuration" => op_create_infrastructure_configuration::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "imagebuilder"))),
    }
}
