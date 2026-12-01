use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "imagebuilder/op_list_component_build_versions.rs"]
mod op_list_component_build_versions;
#[path = "imagebuilder/op_list_components.rs"]
mod op_list_components;
#[path = "imagebuilder/op_list_container_recipes.rs"]
mod op_list_container_recipes;
#[path = "imagebuilder/op_list_distribution_configurations.rs"]
mod op_list_distribution_configurations;
#[path = "imagebuilder/op_list_image_packages.rs"]
mod op_list_image_packages;
#[path = "imagebuilder/op_list_image_pipelines.rs"]
mod op_list_image_pipelines;
#[path = "imagebuilder/op_list_image_recipes.rs"]
mod op_list_image_recipes;
#[path = "imagebuilder/op_list_images.rs"]
mod op_list_images;
#[path = "imagebuilder/op_list_infrastructure_configurations.rs"]
mod op_list_infrastructure_configurations;
#[path = "imagebuilder/op_list_lifecycle_policies.rs"]
mod op_list_lifecycle_policies;
#[path = "imagebuilder/op_list_workflow_build_versions.rs"]
mod op_list_workflow_build_versions;
#[path = "imagebuilder/op_list_workflows.rs"]
mod op_list_workflows;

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
        "ListComponentBuildVersions" | "list_component_build_versions" => true,
        "ListComponents" | "list_components" => true,
        "ListContainerRecipes" | "list_container_recipes" => true,
        "ListDistributionConfigurations" | "list_distribution_configurations" => true,
        "ListImagePackages" | "list_image_packages" => true,
        "ListImagePipelines" | "list_image_pipelines" => true,
        "ListImageRecipes" | "list_image_recipes" => true,
        "ListImages" | "list_images" => true,
        "ListInfrastructureConfigurations" | "list_infrastructure_configurations" => true,
        "ListLifecyclePolicies" | "list_lifecycle_policies" => true,
        "ListWorkflowBuildVersions" | "list_workflow_build_versions" => true,
        "ListWorkflows" | "list_workflows" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListComponentBuildVersions" | "list_component_build_versions" => op_list_component_build_versions::invoke(context, input).await,
        "ListComponents" | "list_components" => op_list_components::invoke(context, input).await,
        "ListContainerRecipes" | "list_container_recipes" => op_list_container_recipes::invoke(context, input).await,
        "ListDistributionConfigurations" | "list_distribution_configurations" => op_list_distribution_configurations::invoke(context, input).await,
        "ListImagePackages" | "list_image_packages" => op_list_image_packages::invoke(context, input).await,
        "ListImagePipelines" | "list_image_pipelines" => op_list_image_pipelines::invoke(context, input).await,
        "ListImageRecipes" | "list_image_recipes" => op_list_image_recipes::invoke(context, input).await,
        "ListImages" | "list_images" => op_list_images::invoke(context, input).await,
        "ListInfrastructureConfigurations" | "list_infrastructure_configurations" => op_list_infrastructure_configurations::invoke(context, input).await,
        "ListLifecyclePolicies" | "list_lifecycle_policies" => op_list_lifecycle_policies::invoke(context, input).await,
        "ListWorkflowBuildVersions" | "list_workflow_build_versions" => op_list_workflow_build_versions::invoke(context, input).await,
        "ListWorkflows" | "list_workflows" => op_list_workflows::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "imagebuilder"))),
    }
}
